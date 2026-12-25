//! Signed application messages. A reference can replace one label in its
//! own frame. It cannot select a value, route input or name a host catalog.
use crate::{Control, GroupKind, validate_controls};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MessageInventory {
    pub version: u32,
    pub language: String,
    pub entries: Vec<MessageEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MessageEntry {
    pub key: String,
    pub context: String,
    pub example: Vec<Argument>,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub one: Option<String>,
    pub other: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub one: Option<String>,
    pub other: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub index: u32,
    pub key: String,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Argument {
    pub name: String,
    pub value: ArgumentValue,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub enum ArgumentValue {
    Text(String),
    Integer(u64),
    UnixTime(u64),
}

fn identifier(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn safe(s: &str) -> bool {
    s.len() <= 4096
        && !s.chars().any(|c| {
            c.is_control() || matches!(
                c,
                '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}'
            )
        })
}

fn count(args: &[Argument]) -> Option<u64> {
    args.iter().find_map(|arg| match arg.value {
        ArgumentValue::Integer(n) => Some(n),
        _ => None,
    })
}

/// Group a whole quantity without converting it through floating point.
pub fn number(n: u64, region: &str) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(if region == "es-ES" { '.' } else { ',' });
        }
        out.push(digit);
    }
    out
}

fn calendar(seconds: u64) -> Option<(u64, u64, u64)> {
    // Count days before a Gregorian year to avoid a loop over the input years.
    let before = |year: u64| {
        let n = year - 1;
        n * 365 + n / 4 - n / 100 + n / 400
    };
    let day = seconds / 86400 + before(1970);
    if day >= before(10000) {
        return None;
    }
    let (mut year, mut end) = (1970, 10000);
    while end > year + 1 {
        let mid = (year + end) / 2;
        if before(mid) <= day {
            year = mid;
        } else {
            end = mid;
        }
    }
    let feb = if before(year + 1) - before(year) == 366 {
        29
    } else {
        28
    };
    let mut day = day - before(year) + 1;
    let mut month = 1;
    for days in [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day <= days {
            break;
        }
        day -= days;
        month += 1;
    }
    Some((year, month, day))
}

/// An RFC 3339 UTC timestamp for a whole Unix second through the end of year
/// 9999. This is presentation data. Never use it to authenticate a turn.
pub fn timestamp(seconds: u64) -> Option<String> {
    let (year, month, day) = calendar(seconds)?;
    Some(format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    ))
}

/// UTC only, from the Unix epoch through the last second of year 9999.
pub fn date(seconds: u64, region: &str) -> Option<String> {
    let (year, month, day) = calendar(seconds)?;
    let (a, b) = if region == "es-ES" {
        (day, month)
    } else {
        (month, day)
    };
    Some(format!(
        "{a:02}/{b:02}/{year} {:02}:{:02}:{:02} UTC",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    ))
}

// Each named value occurs exactly once. Read only the original template.
// Braces in a participant-supplied name are ordinary bytes.
fn expand(mut template: &str, args: &[Argument], region: &str) -> Option<String> {
    if args.len() > 8 || !safe(template) || template.contains(['<', '>']) {
        return None;
    }
    let mut out = String::new();
    let mut used = HashSet::new();
    while let Some((literal, rest)) = template.split_once('{') {
        let (name, tail) = rest.split_once('}')?;
        if literal.contains('}') || !identifier(name) || !used.insert(name) {
            return None;
        }
        let arg = args.iter().find(|arg| arg.name == name)?;
        out.push_str(literal);
        match &arg.value {
            ArgumentValue::Text(text) => {
                if !safe(text) {
                    return None;
                }
                let isolate = text.chars().any(|c| {
                    matches!(
                        c,
                        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
                    )
                });
                if isolate {
                    out.push('\u{2068}');
                }
                out.push_str(text);
                if isolate {
                    out.push('\u{2069}');
                }
            }
            ArgumentValue::Integer(n) => out.push_str(&number(*n, region)),
            ArgumentValue::UnixTime(s) => out.push_str(&date(*s, region)?),
        }
        if out.len() > 4096 {
            return None;
        }
        template = tail;
    }
    if used.len() != args.len() || template.contains('}') {
        return None;
    }
    out.push_str(template);
    (out.len() <= 4096 && !out.trim().is_empty()).then_some(out)
}

impl MessageEntry {
    fn valid_forms(&self, one: Option<&str>, other: &str) -> bool {
        self.one.is_some() == one.is_some()
            && one.is_none_or(|s| expand(s, &self.example, "en-US").is_some())
            && expand(other, &self.example, "en-US").is_some()
    }

    fn accepts(&self, args: &[Argument]) -> bool {
        args.len() == self.example.len()
            && self.example.iter().all(|expected| {
                args.iter().any(|a| {
                    a.name == expected.name
                        && std::mem::discriminant(&a.value)
                            == std::mem::discriminant(&expected.value)
                })
            })
    }
}

impl MessageInventory {
    /// Digest of the typed inventory serialized in declaration order.
    pub fn digest(&self) -> String {
        crate::admission::digest(&serde_json::to_vec(self).expect("serializable inventory"))
    }

    /// The containing signed declaration independently limits serialized size.
    pub fn validate(&self) -> bool {
        let mut keys = HashSet::new();
        self.version == 1
            && self.language == "en"
            && (1..=64).contains(&self.entries.len())
            && self.entries.iter().all(|e| {
                if e.example.len() > 8 {
                    return false;
                }
                let integers = e
                    .example
                    .iter()
                    .filter(|a| matches!(a.value, ArgumentValue::Integer(_)))
                    .count();
                identifier(&e.key)
                    && !matches!(e.key.split('.').next(), Some("host" | "agent"))
                    && keys.insert(&e.key)
                    && e.context.len() <= 512
                    && safe(&e.context)
                    && !e.context.trim().is_empty()
                    && integers <= 1
                    && (e.one.is_none() || integers == 1)
                    && e.valid_forms(e.one.as_deref(), &e.other)
            })
    }

    fn entry(&self, key: &str) -> Option<&MessageEntry> {
        self.entries.iter().find(|e| e.key == key)
    }

    pub fn validate_translations(&self, translations: &[Translation]) -> bool {
        let mut keys = HashSet::new();
        let mut bytes = 0;
        translations.len() <= self.entries.len()
            && self.validate()
            && translations.iter().all(|t| {
                if !identifier(&t.key) || !keys.insert(&t.key) {
                    return false;
                }
                bytes += t.key.len() + t.other.len() + t.one.as_ref().map_or(0, String::len);
                bytes <= 32768
                    && self
                        .entry(&t.key)
                        .is_some_and(|e| e.valid_forms(t.one.as_deref(), &t.other))
            })
            && self
                .entries
                .iter()
                .all(|e| !e.required || keys.contains(&e.key))
    }

    /// Empty translations select the bundled inventory. All changes are
    /// staged so a failed translation leaves even earlier labels intact.
    pub fn resolve(
        &self,
        controls: &mut [Control],
        messages: &[Message],
        translations: &[Translation],
        region: &str,
    ) -> bool {
        let valid_catalog = if translations.is_empty() {
            self.validate()
        } else {
            self.validate_translations(translations)
        };
        if !valid_catalog
            || !matches!(region, "en-US" | "es-ES")
            || messages.len() > controls.len()
            || !validate_controls(controls)
        {
            return false;
        }
        let mut staged = controls.to_vec();
        let mut claimed = HashSet::new();
        for (index, control) in controls.iter().enumerate() {
            if let Control::Group(group) = control
                && group.kind == GroupKind::PublicFeed
            {
                claimed.extend(index..=index + group.count as usize);
            }
        }
        for message in messages {
            let index = message.index as usize;
            if index >= staged.len() || !claimed.insert(index) {
                return false;
            }
            let Some(entry) = self.entry(&message.key) else {
                return false;
            };
            if !entry.accepts(&message.arguments) {
                return false;
            }
            let (one, other) = translations
                .iter()
                .find(|t| t.key == message.key)
                .map(|t| (&t.one, &t.other))
                .unwrap_or((&entry.one, &entry.other));
            let template = match (count(&message.arguments), one) {
                (Some(1), Some(one)) => one,
                _ => other,
            };
            let Some(text) = expand(template, &message.arguments, region) else {
                return false;
            };
            let label = match &mut staged[index] {
                Control::Group(g) => &mut g.label,
                Control::TextField(f) | Control::Address(f) | Control::Multiline(f) => &mut f.label,
                Control::Button((_, t))
                | Control::Label(t)
                | Control::Heading(t)
                | Control::Status(t) => t,
            };
            *label = text;
        }
        if !validate_controls(&staged) {
            return false;
        }
        controls.swap_with_slice(&mut staged);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Field, Frame, Group,
        admission::{
            Package,
            tests::{envelope, fixture},
        },
    };
    use serde_json::json;

    fn inventory() -> MessageInventory {
        serde_json::from_value(json!({
            "version": 1, "language": "en", "entries": [
                {"key":"reader.unread", "context":"Counts for the selected feed", "required":true,
                 "example":[{"name":"count","value":{"Integer":2}}, {"name":"feed","value":{"Text":"Orchard"}}],
                 "one":"{feed} has {count} unread post.", "other":"{feed} has {count} unread posts."},
                {"key":"reader.copy", "context":"Address label", "example":[], "required":false,
                 "other":"Copy this address"}
            ]
        })).unwrap()
    }

    fn translation() -> Translation {
        Translation {
            key: "reader.unread".into(),
            one: Some("Hay {count} publicación sin leer en {feed}.".into()),
            other: "Hay {count} publicaciones sin leer en {feed}.".into(),
        }
    }

    fn reference(index: u32, n: u64) -> Message {
        Message {
            index,
            key: "reader.unread".into(),
            arguments: vec![
                Argument {
                    name: "feed".into(),
                    value: ArgumentValue::Text("Orchard {count}".into()),
                },
                Argument {
                    name: "count".into(),
                    value: ArgumentValue::Integer(n),
                },
            ],
        }
    }

    #[test]
    fn a_signed_inventory_must_be_usable_before_admission() {
        let mut d = fixture();
        let inventory = inventory();
        d["inventory"] = json!(inventory);
        let bytes = envelope(&d);
        let package = Package::parse(&bytes).unwrap();
        assert_eq!(
            package.declaration.inventory.unwrap().digest(),
            inventory.digest()
        );
        for (key, value) in [
            ("version", json!(2)),
            ("language", json!("")),
            ("extra", json!("unknown")),
            ("entries", json!([])),
            (
                "entries",
                json!([inventory.entries[0], inventory.entries[0]]),
            ),
        ] {
            d["inventory"] = json!(inventory);
            d["inventory"][key] = value;
            assert!(Package::parse(&envelope(&d)).is_err());
        }
        for key in ["host.approve", "agent.sign", "a/b", ""] {
            d["inventory"] = json!(inventory);
            d["inventory"]["entries"][0]["key"] = json!(key);
            assert!(Package::parse(&envelope(&d)).is_err());
        }
    }

    #[test]
    fn application_terms_cannot_change_public_or_duplicate_labels() {
        let mut frame = Frame {
            controls: vec![
                Control::Status("original".into()),
                Control::Group(Group {
                    kind: GroupKind::PublicFeed,
                    label: "Personal feed".into(),
                    count: 3,
                }),
                Control::Button((3, "Post publicly".into())),
                Control::Label("Anyone can read".into()),
                Control::Multiline(Field {
                    id: 7,
                    label: "Post".into(),
                    value: "🌹".repeat(1000),
                }),
            ],
            messages: vec![reference(0, 1)],
            ..Default::default()
        };
        assert!(!frame.resolve_default(None));
        let inventory = inventory();
        for index in 0..=5 {
            frame.messages.push(reference(index, 2));
            assert!(!frame.resolve_default(Some(&inventory)));
            assert!(matches!(&frame.controls[0], Control::Status(text) if text == "original"));
            frame.messages.pop();
        }
        assert!(frame.resolve_default(Some(&inventory)));
        assert!(
            matches!(&frame.controls[0], Control::Status(text) if text == "Orchard {count} has 1 unread post.")
        );
    }

    #[test]
    fn message_arguments_can_reorder_without_reinterpreting_data() {
        let inventory = inventory();
        let mut controls = vec![
            Control::TextField(Field {
                id: 10,
                label: "".into(),
                value: "x".repeat(4000),
            }),
            Control::Address(Field {
                id: 11,
                label: "".into(),
                value: "ids://ABC".into(),
            }),
        ];
        let mut messages = [
            reference(0, 1),
            Message {
                index: 1,
                key: "reader.copy".into(),
                arguments: vec![],
            },
        ];
        assert!(inventory.resolve(&mut controls, &messages, &[translation()], "es-ES"));
        assert!(
            matches!(&controls[0], Control::TextField(f) if f.label == "Hay 1 publicación sin leer en Orchard {count}." && f.value.len() == 4000)
        );
        assert!(
            matches!(&controls[1], Control::Address(f) if f.label == "Copy this address" && f.value == "ids://ABC")
        );
        messages[0] = reference(0, 12345);
        assert!(inventory.resolve(&mut controls, &messages, &[translation()], "es-ES"));
        assert!(
            matches!(&controls[0], Control::TextField(f) if f.label.contains("12.345 publicaciones"))
        );
        assert!(inventory.resolve(&mut controls, &messages, &[], "en-US"));
        assert!(
            matches!(&controls[0], Control::TextField(f) if f.label == "Orchard {count} has 12,345 unread posts.")
        );
        assert!(!inventory.resolve(&mut controls, &messages, &[], "unknown"));
    }

    #[test]
    fn reject_invalid_packs_even_for_an_unused_plural_form() {
        let inventory = inventory();
        assert!(!inventory.validate_translations(&[]));
        assert!(!inventory.validate_translations(&[translation(), translation()]));
        assert!(!inventory.validate_translations(&[Translation {
            key: "host.sign".into(),
            ..translation()
        }]));
        assert!(!inventory.validate_translations(&[Translation {
            one: None,
            ..translation()
        }]));
        for one in [
            "{count}",
            "{feed} {quantity}",
            "{{count}} {feed}",
            "{feed}{feed}{count}",
            "{feed}{count}}",
            "<b>{feed}</b> {count}",
            "{feed}\u{202e}{count}",
            "{feed}\x1b{count}",
        ] {
            assert!(
                !inventory.validate_translations(&[Translation {
                    one: Some(one.into()),
                    ..translation()
                }]),
                "{one:?}"
            );
        }
        assert!(
            serde_json::from_str::<Translation>(r#"{"key":"a","key":"b","other":"x"}"#).is_err()
        );
        assert!(
            serde_json::from_str::<Translation>(r#"{"key":"a","other":"x","script":"open()"}"#)
                .is_err()
        );
    }

    #[test]
    fn invalid_arguments_and_expansion_limits_leave_the_prior_view_intact() {
        let inventory = inventory();
        let mut controls = [Control::Label("ok".into())];
        for value in [
            ArgumentValue::Integer(1),
            ArgumentValue::UnixTime(2),
            ArgumentValue::Text("x".repeat(4096)),
            ArgumentValue::Text("\u{2069}".into()),
        ] {
            let mut wrong = reference(0, 0);
            wrong.arguments[0].value = value;
            assert!(!inventory.resolve(&mut controls, &[wrong], &[], "en-US"));
        }
        let mut wrong = reference(0, 0);
        wrong.arguments[0] = wrong.arguments[1].clone();
        assert!(!inventory.resolve(&mut controls, &[wrong], &[], "en-US"));
        assert!(matches!(&controls[0], Control::Label(text) if text == "ok"));
        let mut full = vec![Control::Heading("a".repeat(4096)); 8];
        full[0] = Control::Status("x".repeat(4095));
        full.push(Control::Label("x".into()));
        assert!(validate_controls(&full));
        assert!(!inventory.resolve(&mut full, &[reference(8, 1)], &[], "en-US"));
        assert!(matches!(&full[8], Control::Label(text) if text == "x"));
    }

    #[test]
    fn timestamps_use_utc_even_on_a_leap_day() {
        assert_eq!(timestamp(0).unwrap(), "1970-01-01T00:00:00Z");
        assert_eq!(
            timestamp(951_782_400 + 3723).unwrap(),
            "2000-02-29T01:02:03Z"
        );
        assert_eq!(timestamp(253_402_300_799).unwrap(), "9999-12-31T23:59:59Z");
        assert!(timestamp(253_402_300_800).is_none());
    }

    #[test]
    fn regional_dates_are_exact_utc_seconds_and_numbers_keep_every_digit() {
        assert_eq!(date(0, "en-US").unwrap(), "01/01/1970 00:00:00 UTC");
        assert_eq!(
            date(951_782_400, "es-ES").unwrap(),
            "29/02/2000 00:00:00 UTC"
        );
        assert_eq!(
            date(253_402_300_799, "en-US").unwrap(),
            "12/31/9999 23:59:59 UTC"
        );
        assert!(date(253_402_300_800, "es-ES").is_none() && date(u64::MAX, "en-US").is_none());
        assert_eq!(number(u64::MAX, "es-ES"), "18.446.744.073.709.551.615");
    }
}
