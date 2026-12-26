//! Playback depends on an instance. The test provider owns an accepted job.
use super::{Context, Desktop, Page};
use crate::desktop::PageKind;
use crate::media::{Entry, Player, Recording, Update};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub(super) enum Selection {
    Catalog(usize),
    File(Box<Recording>),
    Publication(Box<Recording>),
    Photo(std::fs::File),
}

pub struct Playback {
    owner: Context,
    instance: u64,
    player: Player,
    position: u32,
    paused: bool,
    source: Entry,
    recording: Option<Box<Recording>>,
    photo: Option<std::fs::File>,
    public: bool,
    checked: Instant,
}

#[derive(Default)]
pub struct Activity {
    pub films: Vec<Entry>,
    pub catalog_generation: u64,
    pub screening: Option<crate::media::screening::Service>,
    pub playback: Option<Playback>,
    pub provider: Option<Provider>,
    last_job: HashMap<Context, (Instant, &'static str)>,
    last_stop: Option<(Context, Instant)>,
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

#[derive(Clone, Copy, Debug)]
pub enum Transport {
    Pause,
    Resume,
    Toggle,
    Seek(u32),
    Skip(i32),
    Stop,
}

impl Activity {
    // Both paths enter here after the source-specific disclosures and
    // approvals. A private file must never consult a configured paid source.
    pub(super) fn present(&mut self, page: &Page, selection: Selection) -> bool {
        if page.lost() {
            return false;
        }
        let public = matches!(&selection, Selection::Publication(_) | Selection::Photo(_));
        let mut photo = None;
        let (source, position, recording) = match selection {
            Selection::Catalog(slot) => {
                let Some(film) = self.films.get(slot).cloned() else {
                    return false;
                };
                let source = match &self.screening {
                    Some(service) => match service.prepare(film) {
                        Ok(source) => source,
                        Err(_) => return false,
                    },
                    None => film,
                };
                (source, 0, None)
            }
            Selection::Photo(file) => {
                let source = Entry::photo(&file);
                photo = Some(file);
                (source, 0, None)
            }
            Selection::File(recording) | Selection::Publication(recording) => (
                Entry::sealed(&recording.file, recording.position.duration()),
                recording.position.current(),
                Some(recording),
            ),
        };
        self.playback = None;
        let Ok(player) = Player::launch(&source, Some(position)) else {
            return false;
        };
        self.playback = Some(Playback {
            owner: page.context,
            instance: page.instance,
            player,
            position,
            paused: false,
            source,
            recording,
            photo,
            public,
            checked: Instant::now(),
        });
        true
    }

    pub(super) fn remember_job(&mut self, owner: Context, status: &'static str) {
        self.last_job.insert(owner, (Instant::now(), status));
    }

    /// This view reads only the host's last observations, including when
    /// the remote job is still alive after leaving its initiating view.
    pub(super) fn current(&self, owner: Context) -> Vec<String> {
        let mut rows = Vec::new();
        if let Some(p) = self.playback.as_ref().filter(|p| p.owner == owner) {
            let state = if p.paused {
                "Paused"
            } else if p.player.started {
                "Playing"
            } else {
                "Starting"
            };
            rows.push(format!("Local player  {state}  observed now"));
        } else if let Some((subject, at)) = self.last_stop
            && subject == owner
        {
            rows.push(format!(
                "Stopped here  local player  {}s ago",
                at.elapsed().as_secs()
            ));
        } else {
            rows.push("No local player observed".into());
        }
        if let Some((at, status)) = self.last_job.get(&owner) {
            rows.push(format!(
                "Simulated job provider  {status}  {}s ago",
                at.elapsed().as_secs()
            ));
            rows.push("Last observation only. Refresh separately in Activity.".into());
        }
        rows
    }

    pub fn controls(&self, subject: &str) -> Option<String> {
        let p = self.playback.as_ref()?;
        if p.photo.is_some() {
            let state = if p.player.started {
                "Showing"
            } else {
                "Opening"
            };
            return Some(format!("{subject}  {state} photograph  F6 Close"));
        }
        let state = if p.paused {
            "Paused"
        } else if p.player.started {
            "Playing"
        } else {
            "Starting"
        };
        Some(format!(
            "{subject}  {state} {}  00:{:02} / 00:{:02}  F6 Stop  F7 Pause/Resume  F8/F9 Seek",
            p.source.label, p.position, p.source.seconds
        ))
    }

    pub(super) fn playing_for(&self, instance: u64) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|p| p.instance == instance)
    }

    pub fn running(&self) -> bool {
        self.playback.as_ref().is_some_and(|p| !p.paused)
    }
}

impl Desktop {
    pub fn control_playback(&mut self, command: Transport) {
        self.transport(command, false)
    }

    pub(super) fn approved_seek(&mut self, instance: u64, target: u32) {
        if self
            .activity
            .playback
            .as_ref()
            .is_some_and(|p| p.instance == instance && p.source.metered())
        {
            self.transport(Transport::Seek(target), true);
        } else {
            self.notice = "Playback no longer active";
        }
    }

    fn transport(&mut self, command: Transport, approved: bool) {
        use Transport::*;
        if matches!(command, Stop) {
            if self.activity.playback.take().is_some() {
                self.activity.last_stop = Some((self.context, Instant::now()));
            }
            self.notice = "Playback stopped";
            return;
        }
        let Some(mut p) = self.activity.playback.take() else {
            self.notice = "No playback";
            return;
        };
        if p.photo.is_some() {
            self.activity.playback = Some(p);
            self.notice = "Use Stop to close the photograph";
            return;
        }
        let command = match command {
            Toggle if p.paused => Resume,
            Toggle => Pause,
            Skip(delta) => Seek(p.position.saturating_add_signed(delta)),
            c => c,
        };
        let result = match command {
            Pause if p.player.started && !p.paused => p.player.command(b'p'),
            Resume if p.paused => p.player.command(b'r'),
            Seek(target) if p.player.started && target < p.source.seconds => {
                if p.source.metered() && !approved {
                    self.ask_seek(p.instance, target, &p.source);
                    self.activity.playback = Some(p);
                    return;
                }
                // Reap the old pair before allowing another read of this same revision.
                drop(p.player);
                let Ok(next) = Player::launch(&p.source, Some(target)) else {
                    self.notice = "Playback unavailable";
                    return;
                };
                p.player = next;
                p.position = target;
                p.paused = false;
                Ok(())
            }
            _ => {
                self.activity.playback = Some(p);
                self.notice = "Invalid playback command";
                return;
            }
        };
        if result.is_ok() {
            self.activity.playback = Some(p);
        } else {
            self.notice = "Playback unavailable";
        }
    }

    pub fn poll_playback(&mut self) -> bool {
        if self.activity.playback.is_some() {
            self.observe_device();
        }
        let Some(p) = &mut self.activity.playback else {
            return false;
        };
        let owner = std::iter::once(&self.page)
            .chain(&self.history)
            .find(|page| page.instance == p.instance && page.context == p.owner && !page.lost());
        let Some(page) = owner else {
            self.activity.playback = None;
            return true;
        };
        if p.instance != self.page.instance
            && (!self.capacity.background()
                || page
                    .guest
                    .as_ref()
                    .is_some_and(|guest| !self.capacity.app_background(guest.pin.release_digest())))
        {
            self.activity.playback = None;
            self.notice = "Background playback off. Return to the app to play again";
            return true;
        }
        if (p.recording.is_some() || p.public) && p.checked.elapsed() >= Duration::from_secs(1) {
            let authorized = if p.public {
                self.library
                    .work
                    .as_ref()
                    .and_then(|w| w.files.as_ref())
                    .and_then(|f| f.signer.as_ref())
                    .is_some_and(|s| s.check().is_ok())
            } else {
                page.files.as_ref().is_some_and(|f| f.live().is_ok())
            };
            if !authorized {
                self.notice = "Playback authorization lost";
                self.activity.playback = None;
                return true;
            }
            p.checked = Instant::now();
        }
        match p.player.poll(p.source.seconds) {
            Ok(Some(Update::Displayed)) if p.photo.is_some() => {
                p.player.started = true;
                p.paused = true;
                return true;
            }
            Ok(Some(Update::Displayed)) => self.notice = "Unexpected photo reply",
            Ok(Some(Update::Playing(pos))) => {
                if let Some(recording) = &mut p.recording
                    && recording.position.remember(pos).is_err()
                {
                    self.notice = "Could not save playback position";
                }
                p.player.started = true;
                p.position = pos;
                p.paused = false;
                return true;
            }
            Ok(Some(Update::Paused(pos))) => {
                p.position = pos;
                p.paused = true;
                return true;
            }
            Ok(None) => return false,
            Ok(Some(Update::Ended)) => {
                self.notice = if let Some(recording) = &mut p.recording
                    && recording.position.remember(0).is_err()
                {
                    "Playback complete · could not clear saved position"
                } else {
                    "Playback complete"
                };
            }
            Ok(Some(Update::Closed)) => self.notice = "Playback closed",
            Err(_) => self.notice = "Playback unavailable",
        }
        self.activity.playback = None;
        true
    }

    pub fn activity_page(&mut self, refresh: bool, cancel: bool) {
        let Some(provider) = &mut self.activity.provider else {
            return;
        };
        let answer = provider.query(self.context, cancel);
        self.activity.remember_job(self.context, answer);
        use trust_network::activity::{Operation, Outcome};
        let trace = self.library.action(
            None,
            if cancel {
                Operation::CancelJob
            } else {
                Operation::JobStatus
            },
        );
        trace.finish(if answer.contains("unknown") {
            Outcome::Unknown
        } else {
            Outcome::Simulated
        });
        let rows = ["Refresh job", "Cancel job", answer];
        if refresh {
            self.page.rows = rows.into_iter().map(str::to_owned).collect();
        } else {
            self.open(PageKind::Activity, &rows);
        }
    }

    pub fn provider_event(&mut self, event: &str) {
        if let Some(provider) = &mut self.activity.provider {
            match event {
                "disconnect" => {
                    provider.disconnected = true;
                    for (_, status) in self.activity.last_job.values_mut() {
                        if matches!(*status, "Provider accepted job" | "Provider: running") {
                            *status = "Provider offline. Status unknown";
                        }
                    }
                }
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
