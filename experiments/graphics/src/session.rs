//! Synthetic host controls. No service dispatcher, files or device access.
use crate::{
    batch::Frame,
    engine::Guest,
    package::{Admission, DISPLAY, Installed, install},
};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    pub release: String,
    pub instance: u64,
    pub persona: String,
    pub context: String,
}

#[derive(Clone)]
pub struct Save {
    owner: Owner,
    bytes: Vec<u8>,
    paused: bool,
}

#[derive(Default)]
pub struct Mixer {
    // 4 short mono voices, up to 100 ms each at 8 kHz.
    voices: Vec<std::collections::VecDeque<i16>>,
    pub muted: bool,
    volume: u8,
}
impl Mixer {
    pub fn play(&mut self, samples: &[i16]) -> bool {
        if self.voices.len() == 4 || samples.is_empty() || samples.len() > 800 {
            return false;
        }
        self.voices.push(samples.iter().copied().collect());
        true
    }
    pub fn volume(&mut self, v: u8) {
        self.volume = v.min(100);
    }
    pub fn next_sample(&mut self) -> i16 {
        let sum: i32 = self
            .voices
            .iter_mut()
            .filter_map(|v| v.pop_front())
            .map(i32::from)
            .sum();
        self.voices.retain(|v| !v.is_empty());
        if self.muted {
            0
        } else {
            (sum * i32::from(self.volume) / 100).clamp(-32768, 32767) as i16
        }
    }
    pub fn stop(&mut self) {
        self.voices.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Background,
    Active,
    Review,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u32, u64);

pub struct Session {
    app: Installed,
    guest: Guest,
    owner: Owner,
    ticket: Ticket,
    focus: Focus,
    state: Vec<u8>,
    pending: Option<Vec<u8>>,
    paused: bool,
    pub reduced_motion: bool,
    pub held: Option<i32>,
    pub touch: Option<(i32, i32)>,
    pub mixer: Mixer,
    clock: u64,
    pub drops: usize,
    pub draws: usize,
}

impl Session {
    pub fn new(pkg: &[u8], instance: u64, persona: &str, context: &str) -> Result<Self, String> {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        #[allow(deprecated)] // try_update is newer than Rust 1.89.
        let handle = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |h| h.checked_add(1))
            .map_err(|_| "no more sessions")?;
        let Admission::Graphics(app) = install(pkg, DISPLAY, handle)? else {
            return Err("text only".into());
        };
        let owner = Owner {
            release: app.release.clone(),
            instance,
            persona: persona.into(),
            context: context.into(),
        };
        let guest = app.program.start()?;
        Ok(Self {
            app,
            guest,
            owner,
            ticket: Ticket(handle, 0),
            focus: Focus::Background,
            state: Vec::new(),
            pending: None,
            paused: false,
            reduced_motion: false,
            held: None,
            touch: None,
            mixer: Mixer::default(),
            clock: 0,
            drops: 0,
            draws: 0,
        })
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn view(&self) -> &serde_json::Value {
        &self.app.area.view
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    pub fn state(&self) -> &[u8] {
        &self.state
    }
    pub fn focus(&self) -> Focus {
        self.focus
    }
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    fn supports(&self, name: &str) -> bool {
        self.app.features.iter().any(|s| s == name)
    }
    pub fn suspend(&mut self, why: Focus) {
        assert_ne!(why, Focus::Active);
        if self.focus == Focus::Lost {
            return;
        }
        self.focus = why;
        self.ticket.1 += 1;
        self.held = None;
        self.touch = None;
        self.pending = None;
        self.mixer.stop();
        self.clock = 0;
    }
    // Only the trusted host changes focus. Do not infer focus from a new picture.
    pub fn activate(&mut self) -> Result<Ticket, String> {
        if self.focus != Focus::Background {
            return Err("no focus".into());
        }
        self.focus = Focus::Active;
        self.ticket.1 += 1;
        if !self.state.is_empty() {
            self.submit(6, 0, 0)?;
        }
        Ok(self.ticket)
    }
    pub fn restore(&mut self, save: &Save) -> Result<(), String> {
        if self.focus != Focus::Background
            || !self.state.is_empty()
            || save.owner.release != self.owner.release
            || save.owner.persona != self.owner.persona
            || save.owner.context != self.owner.context
        {
            return Err("incompatible save".into());
        }
        self.guest.restore(&save.bytes)?;
        self.state = save.bytes.clone();
        self.paused = save.paused;
        Ok(())
    }
    pub fn decide(
        &mut self,
        ticket: Ticket,
        allow: bool,
        slot: &mut Option<Save>,
    ) -> Result<(), String> {
        if self.focus != Focus::Review || self.ticket != ticket || self.state.is_empty() {
            return Err("stale decision".into());
        }
        if allow {
            *slot = Some(Save {
                owner: self.owner.clone(),
                bytes: self.state.clone(),
                paused: self.paused,
            });
        }
        self.suspend(Focus::Background);
        Ok(())
    }
    fn check(&self, t: Ticket) -> Result<(), String> {
        if self.focus != Focus::Active || t != self.ticket {
            return Err("inactive surface".into());
        }
        Ok(())
    }
    fn submit(&mut self, k: u32, a: i32, b: i32) -> Result<(), String> {
        let [w, h] = self.app.area.size;
        let result = self
            .guest
            .step(k, a, b, self.ticket.0)
            .and_then(|(state, batch)| {
                let pixels = Frame::decode(&batch, w, h, &self.app.image)?.paint();
                self.state = state;
                if self.pending.replace(pixels).is_some() {
                    self.drops += 1;
                }
                self.draws += 1;
                Ok(())
            });
        if result.is_err() {
            self.suspend(Focus::Lost);
        }
        result
    }
    pub fn recreate(&mut self, pkg: &[u8]) -> Result<(), String> {
        if self.focus != Focus::Background || crate::package::digest(pkg) != self.owner.release {
            return Err("wrong release or focus".into());
        }
        let replacement = Self::new(
            pkg,
            self.owner.instance,
            &self.owner.persona,
            &self.owner.context,
        )?;
        self.app.image = replacement.app.image;
        self.ticket = replacement.ticket;
        Ok(())
    }
    pub fn present(&mut self) -> Option<Vec<u8>> {
        self.pending.take()
    }
    pub fn initialize(&mut self, figures: i32, seed: i32) -> Result<(), String> {
        self.check(self.ticket)?;
        if !self.state.is_empty() {
            return Err("already running".into());
        }
        self.submit(0, figures, seed)
    }
    pub fn choice(&mut self, t: Ticket, index: usize) -> Result<(), String> {
        self.check(t)?;
        if index >= self.app.area.choices.len() {
            return Err("unknown control".into());
        }
        self.submit(4, (index + 1) as i32, 0)
    }
    pub fn pointer(&mut self, t: Ticket, pos: [i32; 2], viewport: [i32; 2]) -> Result<(), String> {
        self.check(t)?;
        let [w, h] = self.app.area.size.map(|n| n as f64);
        let [vw, vh] = viewport.map(f64::from);
        let scale = (vw / w).min(vh / h);
        let x = (pos[0] as f64 - (vw - w * scale) / 2.) / scale;
        let y = (pos[1] as f64 - (vh - h * scale) / 2.) / scale;
        if scale <= 0. || !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
            return Err("outside area".into());
        }
        self.touch = Some((x as i32, y as i32));
        self.submit(3, x as i32, y as i32)
    }
    pub fn pointer_up(&mut self, t: Ticket) -> Result<(), String> {
        self.check(t)?;
        self.touch = None;
        Ok(())
    }
    pub fn key(&mut self, t: Ticket, delta: Option<i32>) -> Result<(), String> {
        self.check(t)?;
        self.held = delta;
        if let Some(dx) = delta {
            self.submit(2, dx, 0)?;
        }
        Ok(())
    }
    pub fn gamepad(&mut self, t: Ticket, button: usize, mapping: &[usize]) -> Result<(), String> {
        if !self.supports("gamepad/1") {
            return Err("no gamepad".into());
        }
        self.choice(t, *mapping.get(button).ok_or("unmapped button")?)
    }
    pub fn pause(&mut self, t: Ticket) -> Result<(), String> {
        self.check(t)?;
        self.submit(5, 0, 0)?;
        self.paused = !self.paused;
        self.clock = 0;
        Ok(())
    }
    pub fn scheduled(&self) -> bool {
        self.focus == Focus::Active
            && !self.paused
            && !self.reduced_motion
            && self.supports("ticks/1")
    }
    pub fn elapsed(&mut self, ms: u32) -> Result<(), String> {
        if self.scheduled() {
            // Discard sleep time and fractional debt over four steps.
            self.clock = (self.clock + u64::from(ms) * 60).min(4000);
            let steps = self.clock / 1000;
            self.clock %= 1000;
            if steps > 0 {
                self.submit(1, steps as i32, 0)?;
            }
        }
        Ok(())
    }
}
