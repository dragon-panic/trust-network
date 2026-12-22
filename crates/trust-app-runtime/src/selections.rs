//! Proposals exclude original pixels, customer records, suppliers and payment terms.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Rectangle {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Rectangle {
    pub fn check(self, width: u32, height: u32) -> std::io::Result<()> {
        if self.width == 0
            || self.height == 0
            || self.left.checked_add(self.width).is_none_or(|n| n > width)
            || self.top.checked_add(self.height).is_none_or(|n| n > height)
        {
            return Err(std::io::Error::other("crop outside reviewed revision"));
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
    pub prior: Option<Rectangle>,
}

#[derive(Deserialize)]
pub enum ImageRequest {
    Select,
    Preview(Rectangle),
    SaveRecipe,
    ExportRendition,
}

#[derive(Serialize)]
pub struct UnitPrice {
    pub part: u32,
    pub unit: u64,
    pub valid_from: u64,
    pub valid_until: u64,
    pub revision: u64,
    pub digest: String,
}

#[derive(Deserialize)]
pub enum OrderRequest {
    Stock(u32),
    Reserve(u32),
    Cancel,
    Purchase,
    Reconcile,
}
