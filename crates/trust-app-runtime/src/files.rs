//! Optional file operations. The host resolves each row in the current page.
use super::{Entry, Item};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum FileAction {
    Browse,
    Unlock,
    Setup,
    Library,
    Shares,
    Local,
    Received,
    Next,
    Previous,
    Select,
    Refresh,
    Search,
    Details,
    Verify,
    Download,
    Remove,
    Play,
    ImportFile,
    Folder,
    Save,
    Replace,
    Retain,
    Retry,
    CreateShare,
    Share,
    Edit,
    Withdraw,
    Link,
    OpenLink,
    Reindex,
    History,
}
impl FileAction {
    pub fn organizes(self) -> bool {
        use FileAction::*;
        match self {
            Setup | Shares | ImportFile | Folder | Save | Replace | Retain | Retry
            | CreateShare | Share | Edit | Withdraw | Link | Reindex | History => true,
            Browse | Unlock | Library | Local | Received | Next | Previous | Select | Refresh
            | Search | Details | Verify | Download | Remove | Play | OpenLink => false,
        }
    }
}

#[derive(Deserialize)]
pub struct FileRequest {
    pub action: FileAction,
    pub target: Option<Item>,
}

#[derive(Serialize)]
pub enum FileLocation {
    Library,
    Shares,
    Local,
    Received,
}

#[derive(Serialize)]
pub struct FilePage {
    pub location: FileLocation,
    pub offline: bool,
    pub visitor: bool,
    pub count: u32,
    pub entries: Vec<Entry>,
    pub selected: Option<Item>,
    pub status: String,
}
