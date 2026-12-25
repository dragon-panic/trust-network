//! Local copies of verified delivery results. The caller supplies the trusted
//! output of the IDS reader. No path or installation choice comes from Wasm.
use crate::{
    package,
    resources::{Catalog, MAP, MILL},
};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id};
use protocol::resources::{Exact, Link, Payload, address::ResourceAddress};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use storage::{
    Installation, Space,
    cache::{Local, Saved},
};

const GAME: &str = "game.pkg";
const CATALOG: &str = "catalog.json";
const CHAPTER: &str = "maps/chapter.bin";
const QUOTA: u64 = 128 << 20;

#[derive(Deserialize)]
struct Admission {
    network_credential: Credential,
    network: String,
    persona: String,
    package: String,
    package_sha256: String,
    release: String,
    manifest: String,
    catalog_sha256: String,
}

impl Admission {
    fn pin(&self, address: &str, schema: &str) -> Result<Exact> {
        let address: ResourceAddress = address.parse()?;
        ensure!(
            address.network == Some(self.network_credential.id),
            "wrong network"
        );
        let Link::Revision(pin) = address.link else {
            anyhow::bail!("missing revision")
        };
        ensure!(pin.schema == schema, "wrong schema");
        Ok(pin)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Pack {
    revision: Exact,
    payload: Payload,
    opening: bool,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Selection {
    packs: BTreeMap<String, Pack>,
    active: BTreeMap<String, Id>,
    previous: BTreeMap<String, Id>,
}

pub struct Offline {
    source: PathBuf,
    store: Installation,
    space: Space,
    packs: BTreeMap<String, Pack>,
}

fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    package::read(path, max).map_err(anyhow::Error::msg)
}

impl Offline {
    fn open(dir: &Path, details: &Value) -> Result<(Self, Admission, Exact)> {
        let a: Admission = serde_json::from_value(details.clone())?;
        ensure!(
            a.network == a.network_credential.id.to_string(),
            "wrong network credential"
        );
        let release = a.pin(&a.release, "trial/game/1")?;
        let store = Installation::open(&dir.join("installation"))?;
        let space = store.scope(
            a.network_credential,
            a.persona.parse()?,
            &format!("river/{}", release.digest),
        )?;
        Ok((
            Self {
                source: dir.into(),
                store,
                space,
                packs: BTreeMap::new(),
            },
            a,
            release,
        ))
    }

    /// Reopen sealed pins even after removal of every staging file.
    pub fn reopen(dir: &Path, details: &Value) -> Result<Self> {
        let (mut trial, a, _) = Self::open(dir, details)?;
        trial.packs = trial.selection()?.packs;
        ensure!(
            package::digest(&trial.read(GAME)?) == a.package_sha256
                && package::digest(&trial.read(CATALOG)?) == a.catalog_sha256,
            "changed installation"
        );
        Ok(trial)
    }

    pub fn install(dir: &Path, details: &Value) -> Result<Self> {
        let (mut trial, a, release) = Self::open(dir, details)?;
        let packs = &mut trial.packs;
        let mut opening = |name: &str, address, schema, digest: &str, max| -> Result<Vec<u8>> {
            let bytes = read(&dir.join(name), max)?;
            let payload = Payload::of(&bytes);
            ensure!(payload.sha256.to_string() == digest, "changed {name}");
            packs.insert(
                name.to_owned(),
                Pack {
                    revision: a.pin(address, schema)?,
                    payload,
                    opening: true,
                },
            );
            Ok(bytes)
        };
        let game = opening(GAME, &a.package, "trial/pack/1", &a.package_sha256, 2 << 20)?;
        let package::Admission::Graphics(app) =
            package::install(&game, &["drawing/1", "ticks/1", "resources/1"], 1)
                .map_err(anyhow::Error::msg)?
        else {
            anyhow::bail!("unsupported game")
        };
        let catalog = opening(
            CATALOG,
            &a.manifest,
            "trial/assets/1",
            &a.catalog_sha256,
            32 << 10,
        )?;
        let assets: Catalog = serde_json::from_slice(&catalog)?;
        for (key, asset) in assets {
            let (format, offline) = match key.as_str() {
                MAP => ("data", true),
                MILL => ("rgba8", true),
                CHAPTER => ("data", false),
                "media/film.webm" => ("webm", false),
                "media/music.opus" | "media/cue.opus" => ("opus", false),
                "media/photo.png" => ("png", false),
                _ => anyhow::bail!("unknown pack"),
            };
            ensure!(
                asset.format == format
                    && asset.offline == offline
                    && (1..=16 << 20).contains(&asset.size),
                "invalid pack {key}"
            );
            // The publisher can omit optional media. Verify each offered
            // item against the signed game before committing any selection.
            if let Some(file) = key.strip_prefix("media/") {
                let item = app
                    .media
                    .iter()
                    .find(|item| item.file == file)
                    .context("media absent from signed guest")?;
                ensure!(
                    asset.sha256 == item.sha256,
                    "media differs from signed guest"
                );
            }
            packs.insert(
                key,
                Pack {
                    revision: a.pin(&asset.address, "trial/pack/1")?,
                    payload: Payload {
                        length: asset.size as u64,
                        sha256: asset.sha256.parse()?,
                    },
                    opening: asset.offline,
                },
            );
        }
        ensure!(
            packs
                .values()
                .all(|p| p.revision.item.collection == release.item.collection)
                && [MAP, MILL, CHAPTER]
                    .iter()
                    .all(|name| packs.contains_key(*name)),
            "invalid opening selection"
        );
        trial.stage(true, QUOTA)?;
        Ok(trial)
    }

    fn selection(&self) -> Result<Selection> {
        Ok(self.space.load("selection")?.unwrap_or_default())
    }

    // Staging always uses new IDs. The encrypted selection is committed only
    // after the cache has checked every payload against the admitted catalog.
    fn stage(&self, opening: bool, quota: u64) -> Result<()> {
        let _lock = self.space.lock()?;
        let cache = self.store.cache(quota)?;
        let old = self.selection()?;
        let result = (|| {
            let mut next = old.clone();
            if opening {
                next.packs = self.packs.clone();
            } else {
                ensure!(old.active.contains_key(GAME), "game offloaded");
                next.previous = old.active.clone();
            }
            for (name, pack) in &self.packs {
                if pack.opening != opening || old.active.contains_key(name) {
                    continue;
                }
                let bytes = read(
                    &self.source.join(name.rsplit('/').next().unwrap()),
                    pack.payload.length as usize,
                )?;
                let id = Id::new()?;
                cache.pin(
                    &self.space,
                    id,
                    &Saved {
                        revision: pack.revision.clone(),
                        payload: pack.payload,
                        details: name,
                    },
                    &bytes,
                )?;
                next.active.insert(name.clone(), id);
            }
            if old.active != next.active {
                self.space.save("selection", &next)?;
            }
            Ok(())
        })();
        // Reload even after a failed sync. The rename may already have committed.
        let committed = self.selection()?;
        cache.retain_pins(
            &self.space,
            &committed
                .active
                .values()
                .chain(committed.previous.values())
                .copied()
                .collect(),
        )?;
        result
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let _lock = self.space.shared_lock()?;
        let current = self.selection()?;
        let id = *current.active.get(name).context("pack not installed")?;
        let pack = self.packs.get(name).context("unknown pack")?;
        let (saved, bytes) = self.store.cache(QUOTA)?.open::<String>(&self.space, id)?;
        ensure!(
            saved.details == name
                && saved.payload == pack.payload
                && saved.revision == pack.revision,
            "pin mismatch"
        );
        Ok(bytes)
    }

    pub fn save(&self, state: &[u8]) -> Result<()> {
        ensure!(state.len() <= 16384, "save too large");
        let _lock = self.space.lock()?;
        ensure!(
            self.selection()?.active.contains_key(GAME),
            "game offloaded"
        );
        self.space.save("save", &state)
    }

    pub fn load(&self) -> Result<Vec<u8>> {
        self.space.load("save")?.context("missing save")
    }

    pub fn download(&mut self) -> Result<()> {
        self.stage(false, QUOTA)
    }

    fn rollback(&self, cache: &Local) -> Result<()> {
        let _lock = self.space.lock()?;
        let current = self.selection()?;
        ensure!(
            current.previous.contains_key(GAME),
            "missing prior selection"
        );
        let prior = Selection {
            packs: current.packs,
            active: current.previous,
            previous: BTreeMap::new(),
        };
        self.space.save("selection", &prior)?;
        cache.retain_pins(&self.space, &prior.active.values().copied().collect())?;
        cache.evict_unpinned()
    }

    /// Roll back the offline pack set, try a download with no remaining space,
    /// then offload this installation while a second application keeps its pin.
    pub fn exercise(&mut self) -> Result<Value> {
        let cache = self.store.cache(QUOTA)?;
        let chapter = self.read(CHAPTER)?;
        let map = self.read(MAP)?;
        self.rollback(&cache)?;
        ensure!(
            self.read(CHAPTER).is_err() && self.read(MAP)? == map,
            "rollback failed"
        );
        let full = self
            .stage(false, 0)
            .err()
            .context("cache accepted a zero quota")?;
        ensure!(
            full.to_string().contains("insufficient offline quota")
                && self.read(CHAPTER).is_err()
                && self.read(MAP)? == map,
            "unexpected quota result"
        );
        self.download()?;
        ensure!(self.read(CHAPTER)? == chapter, "changed chapter");
        let other = self.store.local_scope("map-editor")?;
        let id = Id::new()?;
        let pack = &self.packs[MAP];
        cache.pin(
            &other,
            id,
            &Saved {
                revision: pack.revision.clone(),
                payload: pack.payload,
                details: MAP,
            },
            &map,
        )?;
        ensure!(
            cache.open::<String>(&self.space, id).is_err(),
            "cross-application pin"
        );
        {
            let _lock = self.space.lock()?;
            self.space.remove("selection")?;
            cache.retain_pins(&self.space, &Default::default())?;
            cache.evict_unpinned()?;
        }
        ensure!(
            self.read(GAME).is_err() && cache.open::<String>(&other, id)?.1 == map,
            "offload failed"
        );
        Ok(
            json!({"rollback":"opening packs","quota_refused":true,"offloaded":true,"other_app_map_bytes":map.len()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::{Address, Wallet};
    use protocol::resources::Collection;
    use std::fs;

    const CUE: &str = "media/cue.opus";

    fn stage_files(cue: Option<&[u8]>) -> Result<(PathBuf, Value)> {
        let dir = std::env::temp_dir().join(format!("offline-{}", Id::new()?));
        fs::create_dir(&dir)?;
        let network = Wallet::new()?.credential();
        let collection = Collection::named(Id::new()?, "game");
        // The service integration checks signed replies. Here the reader's
        // trusted messages use synthetic pins to isolate the disk transitions.
        let address = |name: &str, schema: &str| {
            ResourceAddress {
                network: Some(network.id),
                link: Link::Revision(Exact {
                    item: collection.item(Address::of(name.as_bytes())),
                    revision: 1,
                    schema: schema.into(),
                    digest: Address::of(name.as_bytes()),
                }),
            }
            .to_string()
        };
        let mut assets = json!({});
        for (name, offline, format) in [
            (MAP, true, "data"),
            (MILL, true, "rgba8"),
            (CHAPTER, false, "data"),
        ] {
            assets[name] = json!({"address":address(name,"trial/pack/1"), "sha256":package::digest(name.as_bytes()),
                "size":name.len(),"offline":offline,"format":format});
        }
        if let Some(bytes) = cue {
            assets[CUE] = json!({"address":address(CUE,"trial/pack/1"), "sha256":package::digest(bytes),
                "size":bytes.len(),"offline":false,"format":"opus"});
        }
        let catalog = serde_json::to_vec(&assets)?;
        let game = include_bytes!("../fixtures/river.pkg");
        let details = json!({
            "network": network.id.to_string(), "network_credential":network,"persona":Id::new()?.to_string(),
            "release":address("release","trial/game/1"),"manifest":address(CATALOG,"trial/assets/1"),
            "package":address(GAME,"trial/pack/1"), "package_sha256":package::digest(game),
            "catalog_sha256":package::digest(&catalog)
        });
        fs::write(dir.join(GAME), game)?;
        fs::write(dir.join(CATALOG), catalog)?;
        fs::write(dir.join("mill.rgba"), MILL)?;
        Ok((dir, details))
    }

    #[test]
    fn changed_optional_media_prevents_activation() -> Result<()> {
        let (dir, details) = stage_files(Some(b"different cue"))?;
        fs::write(dir.join("valley.bin"), MAP)?;
        let failure = Offline::install(&dir, &details)
            .err()
            .context("activated a mismatched catalog")?;
        assert_eq!(failure.to_string(), "media differs from signed guest");
        assert!(Offline::reopen(&dir, &details).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn only_listed_media_are_needed_for_download() -> Result<()> {
        let cue = include_bytes!("../assets/cue.opus");
        let (dir, details) = stage_files(Some(cue))?;
        fs::write(dir.join("valley.bin"), MAP)?;
        let mut installed = Offline::install(&dir, &details)?;
        assert!(installed.read(CUE).is_err());
        fs::write(dir.join("chapter.bin"), CHAPTER)?;
        fs::write(dir.join("cue.opus"), cue)?;
        installed.download()?;
        fs::remove_file(dir.join("cue.opus"))?;
        let reopened = Offline::reopen(&dir, &details)?;
        assert_eq!(reopened.read(CUE)?, cue);
        assert!(reopened.read("media/music.opus").is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    #[ignore = "delivery/full.sh mounts a private 256 KiB tmpfs"]
    fn full_filesystem_during_download() -> Result<()> {
        use std::io::{Error, ErrorKind, Write};
        assert_eq!(std::env::temp_dir(), Path::new("/small"));
        let (dir, details) = stage_files(None)?;
        fs::write(dir.join("valley.bin"), MAP)?;
        fs::write(dir.join("chapter.bin"), CHAPTER)?;
        let mut installed = Offline::install(&dir, &details)?;
        installed.save(b"mill")?;
        let mut pressure = fs::File::create(dir.join("pressure"))?;
        let full = pressure.write_all(&vec![0; 256 << 10]).unwrap_err();
        assert_eq!(full.kind(), ErrorKind::StorageFull);
        let failure = installed.download().unwrap_err();
        assert_eq!(
            failure.downcast_ref::<Error>().unwrap().kind(),
            ErrorKind::StorageFull
        );
        drop(installed);
        // Reopen and inspect the committed selection before making any space.
        let mut reopened = Offline::reopen(&dir, &details)?;
        assert_eq!(reopened.read(MAP)?, MAP.as_bytes());
        assert_eq!(reopened.load()?, b"mill");
        assert!(reopened.read(CHAPTER).is_err());
        pressure.set_len(0)?;
        reopened.download()?;
        assert_eq!(reopened.read(CHAPTER)?, CHAPTER.as_bytes());
        Ok(())
    }

    #[test]
    fn staged_files_do_not_define_the_active_game() -> Result<()> {
        let (dir, details) = stage_files(None)?;
        assert!(Offline::install(&dir, &details).is_err());
        assert!(Offline::reopen(&dir, &details).is_err());
        fs::write(dir.join("valley.bin"), MAP)?;
        let mut installed = Offline::install(&dir, &details)?;
        installed.save(b"mill")?;
        fs::write(dir.join("chapter.bin"), b"wrong")?;
        assert!(installed.download().is_err());
        assert!(installed.read(CHAPTER).is_err());
        for file in [GAME, CATALOG, "mill.rgba", "valley.bin"] {
            fs::remove_file(dir.join(file))?;
        }
        let mut other = details.clone();
        other["persona"] = json!(Id::new()?.to_string());
        assert!(Offline::reopen(&dir, &other).is_err());
        let mut reopened = Offline::reopen(&dir, &details)?;
        assert_eq!(reopened.read(MAP)?, MAP.as_bytes());
        fs::write(dir.join("chapter.bin"), CHAPTER)?;
        reopened.download()?;
        reopened.exercise()?;
        assert!(Offline::reopen(&dir, &details).is_err());
        assert_eq!(reopened.load()?, b"mill");
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
