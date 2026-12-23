//! Local choices, independent of admission and participant permissions.
use super::{
    Control, Profile,
    sandbox::{self, Sandbox},
};
use crate::{release, storage};
use anyhow::{Context, Result, bail, ensure};
use app_runtime::messages::{MessageInventory, Translation};
use data_encoding::HEXLOWER;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, path::Path};

const FILE: &str = "languages-v1.json";
const DOMAIN: &[u8] = b"tn-language-pack-v1\0";
const LIMIT: usize = 64 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selected {
    key: String,
    signature: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    app: String,
    publisher: [u8; 32],
    inventory: String,
    translator: String,
    language: String,
    revision: u32,
    entries: Vec<Translation>,
}

impl Selected {
    fn verify(&self) -> Result<Pack> {
        ensure!(self.body.len() <= LIMIT, "oversize pack");
        let bytes = HEXLOWER.decode(self.key.as_bytes())?;
        let key = VerifyingKey::from_bytes(bytes.as_slice().try_into()?)?;
        let signature = Signature::from_slice(&HEXLOWER.decode(self.signature.as_bytes())?)?;
        key.verify_strict(&[DOMAIN, self.body.as_bytes()].concat(), &signature)?;
        let pack: Pack = serde_json::from_str(&self.body)?;
        ensure!(
            pack.revision > 0 && pack.translator == self.key && tag(&pack.language),
            "invalid pack"
        );
        Ok(pack)
    }
}

// Exact language[-Script][-REGION]. A parent may drop the region, never a script.
fn tag(value: &str) -> bool {
    let mut parts = value.split('-');
    let lang = parts.next().unwrap_or_default();
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    let mut rest = parts.next();
    if let Some(script) = rest
        && script.len() == 4
    {
        if !script.as_bytes()[0].is_ascii_uppercase()
            || !script.as_bytes()[1..].iter().all(u8::is_ascii_lowercase)
        {
            return false;
        }
        rest = parts.next();
    }
    rest.is_none_or(|part| part.len() == 2 && part.bytes().all(|c| c.is_ascii_uppercase()))
        && parts.next().is_none()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    languages: Vec<String>,
    region: String,
    selected: Vec<Selected>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            languages: vec!["en".into()],
            region: "en-US".into(),
            selected: vec![],
        }
    }
}

impl Settings {
    fn read(profile: &Profile) -> Result<Self> {
        let Some(dir) = profile.directory() else {
            return Ok(Self::default());
        };
        let path = dir.join(FILE);
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let data: Self = serde_json::from_slice(&release::read_limit(&path, LIMIT * 16)?)?;
        data.validate()?;
        Ok(data)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            (1..=8).contains(&self.languages.len()) && self.languages.iter().all(|s| tag(s)),
            "use up to eight language tags such as es-MX,en"
        );
        ensure!(
            matches!(self.region.as_str(), "en-US" | "es-ES"),
            "invalid region"
        );
        ensure!(self.selected.len() <= 16, "too many packs");
        Ok(())
    }

    fn save(&self, profile: &Profile) -> Result<()> {
        self.validate()?;
        if let Some(dir) = profile.directory() {
            let data = serde_json::to_vec(self)?;
            ensure!(data.len() <= LIMIT * 16, "too many catalog bytes");
            storage::atomic(&dir.join(FILE), &data, true)?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Languages {
    settings: Settings,
    packs: Vec<Pack>,
    pub damaged: bool,
}

impl Languages {
    pub fn open(profile: &Profile) -> Self {
        let Ok(settings) = Settings::read(profile) else {
            return Self {
                damaged: true,
                ..Self::default()
            };
        };
        let packs: Vec<_> = settings
            .selected
            .iter()
            .filter_map(|s| s.verify().ok())
            .collect();
        Self {
            damaged: packs.len() != settings.selected.len(),
            settings,
            packs,
        }
    }

    pub fn change(
        &mut self,
        profile: &Profile,
        languages: Option<&str>,
        region: Option<&str>,
    ) -> Result<()> {
        let mut next = self.settings.clone();
        if let Some(list) = languages {
            next.languages = list.split(',').map(str::to_owned).collect();
        }
        if let Some(region) = region {
            next.region = region.into();
        }
        next.save(profile)?;
        self.settings = next;
        Ok(())
    }

    fn candidates(&self) -> impl Iterator<Item = &str> {
        self.settings
            .languages
            .iter()
            .flat_map(|lang| {
                let parent = lang
                    .rsplit_once('-')
                    .filter(|(_, region)| region.len() == 2)
                    .map(|(p, _)| p);
                std::iter::once(lang.as_str()).chain(parent)
            })
            .chain(std::iter::once("en"))
    }

    pub fn host(&self) -> &'static str {
        match self
            .candidates()
            .find(|tag| matches!(*tag, "en" | "es" | "es-Latn" | "en-Latn"))
        {
            Some("es" | "es-Latn") => "es",
            _ => "en",
        }
    }

    pub fn region(&self) -> &str {
        &self.settings.region
    }

    pub fn requested(&self) -> &str {
        &self.settings.languages[0]
    }

    fn pack(&self, guest: &Sandbox, inventory: &MessageInventory) -> Option<&Pack> {
        let hash = inventory.digest();
        for tag in self.candidates() {
            if tag == inventory.language {
                break;
            }
            if let Some(pack) = self.packs.iter().find(|p| {
                p.language == tag
                    && p.app == guest.pin.app
                    && p.publisher == guest.pin.publisher
                    && p.inventory == hash
            }) {
                return Some(pack);
            }
        }
        None
    }

    pub fn remove(&mut self, profile: &Profile, guest: &Sandbox) -> Result<()> {
        let inventory = guest.inventory().context("no inventory")?;
        let pack = self
            .pack(guest, inventory)
            .context("no selected translation")?;
        let mut next = self.settings.clone();
        next.selected
            .retain(|s| !s.verify().is_ok_and(|p| p.same_slot(pack)));
        next.save(profile)?;
        *self = Self::open(profile);
        Ok(())
    }

    pub fn render<'a>(&'a self, guest: &'a Sandbox) -> Rendered<'a> {
        let original = guest.controls();
        let mut rendered = Rendered {
            controls: Cow::Borrowed(original),
            language: "en",
            host_language: "en",
            description: None,
            source: None,
        };
        if let Some(inventory) = guest.inventory()
            && !guest.messages().is_empty()
        {
            let pack = self.pack(guest, inventory);
            let mut localized = original.to_vec();
            let translations = pack.map_or(&[][..], |p| &p.entries);
            if (pack.is_none() || inventory.validate_translations(translations))
                && inventory.resolve(
                    &mut localized,
                    guest.messages(),
                    translations,
                    &self.settings.region,
                )
            {
                rendered.controls = Cow::Owned(localized);
                if let Some(p) = pack {
                    rendered.language = &p.language;
                    rendered.source =
                        Some(format!("{} r{} · {}", p.language, p.revision, p.translator));
                }
            }
        }
        if self.host() == "es"
            && let Some(post) = app_runtime::PublicPost::find(guest.bindings())
            && let Some(description) =
                super::publications::spanish(rendered.controls.to_mut(), post)
        {
            rendered.description = Some(description);
            rendered.host_language = "es";
        }
        rendered
    }
}

pub(super) struct Rendered<'a> {
    pub controls: Cow<'a, [Control]>,
    pub language: &'a str,
    pub source: Option<String>,
    pub description: Option<String>,
    pub host_language: &'static str,
}

impl Pack {
    fn same_slot(&self, other: &Pack) -> bool {
        self.app == other.app
            && self.publisher == other.publisher
            && self.language == other.language
    }
}

pub const USAGE: &str = "tn-app catalog export PACKAGE | check INVENTORY TRANSLATIONS | install PROFILE PACKAGE PACK KEY | remove PROFILE PACKAGE LANGUAGE | reset PROFILE";

pub fn run(args: &[String]) -> Result<()> {
    match args {
        [verb, package] if verb == "export" => {
            let d = sandbox::verify(&release::read(Path::new(package))?)?;
            let inventory = d.inventory.context("release has no inventory")?;
            println!(
                "{}",
                serde_json::json!({"app":d.app, "publisher":d.publisher,
                "digest": inventory.digest(), "inventory": inventory})
            );
        }
        [verb, path, translations] if verb == "check" => {
            #[derive(Deserialize)]
            struct Export {
                inventory: MessageInventory,
            }
            let data: Export =
                serde_json::from_slice(&release::read_limit(Path::new(path), LIMIT)?)?;
            let entries: Vec<Translation> =
                serde_json::from_slice(&release::read_limit(Path::new(translations), LIMIT)?)?;
            ensure!(
                data.inventory.validate_translations(&entries),
                "invalid translations"
            );
            println!("{}", data.inventory.digest());
        }
        [verb, dir] if verb == "reset" => {
            Settings::default().save(&Profile::open(dir.into())?)?;
        }
        [verb, dir, package, language] if verb == "remove" => {
            let d = sandbox::verify(&release::read(Path::new(package))?)?;
            let profile = Profile::open(dir.into())?;
            let mut settings = Settings::read(&profile)?;
            let before = settings.selected.len();
            settings.selected.retain(|s| {
                !s.verify().is_ok_and(|p| {
                    p.app == d.app && p.publisher == d.publisher && p.language == *language
                })
            });
            ensure!(before != settings.selected.len(), "no matching translation");
            settings.save(&profile)?;
        }
        [verb, dir, package, file, key] if verb == "install" => {
            let d = sandbox::verify(&release::read(Path::new(package))?)?;
            let inventory = d.inventory.context("release has no inventory")?;
            let raw = release::read_limit(Path::new(file), LIMIT)?;
            let (signature, body) = raw.split_at_checked(64).context("short pack")?;
            let selected = Selected {
                key: key.clone(),
                signature: HEXLOWER.encode(signature),
                body: std::str::from_utf8(body)?.to_owned(),
            };
            let pack = selected.verify()?;
            ensure!(
                pack.app == d.app
                    && pack.publisher == d.publisher
                    && pack.inventory == inventory.digest()
                    && pack.language != inventory.language
                    && inventory.validate_translations(&pack.entries),
                "incompatible translation"
            );
            let profile = Profile::open(dir.into())?;
            let mut settings = Settings::read(&profile)?;
            for previous in &settings.selected {
                let old = previous
                    .verify()
                    .context("damaged language settings, use catalog reset PROFILE")?;
                if old.same_slot(&pack) {
                    ensure!(
                        old.translator == pack.translator && old.revision < pack.revision,
                        "remove the current translation before switching translator or rolling back"
                    );
                }
            }
            settings
                .selected
                .retain(|s| !s.verify().is_ok_and(|p| p.same_slot(&pack)));
            settings.selected.push(selected);
            settings.save(&profile)?;
            println!("{} {} r{} by {}", d.app, pack.language, pack.revision, key);
        }
        _ => bail!(USAGE),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_preserves_explicit_scripts_and_keeps_region_separate() {
        let mut languages = Languages::default();
        let profile = Profile::default();
        languages
            .change(&profile, Some("es-Arab-MX,en,es"), Some("es-ES"))
            .unwrap();
        assert_eq!(
            languages.candidates().take(3).collect::<Vec<_>>(),
            ["es-Arab-MX", "es-Arab", "en"]
        );
        assert_eq!(languages.host(), "en");
        languages.change(&profile, Some("es-MX,en"), None).unwrap();
        assert_eq!(languages.host(), "es");
        for tag in ["", "ES", "es-", "es-../", "en-US-GB", "é"] {
            assert!(languages.change(&profile, Some(tag), None).is_err());
            assert_eq!(languages.host(), "es");
        }
    }
}
