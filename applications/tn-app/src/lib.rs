//! Private fixture support shared with the local application trials.
//! This crate is outside the participant SDK and exposes no execution service.
#[cfg(feature = "desktop")]
pub mod estimate;
#[cfg(feature = "desktop")]
pub mod garden;
#[cfg(feature = "desktop")]
pub mod kit;
#[cfg(feature = "desktop")]
pub mod studio;
