//! The closed, locally resolved tn-forms/1 language.
use super::{Error, Result};
use serde::{Deserialize, Serialize, de};
use std::collections::{BTreeMap, HashSet};

pub(super) type Map<T> = BTreeMap<String, T>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Path {
    #[serde(rename = "@path")]
    pub path: String,
}

impl Path {
    pub fn key(&self) -> Result<&str> {
        self.path
            .strip_prefix('/')
            .filter(|key| identifier(key))
            .ok_or(Error)
    }
}

pub(super) fn identifier(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub(super) enum Text {
    Literal(String),
    Bound(Path),
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Label {
    pub label: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Live {
    pub live: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Action {
    pub event: Event,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub name: String,
    pub context: Map<Path>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "component", deny_unknown_fields)]
pub(super) enum Node {
    Column {
        id: String,
        children: Vec<String>,
        #[serde(rename = "@accessibility", skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
    },
    List {
        id: String,
        children: Vec<String>,
        #[serde(rename = "@accessibility", skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
    },
    Details {
        id: String,
        children: Vec<String>,
        #[serde(rename = "@accessibility", skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
    },
    PublicFeed {
        id: String,
        children: Vec<String>,
        #[serde(rename = "@accessibility", skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
        #[serde(rename = "actionId")]
        action: String,
        #[serde(rename = "draftId")]
        draft: String,
        destination: String,
    },
    Text {
        id: String,
        text: Text,
        #[serde(rename = "@accessibility", skip_serializing_if = "Option::is_none")]
        live: Option<Live>,
    },
    Heading {
        id: String,
        text: String,
    },
    Status {
        id: String,
        text: String,
    },
    Address {
        id: String,
        label: String,
        value: String,
    },
    TextField {
        id: String,
        label: String,
        value: Path,
        variant: String,
    },
    Button {
        id: String,
        child: String,
        action: Action,
    },
    Shortcut {
        id: String,
        child: String,
        action: Action,
        target: u32,
    },
}

impl Node {
    pub fn id(&self) -> &str {
        use Node::*;
        match self {
            Column { id, .. }
            | List { id, .. }
            | Details { id, .. }
            | PublicFeed { id, .. }
            | Text { id, .. }
            | Heading { id, .. }
            | Status { id, .. }
            | Address { id, .. }
            | TextField { id, .. }
            | Button { id, .. }
            | Shortcut { id, .. } => id,
        }
    }

    pub fn basic(&self) -> bool {
        matches!(
            self,
            Self::Column { .. }
                | Self::List { .. }
                | Self::Text { .. }
                | Self::TextField { .. }
                | Self::Button { .. }
        )
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Create {
    pub surface_id: String,
    pub catalog_id: String,
    pub send_data_model: bool,
    pub components: Vec<Node>,
    pub data_model: Map<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Initial {
    pub version: String,
    pub create_surface: Create,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Update {
    pub version: String,
    pub update_data_model: Option<Data>,
    pub update_components: Option<Components>,
    pub delete_surface: Option<Delete>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Data {
    pub surface_id: String,
    pub path: String,
    pub value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Components {
    pub surface_id: String,
    pub components: Vec<Node>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Delete {
    pub surface_id: String,
}

// Check container lengths and duplicate members before building a typed tree.
// No nulls, floats, negatives or large integers occur in this language.
// Serde also reads structs from positional arrays. Only allow arrays at
// actual sequence positions, even when a context key is named "children".
#[derive(Clone, Copy)]
enum Position {
    Batch,
    Message,
    Surface,
    Components,
    Component,
    Children,
    Other,
}

struct Bounds(u8, Position);

impl<'de> de::DeserializeSeed<'de> for Bounds {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<(), D::Error> {
        if self.0 > 12 {
            return Err(de::Error::custom("nesting"));
        }
        deserializer.deserialize_any(self)
    }
}

impl<'de> de::Visitor<'de> for Bounds {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("bounded form")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<(), E> {
        if value.len() > 4096 || value.contains('\0') {
            Err(E::custom("string"))
        } else {
            Ok(())
        }
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> std::result::Result<(), E> {
        u32::try_from(n)
            .map(|_| ())
            .map_err(|_| E::custom("integer"))
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<(), A::Error> {
        let item = match self.1 {
            Position::Batch => Position::Message,
            Position::Components => Position::Component,
            Position::Children => Position::Other,
            _ => return Err(de::Error::custom("unexpected array")),
        };
        let mut len = 0;
        while seq.next_element_seed(Bounds(self.0 + 1, item))?.is_some() {
            len += 1;
            if len > 129 {
                return Err(de::Error::custom("array"));
            }
        }
        Ok(())
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<(), A::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            let position = match (self.1, key.as_str()) {
                (Position::Message, "createSurface" | "updateComponents") => Position::Surface,
                (Position::Surface, "components") => Position::Components,
                (Position::Component, "children") => Position::Children,
                _ => Position::Other,
            };
            if key.len() > 64 || keys.len() >= 64 || !keys.insert(key) {
                return Err(de::Error::custom("object"));
            }
            map.next_value_seed(Bounds(self.0 + 1, position))?;
        }
        Ok(())
    }
}

pub(super) fn decode<T: de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    checked(bytes, Position::Message)
}

pub(super) fn decode_batch(bytes: &[u8]) -> Result<Vec<Update>> {
    checked(bytes, Position::Batch)
}

fn checked<T: de::DeserializeOwned>(bytes: &[u8], root: Position) -> Result<T> {
    use de::DeserializeSeed;
    if bytes.len() > super::MAX_WIRE_BYTES {
        return Err(Error);
    }
    Bounds(0, root)
        .deserialize(&mut serde_json::Deserializer::from_slice(bytes))
        .map_err(|_| Error)?;
    serde_json::from_slice(bytes).map_err(|_| Error)
}
