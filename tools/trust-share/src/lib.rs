//! File publication, collection and verification.
pub mod access;
pub mod inventory;
pub mod photo;
pub mod reader;
pub mod replica;
pub mod sharing;

use anyhow::Result;
use clearing::Parties;
use service_host::Attachment;

/// Roles used to verify the file inspection and payment evidence.
pub trait FileRoles {
    fn parties(&self) -> Result<Parties>;
}
impl FileRoles for Attachment {
    fn parties(&self) -> Result<Parties> {
        Ok(Parties {
            owner: self.role("mira")?,
            runner: self.role("runner")?,
            clearer: self.role("clearer")?,
            custodian: self.role("payment")?,
        })
    }
}
