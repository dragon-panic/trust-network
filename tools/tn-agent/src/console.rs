//! Only the agent reads the controlling terminal. The pipe mode is explicit,
//! for test fixtures and a trusted supervisor with a private input channel.
use anyhow::{Result, ensure};
use std::{
    fs::{File, OpenOptions},
    io::{self, IsTerminal, Read, Write},
    os::fd::{AsFd, AsRawFd, RawFd},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub fn ready(fd: RawFd, until: Instant) -> io::Result<()> {
    let poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    wait(&mut [poll], until)
}

pub fn wait(fds: &mut [libc::pollfd], until: Instant) -> io::Result<()> {
    let timeout = until.saturating_duration_since(Instant::now());
    // SAFETY: fds points to initialized pollfds for the duration of the call.
    let n = unsafe {
        libc::poll(
            fds.as_mut_ptr(),
            fds.len() as libc::nfds_t,
            timeout.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32,
        )
    };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    if n == 0 || Instant::now() >= until {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

struct Echo(RawFd, libc::termios);
impl Echo {
    fn hide(fd: RawFd) -> io::Result<Self> {
        let mut old = std::mem::MaybeUninit::uninit();
        // SAFETY: tcgetattr initializes old on success. The file stays open
        // until the guard restores its settings.
        unsafe {
            if libc::tcgetattr(fd, old.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            let old = old.assume_init();
            let mut quiet = old;
            quiet.c_lflag &= !(libc::ECHO | libc::ECHONL);
            if libc::tcsetattr(fd, libc::TCSAFLUSH, &quiet) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(fd, old))
        }
    }
}
impl Drop for Echo {
    fn drop(&mut self) {
        // SAFETY: restore the same terminal's initialized settings.
        unsafe {
            libc::tcsetattr(self.0, libc::TCSAFLUSH, &self.1);
        }
    }
}

pub struct Console {
    input: File,
    output: Box<dyn Write>,
    tty: bool,
}
impl Console {
    /// A scheduled backup has no permission to prompt for new authority.
    pub fn unattended() -> Result<Self> {
        Ok(Self {
            input: File::open("/dev/null")?,
            output: Box::new(io::sink()),
            tty: false,
        })
    }
    pub fn open(pipe: bool) -> Result<Self> {
        if pipe {
            ensure!(
                !io::stdin().is_terminal(),
                "--console-stdin requires a private pipe"
            );
            Ok(Self {
                input: io::stdin().as_fd().try_clone_to_owned()?.into(),
                output: Box::new(io::stderr()),
                tty: false,
            })
        } else {
            let tty = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
            Ok(Self {
                input: tty.try_clone()?,
                output: Box::new(tty),
                tty: true,
            })
        }
    }
    fn line(&mut self, prompt: &str, until: Instant) -> Result<Zeroizing<Vec<u8>>> {
        write!(self.output, "{prompt}")?;
        self.output.flush()?;
        let mut line = Zeroizing::new(Vec::with_capacity(1024));
        loop {
            ready(self.input.as_raw_fd(), until)?;
            let mut byte = Zeroizing::new([0]);
            self.input.read_exact(&mut *byte)?;
            if byte[0] == b'\n' {
                return Ok(line);
            }
            ensure!(line.len() < 1024, "input too long");
            line.push(byte[0]);
        }
    }
    pub fn reveal(&mut self, fields: &[(&str, &[u8])]) -> Result<()> {
        ensure!(self.tty, "reveal requires a controlling terminal");
        for (label, bytes) in fields {
            let value = std::str::from_utf8(bytes)?;
            ensure!(!value.chars().any(char::is_control), "invalid secret text");
            writeln!(self.output, "{label}  {value}")?;
        }
        self.output.flush()?;
        Ok(())
    }
    pub fn private_field(&mut self, prompt: &str) -> Result<Zeroizing<Vec<u8>>> {
        let _echo = if self.tty {
            Some(Echo::hide(self.input.as_raw_fd())?)
        } else {
            None
        };
        let secret = self.line(prompt, Instant::now() + Duration::from_secs(300))?;
        writeln!(self.output)?;
        Ok(secret)
    }
    pub fn password(&mut self, prompt: &str) -> Result<Zeroizing<Vec<u8>>> {
        let secret = self.private_field(prompt)?;
        ensure!(!secret.is_empty(), "empty passphrase");
        Ok(secret)
    }
    pub fn new_password(&mut self) -> Result<Zeroizing<Vec<u8>>> {
        let secret = self.password("New passphrase > ")?;
        ensure!(
            secret == self.password("Repeat passphrase > ")?,
            "passphrases differ"
        );
        Ok(secret)
    }
    pub fn decision(&mut self, prompt: &str, until: Instant) -> Result<String> {
        if self.tty {
            // SAFETY: discard typeahead so each decision follows its prompt.
            ensure!(
                unsafe { libc::tcflush(self.input.as_raw_fd(), libc::TCIFLUSH) } == 0,
                "failed to flush terminal"
            );
        }
        let answer = self.line(prompt, until)?;
        Ok(std::str::from_utf8(&answer)?.to_owned())
    }
    pub fn approve(&mut self, details: &str, until: Instant) -> Result<()> {
        let answer = self.decision(
            &format!("\n{details}\nApprove this request? Type yes > "),
            until,
        )?;
        ensure!(answer == "yes", "confirmation declined");
        Ok(())
    }
}
