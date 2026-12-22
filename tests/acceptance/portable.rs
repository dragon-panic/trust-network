//! Install the actual portable release recovered from the signed distribution.
//! Protocol-only runs verify both layers without requiring a Wasmtime worker.
use crate::binary;
use anyhow::{Result, ensure};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};
use tn_app::{
    kit::{self, Rectangle},
    studio::Photo,
};
use trust_network::{Address, Credential};

pub fn install(
    home: &Path,
    file: &[u8],
    publisher: Credential,
    worker: bool,
    allow: bool,
) -> Result<()> {
    let bundle = kit::inspect(file, publisher)?;
    let temp = home
        .parent()
        .unwrap()
        .join(format!("unpack-{}", trust_network::Id::new()?));
    fs::create_dir(&temp)?;
    fs::write(temp.join("pin"), serde_json::to_vec(&publisher)?)?;
    fs::write(temp.join("bundle"), file)?;
    let status = Command::new(binary("tn-app"))
        .env_clear()
        .current_dir(&temp)
        .args(["releases", "unpack", "pin", "bundle", "review.tnapp"])
        .stdout(Stdio::null())
        .status()?;
    ensure!(
        status.success() && fs::read(temp.join("review.tnapp"))? == bundle.release,
        "distribution changed"
    );
    if !allow {
        assert!(!home.exists());
        assert!(bundle.approve(&[]).is_err());
        return Ok(());
    }
    fs::create_dir_all(home)?;
    let approval = bundle.approve(&bundle.signed.body.capabilities)?;
    fs::write(home.join("approval"), serde_json::to_vec(&approval)?)?;
    if !worker {
        return Ok(());
    }
    fs::create_dir(home.join("packages"))?;
    for name in ["tn-app", "tn-worker"] {
        let src = binary(name);
        let dest = home.join(name);
        if fs::hard_link(&src, &dest).is_err() {
            fs::copy(&src, &dest)?;
        }
    }
    let inventory = home.join("admissions.json");
    fs::write(&inventory, b"[]")?;
    fs::set_permissions(inventory, fs::Permissions::from_mode(0o444))?;
    for (bytes, kind) in [
        (
            include_bytes!("../../experiments/local-applications/fixtures/sidebar.tnapp")
                .as_slice(),
            "home",
        ),
        (bundle.release, "application"),
    ] {
        fs::write(temp.join("candidate"), bytes)?;
        let hash = Address::of(bytes).to_string();
        for args in [
            vec!["approve", "candidate", &hash, kind],
            vec!["install", "candidate"],
        ] {
            let status = Command::new(home.join("tn-app"))
                .current_dir(&temp)
                .env_clear()
                .arg("releases")
                .args(args)
                .status()?;
            ensure!(status.success(), "admission failed")
        }
    }
    let name = bundle.signed.body.app.to_ascii_lowercase();
    assert_eq!(
        fs::read(home.join("packages").join(format!("{name}.tnapp")))?,
        bundle.release
    );
    Ok(())
}

pub fn desktop(home: &Path, app: &str, args: &[&str], events: String) -> Result<String> {
    let mut child = Command::new(home.join("tn-app"))
        .current_dir(home)
        .env_clear()
        .args(["--line", "--profile", "profile", "--shortcut", app])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    // Read concurrently so long traces cannot fill both pipes.
    let writer = std::thread::spawn(move || write!(input, "enter\n{events}quit\n"));
    let output = child.wait_with_output()?;
    writer.join().unwrap()?;
    let text = String::from_utf8(output.stdout)?;
    ensure!(
        output.status.success()
            && ![
                "Worker lost",
                "Expired or invalid control",
                "No matching control"
            ]
            .iter()
            .any(|e| text.contains(e)),
        "invalid desktop trace: {}",
        text.lines().rev().take(8).collect::<Vec<_>>().join("\n")
    );
    Ok(text)
}

pub fn develop(
    home: &Path,
    app: &str,
    photo: &Photo,
    prior: Option<Rectangle>,
    manual: Option<Rectangle>,
) -> Result<(Rectangle, String)> {
    let file = serde_json::json!({"original":photo,"recipe":prior});
    fs::write(home.join("source"), serde_json::to_vec(&file)?)?;
    let change = manual
        .map(|r| format!("change 10 {} {} {} {}\n", r.left, r.top, r.width, r.height))
        .unwrap_or_default();
    let out = desktop(
        home,
        app,
        &["--import", "source"],
        format!("activate 1\nyes\n{change}activate 2\nyes\n"),
    )?;
    ensure!(
        !out.contains("private/location") && !out.contains("secret"),
        "metadata leak"
    );
    let lines = out.replace('\n', "");
    let start = lines
        .find("Rectangle {")
        .ok_or_else(|| anyhow::anyhow!("missing preview: {out}"))?
        + "Rectangle ".len();
    let crop = serde_json::Deserializer::from_str(&lines[start..])
        .into_iter::<Rectangle>()
        .next()
        .unwrap()?;
    Ok((crop, out))
}
