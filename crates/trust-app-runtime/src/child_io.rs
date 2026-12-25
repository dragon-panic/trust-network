//! Bounded pipe transfers for installed children.
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
};
use std::{
    io::{self, Read, Write},
    os::fd::AsFd,
    process::Child,
    time::{Duration, Instant},
};

/// Enable nonblocking transfers. The flag applies to all descriptors sharing
/// this open file description, so use a dedicated endpoint.
pub fn nonblocking(pipe: &impl AsFd) -> io::Result<()> {
    fcntl_setfl(pipe, fcntl_getfl(pipe)? | OFlags::NONBLOCK)?;
    Ok(())
}

// A short transfer never renews the budget. Poll alone is insufficient for
// writes larger than the available space in the kernel pipe buffer.
/// Wait until activity or closure, without extending the deadline after a
/// signal. Use a nonblocking pipe and handle EOF and errors on the next I/O.
pub fn wait(pipe: &impl AsFd, flags: PollFlags, end: Instant) -> io::Result<()> {
    loop {
        let left = end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        let timeout = Timespec::try_from(left).unwrap();
        match poll(&mut [PollFd::new(pipe, flags)], Some(&timeout)) {
            Ok(0) => return Err(io::ErrorKind::TimedOut.into()),
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(e.into()),
        }
    }
}

/// Write a complete buffer by the given deadline. Call [`nonblocking`] first.
/// The peer may already have received a prefix if this fails.
pub fn send(pipe: &mut (impl Write + AsFd), mut bytes: &[u8], end: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        wait(pipe, PollFlags::OUT, end)?;
        match pipe.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn receive(
    pipe: &mut (impl Read + AsFd),
    mut bytes: &mut [u8],
    end: Instant,
) -> io::Result<()> {
    while !bytes.is_empty() {
        wait(pipe, PollFlags::IN, end)?;
        match pipe.read(bytes) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => bytes = &mut bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn expect(child: &mut Child, expected: &[u8; 4], end: Instant) -> io::Result<()> {
    let mut header = [0; 4];
    receive(child.stdout.as_mut().unwrap(), &mut header, end)?;
    if &header != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// Exchange one input for a fixed-size response after the helper signals
/// confinement. Take ownership of the child so every failure reaps it.
/// Both output pipes must close with no unexpected bytes.
pub fn exchange<const N: usize>(
    child: Child,
    ready: &[u8; 4],
    input: &[u8],
    timeout: Duration,
) -> io::Result<[u8; N]> {
    let mut reply = [0; N];
    exchange_into(child, ready, input, timeout, &mut reply)?;
    Ok(reply)
}

/// As for `exchange`, with a caller-sized output buffer for large pixel planes.
/// Discard the entire buffer on failure.
pub fn exchange_into(
    mut child: Child,
    ready: &[u8; 4],
    input: &[u8],
    timeout: Duration,
    reply: &mut [u8],
) -> io::Result<()> {
    let mut transfer = || -> io::Result<()> {
        let end = Instant::now() + timeout;
        let mut writer = child.stdin.take().ok_or(io::ErrorKind::InvalidInput)?;
        nonblocking(&writer)?;
        nonblocking(child.stderr.as_ref().ok_or(io::ErrorKind::InvalidInput)?)?;
        nonblocking(child.stdout.as_ref().ok_or(io::ErrorKind::InvalidInput)?)?;
        expect(&mut child, ready, end)?;
        send(&mut writer, input, end)?;
        drop(writer);
        receive(child.stdout.as_mut().unwrap(), reply, end)?;
        loop {
            if Instant::now() >= end {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if let Some(status) = child.try_wait()? {
                if !status.success()
                    || child.stdout.as_mut().unwrap().read(&mut [0])? != 0
                    || child
                        .stderr
                        .as_mut()
                        .ok_or(io::ErrorKind::InvalidInput)?
                        .read(&mut [0])?
                        != 0
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let result = transfer();
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn helper(script: &str) -> Child {
        Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    #[test]
    fn accept_only_a_complete_successful_reply() {
        let run = |script| exchange::<1>(helper(script), b"TEST", b"x", Duration::from_secs(2));
        assert_eq!(run("printf TEST; cat").unwrap(), [b'x']);
        for bad in [
            "printf NOPE; cat",
            "printf TEST; cat >/dev/null",
            "printf TEST; cat; printf extra",
            "printf TEST; cat; printf extra >&2",
            "printf TEST; cat; exit 1",
        ] {
            assert!(run(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_stalled_probe_is_reaped_even_if_the_input_fills_the_pipe() {
        let child = helper("printf TEST; exec sleep 20");
        let pid = child.id();
        let response = exchange::<1>(
            child,
            b"TEST",
            &vec![1; 2 << 20],
            Duration::from_millis(100),
        );
        assert_eq!(response.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}
