//! The trusted operator chooses the network and roles. Only the fixed adapter
//! can turn a reference into a pass or authorize delivery to the presenter.
use super::{Adapter, Entry, expired, receive};
use app_runtime::helper::Helper;
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    io::{ErrorKind, Result},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

#[derive(Clone, Copy)]
pub(crate) enum DeliveryAction {
    Quote,
    Admit,
    Status,
    Reconcile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    #[serde(skip)]
    path: PathBuf,
    pin: String,
    pub review: Vec<String>,
    pub paid_membership: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    label: String,
    seconds: u32,
    segment: u32,
    revision: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authorization {
    pass: String,
    through: u64,
}

fn call<T: DeserializeOwned>(path: &Path, args: &[&str]) -> Result<T> {
    let mut child = Helper::Screening.spawn(|command| {
        command
            .env_clear()
            .arg(path)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
    })?;
    let result = receive(&mut child, Duration::from_secs(10));
    let _ = child.kill();
    let _ = child.wait();
    Ok(serde_json::from_slice(&result?)?)
}

fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Service {
    pub fn open(path: PathBuf) -> Result<Self> {
        let mut service: Self = call(&path, &["inspect"])?;
        if !digest(&service.pin)
            || service.review.is_empty()
            || service
                .review
                .iter()
                .any(|s| !s.is_ascii() || s.chars().any(char::is_control))
        {
            return Err(ErrorKind::InvalidData.into());
        }
        service.path = path;
        Ok(service)
    }

    pub fn list(&self) -> Result<Vec<Entry>> {
        let rows: Vec<Listing> = call(&self.path, &["list", &self.pin])?;
        if !(1..=9).contains(&rows.len()) {
            return Err(ErrorKind::InvalidData.into());
        }
        rows.into_iter()
            .map(|row| {
                if !digest(&row.revision)
                    || !(1..=140).contains(&row.label.len())
                    || row.label.chars().any(char::is_control)
                    || !(1..=40).contains(&row.seconds)
                    || row.segment == 0
                    || !row.seconds.is_multiple_of(row.segment)
                {
                    return Err(ErrorKind::InvalidData.into());
                }
                Ok(Entry {
                    label: row.label,
                    path: self.path.clone(),
                    seconds: row.seconds,
                    revision: row.revision,
                    // Reject attempts to present an unapproved listing.
                    adapter: Some(Adapter {
                        slot: 0,
                        segment: row.segment,
                        through: 0,
                    }),
                })
            })
            .collect()
    }

    pub fn perform(&self, action: DeliveryAction, film: &Entry) -> Result<String> {
        let verb = match action {
            DeliveryAction::Quote => "quote",
            DeliveryAction::Admit => "admit",
            DeliveryAction::Status => "status",
            DeliveryAction::Reconcile => "reconcile",
        };
        call(&self.path, &[verb, &self.pin, &film.revision])
    }

    pub fn prepare(&self, mut film: Entry) -> Result<Entry> {
        let auth: Authorization = call(&self.path, &["prepare", &self.pin, &film.revision])?;
        if expired(auth.through) || !digest(&auth.pass) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        film.revision = format!("{}.{}.{}", self.pin, film.revision, auth.pass);
        film.adapter.as_mut().ok_or(ErrorKind::InvalidData)?.through = auth.through;
        Ok(film)
    }
}

impl Entry {
    pub fn edition(&self) -> &str {
        self.revision.split('.').nth(1).unwrap_or(&self.revision)
    }

    pub fn metered(&self) -> bool {
        self.adapter.as_ref().is_some_and(|a| a.slot == 0)
    }
}
