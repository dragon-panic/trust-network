//! Public Trust Network client API.
//!
//! Obtain an [Attachment] and network pin through a trusted channel. Use
//! [Authority::channel] for routed calls or [with_channel] for a subprocess.
//! A wallet stays with its owner. Only a [Credential] belongs in public data.
pub use anyhow::{Error, Result};
pub use client::{Attachment, Authority, Record};
pub use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use funding::{Funding, Instruction, Posting, Unit};
pub use inventory::{DeliveryGrant, Inventory, Purpose};
pub use orders::{OrderId, Price, Terms};
pub use protocol::{Connect, Descriptor, Opening, Pattern, Session, Welcome};
pub use transport::{Channel, Refusal, with_channel};
