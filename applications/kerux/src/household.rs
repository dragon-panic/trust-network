//! Compare one household's observed month under the two sample offers.
//! Money is in millionths of a dollar. A household statement groups eligible minutes per payee.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum Eligibility {
    Ordinary,
    CoveredMembership,
    DocumentedInducement,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Viewing {
    pub payee: String,
    pub stored_bytes: u64,
    /// Newly eligible minutes after deduplicating within the playback session.
    pub new_minutes: u32,
    pub eligibility: Eligibility,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Bill {
    pub total: u64,
    pub service: u64,
    pub delivery: u64,
    pub creators: BTreeMap<String, u64>,
    pub carry_forward: u64,
    pub explicit_support: u64,
}
pub const DOLLAR: u64 = 1_000_000;

pub fn price(month: &[Viewing], prepaid: bool, explicit_support: u64) -> Result<Bill> {
    let bytes: u128 = month.iter().map(|v| u128::from(v.stored_bytes)).sum();
    // $0.01 per decimal GB. Round once per monthly account, to the closest microdollar.
    let delivery = u64::try_from((bytes + 50_000) / 100_000)?;
    let service = 2 * DOLLAR;
    let mut minutes: BTreeMap<String, u64> = BTreeMap::new();
    for v in month {
        ensure!(
            v.stored_bytes > 0 || v.new_minutes == 0,
            "local replay cannot earn a delivery royalty"
        );
        if v.eligibility == Eligibility::Ordinary && v.new_minutes > 0 {
            *minutes.entry(v.payee.clone()).or_default() += u64::from(v.new_minutes);
        }
    }
    let weight: u64 = minutes.values().sum();
    let pool = if prepaid {
        ensure!(
            delivery <= 1_500_000,
            "subscription delivery ceiling exceeded"
        );
        15_990_000 - service - delivery
    } else {
        u64::try_from((u128::from(weight) * 400_000 + 30) / 60)?
    };
    let mut creators = BTreeMap::new();
    let mut residuals = Vec::new();
    for (payee, m) in minutes {
        let scaled = u128::from(pool) * u128::from(m);
        creators.insert(payee.clone(), (scaled / u128::from(weight)) as u64);
        residuals.push((std::cmp::Reverse(scaled % u128::from(weight)), payee));
    }
    // Distribute integer remainders by largest fraction then stable payee name.
    let carry_forward = if weight == 0 { pool } else { 0 };
    let remainder = pool - creators.values().sum::<u64>() - carry_forward;
    residuals.sort();
    for (_, payee) in residuals.into_iter().take(remainder as usize) {
        *creators.get_mut(&payee).expect("known payee") += 1;
    }
    let total = service
        .checked_add(delivery)
        .and_then(|v| v.checked_add(pool))
        .and_then(|v| v.checked_add(explicit_support))
        .ok_or_else(|| anyhow::anyhow!("bill overflow"))?;
    Ok(Bill {
        total,
        service,
        delivery,
        creators,
        carry_forward,
        explicit_support,
    })
}
