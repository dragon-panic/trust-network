//! Signed finite WebM editions. Callers supply storage and delivery policy.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Statement};
use objects::MAX_FILE;
use serde::{Deserialize, Serialize};

pub mod indexed;
pub mod playlist;
pub mod progress;
mod webm;

const MAX_SEGMENTS: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub bytes: usize,
    pub duration_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub title: String,
    pub root: Address,
    pub segments: Vec<Segment>,
}
impl Statement for Edition {
    const SCHEMA: &'static str = "media/archive-webm-av1-opus/1";
}
impl Edition {
    pub fn validate(&self) -> Result<usize> {
        ensure!(
            !self.title.trim().is_empty()
                && self.title.len() <= 160
                && !self.title.chars().any(char::is_control),
            "invalid film title"
        );
        ensure!(
            (1..=MAX_SEGMENTS).contains(&self.segments.len()),
            "unsupported segment count"
        );
        self.segments.iter().try_fold(0usize, |total, s| {
            ensure!(
                s.duration_us > 0
                    && s.duration_us <= 3_600_000_000
                    && s.bytes > 0
                    && s.bytes <= MAX_FILE,
                "invalid WebM segment"
            );
            total
                .checked_add(s.bytes)
                .filter(|n| *n <= MAX_FILE)
                .context("edition exceeds archive limit")
        })
    }
}
