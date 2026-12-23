//! Local Application Host support shared with the application checks.
//! This crate is outside the participant SDK and exposes no execution service.
#[cfg(feature = "desktop")]
pub mod estimate;
#[cfg(feature = "desktop")]
pub mod garden;
#[cfg(feature = "desktop")]
pub mod kit;
#[cfg(feature = "desktop")]
pub mod lineage;
#[cfg(feature = "desktop")]
pub mod position;
#[cfg(feature = "desktop")]
pub mod releases;
#[cfg(feature = "desktop")]
pub mod studio;
