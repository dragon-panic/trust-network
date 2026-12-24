//! Public Trust Network client API.
//!
//! Obtain an [Attachment] and network pin through a trusted channel. Use
//! [Authority::channel] for routed calls or [with_channel] for a subprocess.
//! On Linux, use a [signing agent](agent::Agent) with an operator policy for
//! this application. Each handle checks signatures against the original request.
//!
//! ```no_run
//! use trust_network::{agent::Agent, Authority, Result};
//! fn query(network: &Authority) -> Result<()> {
//!     let agent = Agent::new("/run/user/1000/tn/agent.sock");
//!     let actor = agent.persona(Some(network), false)?;
//!     let page = network.assignments(&actor, None)?;
//!     println!("{:?}", page.body);
//!     Ok(())
//! }
//! ```
//!
//! # Discover the owner's assigned collections
//!
//! Each signed page belongs to a fresh request. Resolve the placement again on
//! use. Handle a failed host independently so that another collection stays usable.
//!
//! ```no_run
//! use trust_network::{Authority, Result, Signer, resolution::Placement, resources::Collection};
//!
//! fn discover(network: &Authority, owner: &impl Signer) -> Result<()> {
//!     let mut after = None;
//!     loop {
//!         let page = network.assignments(owner, after)?.body;
//!         for entry in page.entries {
//!             let id = entry.id();
//!             if let Placement::Assigned(_) = entry {
//!                 let address = Collection { subject: owner.id(), collection: id };
//!                 let result = network.open_collection(owner, address)
//!                     .and_then(|mut route| route.client().describe(address));
//!                 println!("{id} {result:?}");
//!             } else {
//!                 eprintln!("{id} unresolved");
//!             }
//!         }
//!         let Some(next) = page.next else { return Ok(()) };
//!         after = Some(next);
//!     }
//! }
//! ```
//!
//! # Issue and withdraw a scoped permission
//!
//! This fixture uses a direct [Wallet]. The agent declines general grant and revoke statements.
//! For an IDS collection reader use [agent::AgentSigner::grant_reader] and
//! [agent::AgentSigner::withdraw_reader] with manager approval.
//! The issuer keeps the signed grant for retries. The service decides when
//! each claim takes effect. Signing alone changes no provider state.
//!
//! ```
//! use trust_network::{Id, Result, Wallet, profiles};
//! use trust_network::authorization::{Grant, Permission, Revoke, Rights, Scope};
//!
//! # fn main() -> Result<()> {
//! let owner = Wallet::new()?;
//! let network = Wallet::new()?.credential();
//! let jo = Id::new()?;
//! let service = Id::new()?;
//! let collection = Id::new()?;
//! let profile = profiles::find("collection/1").unwrap();
//! let scope = Scope::Id("Collection".into(), collection);
//! let grant = owner.sign(Grant {
//!     issuance: Id::new()?,
//!     network,
//!     subject: jo.into(),
//!     service,
//!     profile: profile.name.clone(),
//!     scope: scope.clone(),
//!     rights: Rights::Direct(vec![Permission::Subscribe("EditionPublished".into())]),
//!     through: 1_900_000_000,
//! })?;
//! profile.verify_grant(&grant, owner.credential(), network, service, &scope)?;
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
//! use trust_network::resources::{address::ResourceAddress, Link};
//! let address = ResourceAddress { network: None, link: Link::Revision(pin.clone()) };
//! let parsed: ResourceAddress = address.to_string().parse()?;
//! assert!(parsed.link.matches(&pin));
//! assert_ne!(item.scope()?, proofs.scope()?);
//! # Ok(())
//! # }
//! ```
#[cfg(target_os = "linux")]
pub mod agent;
pub use anyhow::{Error, Result};
pub use client::data;
pub use client::{activity, launch};
/// Private-LAN installation and signed public attachment records.
pub mod direct {
    pub use client::direct::{Addresses, Attached, Installation, Peer, Published};
}
pub use client::directory;
pub use client::public;
pub use client::recovery;
pub use client::{
    Attachment, Authority, ConnectionMethod, Delivery, Record, ResourceClient, federation,
    invitation, local_operator, resource_channel, routing,
};
pub use crypto::{Address, Credential, Id, Signed, Signer, Statement, Wallet};
pub use custody;
pub use funding::{Funding, Instruction, Posting, Unit};
pub use inventory::{Inventory, audit};
pub use layout as cas;
pub use market as archive;
pub use orders::{OrderId, Price, Terms};
pub use protocol::{
    Connect, ConnectPermission, Descriptor, Opening, Pattern, Session, Welcome, authorization,
    channel, group, profiles, resolution, resources,
};
pub use transport::{Channel, Refusal, with_channel};
pub mod activity_sync;
pub mod channels;
pub mod community;
pub mod contribution_signer;
pub use protocol::contributions;
pub mod publications;
