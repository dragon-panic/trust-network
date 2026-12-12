//! Public Trust Network client API.
//!
//! Obtain an [Attachment] and network pin through a trusted channel. Use
//! [Authority::channel] for routed calls or [with_channel] for a subprocess.
//! A wallet stays with its owner. Only a [Credential] belongs in public data.
//!
//! # Issue and withdraw a scoped permission
//!
//! The issuer keeps the signed grant for retries. The service decides when
//! each claim takes effect. Signing alone changes no provider state.
//!
//! ```
//! use trust_network::{Id, Result, Wallet, profiles};
//! use trust_network::authorization::{Grant, Permission, Revoke, Rights, Scope};
//!
//! # fn main() -> Result<()> {
//! let owner = Wallet::new()?;
//! let jo = Id::new()?;
//! let service = Id::new()?;
//! let collection = Id::new()?;
//! let profile = profiles::find("collection/1").unwrap();
//! let scope = Scope::Id("Collection".into(), collection);
//! let grant = owner.sign(Grant {
//!     issuance: Id::new()?,
//!     subject: jo,
//!     service,
//!     profile: profile.name.clone(),
//!     scope: scope.clone(),
//!     rights: Rights::Direct(vec![Permission::Subscribe("EditionPublished".into())]),
//!     through: 1_900_000_000,
//! })?;
//! profile.verify_grant(&grant, owner.credential(), service, &scope)?;
//! let withdrawal = owner.sign(Revoke { grant: grant.reference()? })?;
//! withdrawal.verify(owner.credential())?;
//! # Ok(())
//! # }
//! ```
pub use anyhow::{Error, Result};
pub use client::{Attachment, Authority, Record};
pub use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use funding::{Funding, Instruction, Posting, Unit};
pub use inventory::{DeliveryGrant, Inventory, Purpose};
pub use orders::{OrderId, Price, Terms};
pub use protocol::{
    Connect, Descriptor, Opening, Pattern, Session, Welcome, authorization, profiles,
};
pub use transport::{Channel, Refusal, with_channel};
