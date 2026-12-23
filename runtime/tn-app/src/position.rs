//! Local viewing history belongs to the participant. A bookmark carries no
//! handle, decryption key, supplier information or permission to read.
use anyhow::{Result, ensure};
use local_storage::{Installation, Space};
use trust_network::{Credential, Id, Signed, resources::Record};

pub struct Position {
    space: Space,
    edition: String,
    seconds: u32,
    current: u32,
}

impl Position {
    /// Call after verifying the original author's signed record. A share
    /// revision can change order without changing any of these records.
    pub fn open(
        host: &Installation,
        network: Credential,
        persona: Id,
        original: &Signed<Record>,
        seconds: u32,
    ) -> Result<Self> {
        ensure!(seconds > 0, "empty recording");
        let space = host.scope(network, persona, "desktop/playback-v1")?;
        let edition = original.reference()?.to_string();
        let current = space
            .load::<u32>(&edition)?
            .filter(|p| *p < seconds)
            .unwrap_or(0);
        Ok(Self {
            space,
            edition,
            seconds,
            current,
        })
    }

    pub fn current(&self) -> u32 {
        self.current
    }

    pub fn duration(&self) -> u32 {
        self.seconds
    }

    /// Track presented seconds only. Completion returns the next play to zero.
    pub fn remember(&mut self, position: u32) -> Result<()> {
        ensure!(position < self.seconds, "outside recording");
        if self.current != position {
            if position == 0 {
                self.space.remove(&self.edition)?;
            } else {
                self.space.save(&self.edition, &position)?;
            }
            self.current = position;
        }
        Ok(())
    }
}
