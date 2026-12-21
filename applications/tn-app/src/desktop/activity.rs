//! Playback depends on an instance. The test provider owns an accepted job.
use super::{Context, Desktop, PERSONAS, Page};
use crate::media::{Entry, Player, Update};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub struct Playback {
    owner: Context,
    instance: u64,
    player: Player,
    position: u32,
}

#[derive(Default)]
pub struct Activity {
    pub film: Option<Entry>,
    pub playback: Option<Playback>,
    pub provider: Option<Provider>,
}

#[derive(Default)]
pub struct Provider {
    disconnected: bool,
    jobs: HashMap<Context, Job>,
}
struct Job {
    deadline: Instant,
    cancelled: bool,
}
impl Provider {
    pub fn start(&mut self, owner: Context) -> bool {
        if self.disconnected
            || self
                .jobs
                .get(&owner)
                .is_some_and(|job| !job.cancelled && Instant::now() < job.deadline)
        {
            return false;
        }
        self.jobs.insert(
            owner,
            Job {
                deadline: Instant::now() + Duration::from_secs(60),
                cancelled: false,
            },
        );
        true
    }

    fn query(&mut self, owner: Context, cancel: bool) -> &'static str {
        let Some(job) = self.jobs.get_mut(&owner) else {
            return "No job for this persona";
        };
        if self.disconnected {
            return "Provider offline. Status unknown";
        }
        if job.cancelled {
            return "Provider: cancelled";
        }
        if Instant::now() >= job.deadline {
            return "Provider: expired";
        }
        if cancel {
            job.cancelled = true;
            "Provider: cancellation accepted"
        } else {
            "Provider: running"
        }
    }
}

impl Activity {
    pub fn play(&mut self, page: &Page) -> bool {
        let Some(film) = &self.film else { return false };
        let Ok(player) = Player::launch(film, None) else {
            return false;
        };
        self.playback = Some(Playback {
            owner: page.context,
            instance: page.instance,
            player,
            position: 0,
        });
        true
    }

    pub fn controls(&self) -> Option<String> {
        let p = self.playback.as_ref()?;
        let state = if p.player.started {
            "Playing"
        } else {
            "Starting"
        };
        Some(format!(
            "{}  {state} {}s  F6 Stop",
            PERSONAS[p.owner.persona], p.position
        ))
    }

    pub fn poll(&mut self, active: &Page, history: &[Page]) -> bool {
        let Some(p) = &mut self.playback else {
            return false;
        };
        let live = std::iter::once(active)
            .chain(history)
            .any(|page| page.instance == p.instance && page.context == p.owner && !page.lost());
        if live {
            match p.player.poll(self.film.as_ref().unwrap().seconds) {
                Ok(Some(Update::Playing(pos))) => {
                    p.player.started = true;
                    p.position = pos;
                    return true;
                }
                Ok(None) => return false,
                _ => (),
            }
        }
        self.playback = None;
        true
    }
}

impl Desktop {
    pub fn activity_page(&mut self, refresh: bool, cancel: bool) {
        let Some(provider) = &mut self.activity.provider else {
            return;
        };
        let answer = provider.query(self.context, cancel);
        let rows = ["Refresh job", "Cancel job", answer];
        if refresh {
            self.page.rows = rows.into_iter().map(str::to_owned).collect();
        } else {
            self.open("Activity", &rows);
        }
    }

    pub fn provider_event(&mut self, event: &str) {
        if let Some(provider) = &mut self.activity.provider {
            match event {
                "disconnect" => provider.disconnected = true,
                "reconnect" => provider.disconnected = false,
                "expire" => {
                    if let Some(job) = provider.jobs.get_mut(&self.context) {
                        job.deadline = Instant::now();
                    }
                }
                _ => (),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_owns_cancellation_and_expiry() {
        let mut p = Provider::default();
        let owner = Context::default();
        assert!(p.start(owner));
        assert!(!p.start(owner));
        assert_eq!(
            p.query(
                Context {
                    persona: 1,
                    ..owner
                },
                true
            ),
            "No job for this persona"
        );
        p.disconnected = true;
        assert_eq!(p.query(owner, true), "Provider offline. Status unknown");
        p.disconnected = false;
        assert_eq!(p.query(owner, false), "Provider: running");
        assert_eq!(p.query(owner, true), "Provider: cancellation accepted");
        assert_eq!(p.query(owner, false), "Provider: cancelled");
        assert!(p.start(owner));
        p.jobs.get_mut(&owner).unwrap().deadline = Instant::now();
        assert_eq!(p.query(owner, true), "Provider: expired");
    }
}
