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
//!
//! # Pin a signed item
//!
//! The reader keeps the address and the recognized credential separately from
//! the reply. The digest pins this revision even after a change of provider.
//!
//! ```
//! use trust_network::{Address, Id, Result, Wallet, resources::{Collection, Content, Record}};
//!
//! # fn main() -> Result<()> {
//! let mira = Wallet::new()?;
//! let owner = mira.credential();
//! let proofs = Collection { subject: owner.id, collection: Id::new()? };
//! let bytes = b"first proof";
//! let item = proofs.item(Address::of(bytes));
//! let schema = "printer/proof-bytes/1";
//! let signed = mira.sign(Record {
//!     item, schema: schema.into(), revision: 1, content: Content::Value(bytes.to_vec()),
//! })?;
//! let pin = Record::verify(&signed, owner, item, schema)?;
//! pin.verify(&signed, owner)?;
//! assert_ne!(item.scope()?, proofs.scope()?);
//! # Ok(())
//! # }
//! ```
pub use anyhow::{Error, Result};
pub use client::{Attachment, Authority, Record, ResourceClient, resource_channel, routing};
pub use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use funding::{Funding, Instruction, Posting, Unit};
pub use inventory::{DeliveryGrant, Inventory, Purpose};
pub use orders::{OrderId, Price, Terms};
pub use protocol::{
    Connect, ConnectPermission, Descriptor, Opening, Pattern, Session, Welcome, authorization,
    profiles, resolution, resources,
};
pub use transport::{Channel, Refusal, with_channel};
