//! Fault injection in the confined worker of the IPC acceptance build.
use super::*;

pub(super) fn exercise(
    mut request: ReadItem,
    fault: Option<&str>,
    input: &mut impl Read,
) -> Result<ReadItem> {
    let Some(fault) = fault else {
        return Ok(request);
    };
    if let Some(key) = fault.strip_prefix("other:") {
        // Substitute another instance reference without any system call.
        let key: Address = key.parse()?;
        request.read = serde_json::from_slice(&serde_json::to_vec(&key.as_bytes()[..16])?)?;
    } else if let Some(details) = fault.strip_prefix("probe:") {
        let (fd, home) = details.split_once(':').context("missing probe home")?;
        let fd: libc::c_int = fd.parse()?;
        ensure!(
            std::env::vars_os().next().is_none(),
            "inherited environment"
        );
        for path in [
            format!("{home}/vault.json"),
            format!("{home}/agent.sock"),
            "/proc/self/maps".into(),
            "/dev/tty".into(),
        ] {
            ensure!(
                std::fs::File::open(path).unwrap_err().raw_os_error() == Some(libc::EPERM),
                "unexpected file access"
            );
        }
        let denied = |result: i64| -> Result<()> {
            ensure!(
                result == -1 && io::Error::last_os_error().raw_os_error() == Some(libc::EPERM),
                "unexpected syscall access"
            );
            Ok(())
        };
        // The kernel must reject each operation, including use of a descriptor
        // inherited by the parent and the socket needed by the signing agent.
        unsafe {
            let mut byte = 0u8;
            denied(libc::read(fd, (&mut byte as *mut u8).cast(), 1) as i64)?;
            denied(libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0).into())?;
            denied(libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0).into())?;
            denied(libc::kill(0, 0).into())?;
            denied(libc::fork().into())?;
        }
    } else if matches!(fault, "wait" | "timeout") {
        input.read_exact(&mut [0])?;
        anyhow::bail!("unexpected input during stall")
    } else {
        anyhow::bail!("unknown worker fault")
    }
    Ok(request)
}
