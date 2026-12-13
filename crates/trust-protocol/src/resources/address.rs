//! A textual resource reference, local to the selected network or explicitly qualified.
use super::{Collection, Exact, Link, versioned};
use anyhow::{Context, Result, ensure};
use crypto::Id;
use std::{fmt, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceAddress {
    pub network: Option<Id>,
    pub link: Link,
}
impl fmt::Display for ResourceAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ids:")?;
        if let Some(net) = self.network {
            write!(f, "//{net}/")?;
        }
        let i = self.link.item();
        write!(
            f,
            "{}/{}/{}?schema={}",
            i.collection.subject,
            i.collection.collection,
            i.key,
            self.link.schema()
        )?;
        if let Link::Revision(pin) = &self.link {
            write!(f, "&rev={}&digest={}", pin.revision, pin.digest)?;
        }
        Ok(())
    }
}
impl FromStr for ResourceAddress {
    type Err = anyhow::Error;
    fn from_str(input: &str) -> Result<Self> {
        let body = input
            .strip_prefix("ids:")
            .context("expected ids: address")?;
        let (network, path) = if let Some(qualified) = body.strip_prefix("//") {
            let (network, path) = qualified.split_once('/').context("missing network")?;
            (Some(network.parse()?), path)
        } else {
            (None, body)
        };
        let (path, query) = path.split_once("?schema=").context("missing schema")?;
        let (subject, rest) = path.split_once('/').context("missing owner")?;
        let (collection, key) = rest.split_once('/').context("missing key")?;
        let item = Collection {
            subject: subject.parse()?,
            collection: collection.parse()?,
        }
        .item(key.parse()?);
        let link = if let Some((schema, pin)) = query.split_once("&rev=") {
            let (rev, digest) = pin.split_once("&digest=").context("missing digest")?;
            let revision = rev.parse()?;
            ensure!(revision > 0, "invalid revision");
            Link::Revision(Exact {
                item,
                schema: schema.into(),
                revision,
                digest: digest.parse()?,
            })
        } else {
            Link::Address {
                item,
                schema: query.into(),
            }
        };
        let result = Self { network, link };
        ensure!(
            versioned(result.link.schema()) && result.to_string() == input,
            "invalid or noncanonical resource address"
        );
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Address;
    #[test]
    fn qualified_and_relative_addresses_round_trip() -> Result<()> {
        let item = Collection::named(Id::new()?, "photos").item(Address::of(b"photo"));
        let schema = "media/photo/1".to_owned();
        for link in [
            Link::Address {
                item,
                schema: schema.clone(),
            },
            Link::Revision(Exact {
                item,
                schema,
                revision: 2,
                digest: Address::of(b"record"),
            }),
        ] {
            for network in [None, Some(Id::new()?)] {
                let address = ResourceAddress {
                    network,
                    link: link.clone(),
                };
                let value = address.to_string();
                assert_eq!(address, value.parse()?);
                assert!(format!("{value}&rev=2").parse::<ResourceAddress>().is_err());
            }
        }
        Ok(())
    }
}
