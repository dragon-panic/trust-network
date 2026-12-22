use super::World;
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::LazyLock,
};
use trust_tests::{
    circuit::Pattern,
    crypto::Signed,
    lab::Lab,
    media::{Edition, meter::Account},
    reader::load,
    sharing::now,
};

// Encode each source once per harness. Only the original bytes are shared.
// Every scenario gets independent files, including the tests that corrupt cuts.
struct Film(Vec<(std::ffi::OsString, Vec<u8>)>);

static SHORT: LazyLock<Result<Film>> = LazyLock::new(|| Film::encode("short.sh"));
static INDEXED: LazyLock<Result<Film>> = LazyLock::new(|| Film::encode("indexed.sh"));

impl Film {
    fn encode(script: &str) -> Result<Self> {
        let work = super::Sandbox::default();
        let script = crate::root().join("tests/media").join(script);
        Run(&work.0).ok("sh", &[script.to_str().context("fixture path")?, "source"])?;
        let mut files = Vec::new();
        for file in fs::read_dir(work.0.join("source"))? {
            let file = file?;
            files.push((file.file_name(), fs::read(file.path())?));
        }
        Ok(Self(files))
    }
}

struct Run<'a>(&'a Path);
impl Run<'_> {
    fn film(&self, source: &Result<Film>, name: &str) -> Result<()> {
        let film = source
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error:#}"))?;
        let dest = self.0.join(name);
        fs::create_dir(&dest)?;
        for (filename, bytes) in &film.0 {
            fs::write(dest.join(filename), bytes)?;
        }
        Ok(())
    }

    fn cmd(&self, program: &str, args: &[&str]) -> Result<Output> {
        Ok(Command::new(program)
            .args(args)
            .current_dir(self.0)
            .output()?)
    }
    fn ok(&self, program: &str, args: &[&str]) -> Result<Output> {
        let o = self.cmd(program, args)?;
        ensure!(
            o.status.success(),
            "{}: {}",
            args.join(" "),
            String::from_utf8_lossy(&o.stderr)
        );
        Ok(o)
    }
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(fs::read(self.0.join(path))?)
    }
    fn id(&self) -> Result<String> {
        let e: Signed<Edition> = load(&self.0.join("edition"))?;
        Ok(e.reference()?.to_string())
    }
    fn admit(&self, cap: &str) -> Result<()> {
        self.ok(
            crate::service_fixture(),
            &[
                "admit", "village", "edition", "reader", "--bytes", cap, "pass",
            ],
        )?;
        Ok(())
    }
    fn browse(&self, catalog: &str) -> Result<Vec<u8>> {
        Ok(self
            .ok(
                crate::service_fixture(),
                &[
                    "browse",
                    catalog,
                    "village/attachment.json",
                    "village/wallets/observer.json",
                    "--",
                    crate::service_fixture(),
                    "serve-catalog",
                    "village",
                    catalog,
                ],
            )?
            .stdout)
    }
    fn open(&self, catalog: &str) -> Result<()> {
        self.ok(
            crate::service_fixture(),
            &[
                "open",
                catalog,
                &self.id()?,
                "listing",
                "village/attachment.json",
                "village/wallets/reader.json",
                "--",
                crate::service_fixture(),
                "serve-catalog",
                "village",
                catalog,
            ],
        )?;
        Ok(())
    }
    fn play(&self, actor: &str, selection: &[&str]) -> Result<Output> {
        let mut args = vec![
            "play",
            "listing",
            "pass",
            "receipts",
            "village/attachment.json",
            actor,
        ];
        args.extend_from_slice(selection);
        args.extend_from_slice(&["--", crate::share_bin(), "serve", "village"]);
        self.cmd(crate::service_fixture(), &args)
    }
    fn stats(&self, select: &[&str], file: &str) -> Result<Value> {
        let o = self.play("village/wallets/reader.json", select)?;
        ensure!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        fs::write(self.0.join(file), o.stdout)?;
        Ok(serde_json::from_slice(&o.stderr)?)
    }
    fn account(&self) -> Result<Signed<Account>> {
        let r = self.ok(
            crate::service_fixture(),
            &[
                "reconcile",
                "pass",
                "receipts",
                "village/attachment.json",
                "village/wallets/reader.json",
                "--",
                crate::share_bin(),
                "serve",
                "village",
            ],
        )?;
        let account: Signed<Account> = serde_json::from_slice(&r.stdout)?;
        account.verify(
            Lab::open(&self.0.join("village"))?
                .attachment
                .role("clearer")?,
        )?;
        Ok(account)
    }
    fn status(&self) -> Result<trust_tests::media::meter::Status> {
        let result = self.ok(
            crate::service_fixture(),
            &[
                "status",
                "pass",
                "receipts",
                "village/attachment.json",
                "village/wallets/reader.json",
                "--",
                crate::share_bin(),
                "serve",
                "village",
            ],
        )?;
        let status: trust_tests::media::meter::Status = serde_json::from_slice(&result.stdout)?;
        let lab = Lab::open(&self.0.join("village"))?;
        status.archive.verify(lab.attachment.role("archive")?)?;
        status.clearing.verify(lab.attachment.role("clearer")?)?;
        Ok(status)
    }

    fn lose_message(
        &self,
        args: Vec<&str>,
        role: &str,
        boundary: &str,
        number: usize,
    ) -> Result<Output> {
        let script = crate::root().join("tests/media/link.py");
        let result = Command::new(crate::service_fixture())
            .args(args)
            .args(["--", "python3"])
            .arg(script)
            .args(["--drop-role", role, boundary])
            .arg(number.to_string())
            .args([
                "village/attachment.json",
                crate::share_bin(),
                "serve",
                "village",
            ])
            .current_dir(self.0)
            .output()?;
        ensure!(
            !result.status.success()
                && String::from_utf8_lossy(&result.stderr).contains("peer closed before reply"),
            "expected a lost {role} reply, got {}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(result)
    }
    fn traffic(&self) -> Result<u64> {
        let n = Lab::open(&self.0.join("village"))?;
        transfer::meter::traffic(&n, &n.wallet("archive")?)
    }
    // A successful decoder exit alone can conceal a truncated or concatenated film.
    fn check_webm(&self, path: &str, frames: u64) -> Result<()> {
        let probe = self.ok(
            "ffprobe",
            &[
                "-v",
                "error",
                "-count_frames",
                "-show_entries",
                "stream=codec_name,nb_read_frames,pix_fmt",
                "-of",
                "json",
                path,
            ],
        )?;
        let info: Value = serde_json::from_slice(&probe.stdout)?;
        let streams = info["streams"].as_array().context("expected tracks")?;
        assert_eq!(streams.len(), 2);
        assert_eq!(streams[0]["codec_name"], "av1");
        assert_eq!(streams[0]["pix_fmt"], "yuv420p");
        assert_eq!(streams[0]["nb_read_frames"], frames.to_string());
        assert_eq!(streams[1]["codec_name"], "opus");
        let decoded = self.ok(
            "ffmpeg",
            &[
                "-nostdin", "-v", "error", "-xerror", "-i", path, "-map", "0:v:0", "-f", "null",
                "-", "-map", "0:a:0", "-f", "s16le", "pipe:1",
            ],
        )?;
        // The fixture's continuous mono soundtrack must survive every cut and resume.
        let samples = decoded.stdout.len() / 2;
        if frames == 25 {
            // A fresh decoder applies Opus pre-skip and can start on a packet boundary.
            assert!(samples.abs_diff(48_000) <= 1_920);
        } else {
            assert_eq!(samples as u64, frames * 48_000 / 25);
        }
        Ok(())
    }
    fn full(&self) -> Result<Vec<u8>> {
        self.read("source/film.webm")
    }
}

#[given("a four-second film listed by two catalogs")]
fn published(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.film(&SHORT, "source")?;
    r.ok(crate::share_bin(), &["init", "village"])?;
    let publish = [
        "publish",
        "village",
        "source/film.m3u8",
        "Night screening",
        "edition",
    ];
    let first = r.ok(crate::service_fixture(), &publish)?.stdout;
    assert_eq!(r.ok(crate::service_fixture(), &publish)?.stdout, first);
    for catalog in ["catalog-a", "catalog-b"] {
        assert_eq!(
            r.ok(
                crate::service_fixture(),
                &["list", "village", catalog, "edition"]
            )?
            .stdout,
            first
        );
    }
    Ok(())
}
#[when("a member streams only the third second and then streams the entire cut")]
fn seek(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-b")?;
    let part = r.stats(&["--start", "2", "--count", "1"], "seek.webm")?;
    let full = r.stats(&[], "whole.webm")?;
    fs::write(w.temp.0.join("stats"), serde_json::to_vec(&[part, full])?)?;
    Ok(())
}
#[then(
    "the selected audio and video decode and its delivery uses fewer ciphertext bytes than the whole cut"
)]
fn decoded(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let v: Vec<Value> = load(&w.temp.0.join("stats"))?;
    assert_eq!(v[0]["segments"], 1);
    assert_eq!(v[0]["duration_us"], 1000000);
    assert_eq!(v[1]["segments"], 4);
    assert!(
        v[0]["ciphertext_bytes"].as_u64().unwrap() < v[1]["ciphertext_bytes"].as_u64().unwrap()
    );
    assert_eq!(r.read("seek.webm")?, r.read("source/cut-02.webm")?);
    assert_eq!(r.read("whole.webm")?, r.full()?);
    r.check_webm("seek.webm", 25)?;
    r.check_webm("whole.webm", 100)?;
    Ok(())
}
#[then("duplicate filings produce one signed cumulative delivery statement")]
fn accounting(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let v: Vec<Value> = load(&w.temp.0.join("stats"))?;
    let bytes = v
        .iter()
        .map(|s| s["ciphertext_bytes"].as_u64().unwrap())
        .sum::<u64>();
    assert_eq!(bytes, r.traffic()?);
    let quote: Value = serde_json::from_slice(
        &r.ok(
            crate::service_fixture(),
            &["quote", "village/attachment.json", "pass"],
        )?
        .stdout,
    )?;
    assert_eq!(quote["maximum_picodollars"], 20_000_000);
    assert_eq!(quote["picodollars_per_byte"], 10);
    let first = r.account()?;
    let second = r.account()?;
    assert_eq!(first.reference()?, second.reference()?);
    assert_eq!(
        (
            first.body.matched_bytes,
            first.body.remaining_bytes,
            first.body.accrued_picodollars
        ),
        (bytes, 2000000 - bytes, 10 * bytes)
    );
    Ok(())
}
#[when("the first catalog withdraws the release and its operator and publisher go offline")]
fn exit(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.ok(
        crate::service_fixture(),
        &["unlist", "village", "catalog-a", &r.id()?],
    )?;
    assert!(r.browse("catalog-a")?.is_empty());
    for key in ["mira", "catalog-a"] {
        fs::rename(
            w.temp.0.join(format!("village/wallets/{key}.json")),
            w.temp.0.join(format!("{key}.offline")),
        )?;
    }
    // Move the library to a separate installation with its own wallet and journal.
    // Both catalogs use the village's live IRS, IDS and circuit-admission records.
    let lab = Lab::open(&w.temp.0.join("village"))?;
    let library = w.temp.0.join("library");
    fs::create_dir_all(library.join("wallets"))?;
    fs::create_dir(library.join("providers"))?;
    fs::copy(
        lab.path.join("attachment.json"),
        library.join("attachment.json"),
    )?;
    for role in ["network", "ids", "ncs"] {
        let id = lab.attachment.role(role)?.id.to_string();
        std::os::unix::fs::symlink(lab.providers.join(&id), library.join("providers").join(id))?;
    }
    let id = lab.attachment.role("catalog-b")?.id.to_string();
    fs::rename(lab.providers.join(&id), library.join("providers").join(id))?;
    fs::rename(
        lab.path.join("wallets/catalog-b.json"),
        library.join("wallets/catalog-b.json"),
    )?;
    assert_eq!(fs::read_dir(library.join("wallets"))?.count(), 1);
    assert!(r.browse("catalog-a").is_err());
    Ok(())
}
#[then("a fresh player gets the identical edition through the second catalog and plays it")]
fn survivor(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    // The catalog can choose its listings without any issuer or network-admin private wallet.
    r.ok(
        crate::service_fixture(),
        &["list", "library", "catalog-b", "edition"],
    )?;
    let rows = r.ok(
        crate::service_fixture(),
        &[
            "browse",
            "catalog-b",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--",
            crate::service_fixture(),
            "serve-catalog",
            "library",
            "catalog-b",
        ],
    )?;
    assert!(String::from_utf8(rows.stdout)?.contains(&r.id()?));
    r.ok(
        crate::service_fixture(),
        &[
            "open",
            "catalog-b",
            &r.id()?,
            "listing",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--",
            crate::service_fixture(),
            "serve-catalog",
            "library",
            "catalog-b",
        ],
    )?;
    assert_eq!(r.read("edition")?, r.read("listing")?);
    r.stats(&[], "fresh.webm")?;
    assert_eq!(r.read("fresh.webm")?, r.full()?);
    Ok(())
}
#[when("an observer browses the catalog and attempts playback with the reader's pass")]
fn stranger(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-a")?;
    r.admit("2000000")?;
    assert!(String::from_utf8(r.browse("catalog-a")?)?.contains("Night screening"));
    let o = r.play("village/wallets/observer.json", &[])?;
    ensure!(
        !o.status.success()
            && o.stdout.is_empty()
            && String::from_utf8_lossy(&o.stderr).contains("pass does not cover"),
        "unexpected observer outcome"
    );
    Ok(())
}
#[then("the catalog lists the film and the archive records zero delivery")]
fn no_spend(w: &mut World) -> Result<()> {
    assert_eq!(Run(&w.temp.0).traffic()?, 0);
    Ok(())
}
#[when("the member attempts an ordinary read and plays with a tiny delivery allowance")]
fn budget(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-a")?;
    r.admit("8000")?;
    let n = Lab::open(&w.temp.0.join("village"))?;
    let e: Signed<Edition> = load(&w.temp.0.join("edition"))?;
    let actor = n.wallet("reader")?;
    let host = n.wallet("archive")?;
    let block = transfer::archive_client::ArchiveClient {
        network: &n,
        host: &host,
    }
    .read(&actor, now()?, |f| f(e.body.root))?;
    ensure!(trust_tests::crypto::Address::of(&block) == e.body.root);
    assert_eq!(r.traffic()?, 0);
    let rejected = r.play("village/wallets/reader.json", &[])?;
    assert!(!rejected.status.success() && rejected.stdout.is_empty());
    ensure!(String::from_utf8_lossy(&rejected.stderr).contains("byte limit"));
    Ok(())
}
#[then("the direct purchase succeeds and the first unfunded batch emits no segment")]
fn bounded(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let used = r.traffic()?;
    assert!(used > 0 && used < 8000);
    assert_eq!(r.account()?.body.matched_bytes, used);
    Ok(())
}
#[then("reissuing the pass preserves the original budget and usage")]
fn retry(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let account = r.account()?.reference()?;
    r.admit("8000")?;
    assert!(r.admit("16000").is_err());
    assert_eq!(r.account()?.reference()?, account);
    Ok(())
}
#[when("Jo publishes a separate edition after the archive grants storage capacity")]
fn second_publisher(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let args = [
        "publish",
        "--publisher",
        "jo",
        "village",
        "source/film.m3u8",
        "Jo's cut",
        "jo-edition",
    ];
    assert!(!r.cmd(crate::service_fixture(), &args)?.status.success());
    r.ok(
        crate::service_fixture(),
        &["capacity", "village", "jo", "--bytes", "2000000"],
    )?;
    r.ok(crate::service_fixture(), &args)?;
    assert!(
        !r.cmd(
            crate::service_fixture(),
            &["list", "village", "catalog-b", "jo-edition"]
        )?
        .status
        .success()
    );
    r.ok(
        crate::service_fixture(),
        &[
            "list",
            "--publisher",
            "jo",
            "village",
            "catalog-b",
            "jo-edition",
        ],
    )?;
    Ok(())
}
#[then("a catalog lists it under Jo's credential and Jo's member can play it")]
fn independent(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let e: Signed<Edition> = load(&w.temp.0.join("jo-edition"))?;
    r.ok(
        crate::service_fixture(),
        &[
            "open",
            "--publisher",
            "jo",
            "catalog-b",
            &e.reference()?.to_string(),
            "listing",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--",
            crate::service_fixture(),
            "serve-catalog",
            "village",
            "catalog-b",
        ],
    )?;
    r.ok(
        crate::service_fixture(),
        &[
            "admit",
            "--publisher",
            "jo",
            "village",
            "jo-edition",
            "reader",
            "--bytes",
            "2000000",
            "pass",
        ],
    )?;
    r.stats(&["--start", "1", "--count", "1"], "from-jo.webm")?;
    assert_eq!(r.read("from-jo.webm")?, r.read("source/cut-01.webm")?);
    Ok(())
}

#[when("the archive has enough allowance for the first second and refuses the next batch")]
fn interrupted(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-b")?;
    // The first segment takes three full 64 KiB content blocks plus the manifest.
    let source = r.read("source/cut-00.webm")?;
    let cap = (source.len().div_ceil(trust_tests::objects::BLOCK)
        * (trust_tests::objects::BLOCK + 40)
        + 8192)
        .to_string();
    r.admit(&cap)?;
    let run = r.play("village/wallets/reader.json", &[])?;
    ensure!(
        !run.status.success() && String::from_utf8_lossy(&run.stderr).contains("byte limit"),
        "later batch should exhaust the allowance"
    );
    fs::write(w.temp.0.join("prefix.webm"), run.stdout)?;
    Ok(())
}
#[then("the player has already emitted exactly the first independently decodable segment")]
fn prefix(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    assert_eq!(r.read("prefix.webm")?, r.read("source/cut-00.webm")?);
    r.ok(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-xerror",
            "-i",
            "prefix.webm",
            "-map",
            "0:v:0",
            "-map",
            "0:a:0",
            "-f",
            "null",
            "-",
        ],
    )?;
    assert_eq!(r.account()?.body.matched_bytes, r.traffic()?);
    Ok(())
}

fn root_order(
    n: &Lab,
    pass: &trust_tests::media::meter::Pass,
) -> Result<trust_tests::media::meter::Get> {
    use trust_tests::{
        crypto::Id,
        media::meter::Get,
        screening::{Batch, list_digest},
    };
    let viewer = n.wallet("reader")?;
    let salt = trust_tests::crypto::random()?;
    let addresses = vec![pass.access.body.release];
    let order = viewer.sign(Batch {
        authorization: pass.terms.reference()?,
        provider: n.attachment.role("archive")?,
        nonce: Id::new()?,
        count: 1,
        list_digest: list_digest(salt, &addresses)?,
        introduction: None,
    })?;
    Ok(Get {
        terms: pass.terms.clone(),
        order,
        salt,
        addresses,
    })
}

fn dispatch_root(n: &Lab, get: &trust_tests::media::meter::Get) -> Result<()> {
    n.call(
        &n.wallet("reader")?,
        "archive",
        Pattern::Command,
        get,
        |host, caller, get| trust_tests::media::meter::dispatch(n, host, caller, get),
    )?;
    Ok(())
}

#[when("the member submits the same signed root-block order twice")]
fn duplicate(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    let n = Lab::open(&w.temp.0.join("village"))?;
    let get = root_order(&n, &load(&w.temp.0.join("pass"))?)?;
    dispatch_root(&n, &get)?;
    fs::write(w.temp.0.join("before-replay"), r.traffic()?.to_string())?;
    let denied = dispatch_root(&n, &get)
        .err()
        .context("duplicate batch accepted")?;
    ensure!(denied.to_string().contains("already dispatched"));
    Ok(())
}
#[then("the second dispatch is refused with the original archive usage intact")]
fn once(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let prior = String::from_utf8(r.read("before-replay")?)?.parse::<u64>()?;
    assert!(prior > 0);
    assert_eq!(r.traffic()?, prior);
    Ok(())
}

mod budget;
mod exit;
mod hardening;
mod indexed;
mod operators;
mod performance;
mod purchase;
