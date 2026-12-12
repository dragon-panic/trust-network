//! Requests carried by the archive, key desk, runner and clearing endpoints.
use anyhow::{Result, ensure};
use archive::DeliveryGrant;
use circuit::Pattern;
use clearing::Evidence;
use crypto::{Address, Credential, Signed, Wallet};
use orders::OrderId;
use runtime::Attachment;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    ffi::OsString,
    process::{ChildStdin, ChildStdout},
};
use transport::{Channel, with_channel};
pub mod archive_client;
pub mod meter;
#[derive(Serialize, Deserialize)]
pub enum Request {
    ClearDelivery(Box<swarm::delivery::Evidence>),
    StreamShare {
        root: Address,
        grant: Signed<screening::access::Membership>,
    },
    StreamBalance {
        root: Address,
        terms: Box<Signed<screening::Terms>>,
    },
    FileDispatch(
        Box<(
            Signed<screening::Terms>,
            Signed<screening::Batch>,
            Signed<screening::Report>,
        )>,
    ),
    StreamGet(Box<meter::Get>),
    StreamAccount(Box<(Signed<screening::Terms>, Option<meter::Evidence>)>),
    Collect(OrderId),
    MemberShare {
        root: Address,
        grant: Signed<screening::access::Membership>,
    },
    AuditBlock {
        root: Address,
        address: Address,
    },
    ReadBlock {
        root: Address,
        address: Address,
    },
    ReadBlockMeasured {
        root: Address,
        address: Address,
    },
    GrantDelivery(DeliveryGrant),
    RevokeDelivery(DeliveryGrant),
    Settle(Box<Evidence>),
}

pub struct Reader<'a> {
    pub attachment: &'a Attachment,
    pub wallet: &'a Wallet,
    pub peer: &'a [OsString],
}

impl Reader<'_> {
    pub fn with_service<T>(
        &self,
        role: &str,
        operation: impl FnOnce(&mut Channel<ChildStdout, ChildStdin>) -> Result<T>,
    ) -> Result<T> {
        with_channel(
            self.peer,
            self.attachment.role("network")?.id,
            self.wallet,
            self.attachment.role(role)?,
            operation,
        )
    }
}
/// Bound the entire probe, including introduction, stalled pipes and child exit.
/// GNU timeout supervises the transport's process group, including relay children.
pub fn probe<T>(reader: &Reader<'_>, service: Credential, request: &Request) -> Result<T>
where
    T: DeserializeOwned,
{
    ensure!(!reader.peer.is_empty(), "missing transport command");
    let mut timed = vec![
        OsString::from("timeout"),
        "--kill-after=1s".into(),
        "3s".into(),
    ];
    timed.extend_from_slice(reader.peer);
    with_channel(
        &timed,
        reader.attachment.role("network")?.id,
        reader.wallet,
        service,
        |channel| channel.call(Pattern::Query, request),
    )
}
