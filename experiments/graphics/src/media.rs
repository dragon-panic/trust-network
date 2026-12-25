//! Portable descriptions only. A form has no playback authority.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caption {
    pub ms: u32,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Media {
    pub file: String,
    pub feature: String,
    pub alternative: String,
    pub captions: Vec<Caption>,
    pub sha256: String,
}

impl Media {
    pub fn valid(&self) -> bool {
        let label = |s: &str| !s.trim().is_empty() && s.len() <= 256;
        label(&self.alternative)
            && (1..=64).contains(&self.file.len())
            && self
                .file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && self.file.starts_with(|c: char| c.is_ascii_alphanumeric())
            && self.sha256.parse::<crypto::Address>().is_ok()
            && self.captions.len() <= 32
            && self.captions.iter().all(|c| label(&c.text))
            && self.captions.windows(2).all(|c| c[0].ms < c[1].ms)
            && match self.feature.as_str() {
                "image-png/1" => self.file.ends_with(".png"),
                "cue-opus/1" | "audio-opus/1" => self.file.ends_with(".opus"),
                "video-webm/1" => self.file.ends_with(".webm") && !self.captions.is_empty(),
                _ => false,
            }
    }
}

/// An inert companion to the drawing form. Only an admitted host has the
/// binding from a description to the reviewed asset and a live instance.
#[derive(Serialize)]
pub struct View<'a> {
    drawing: &'a serde_json::Value,
    media: Vec<Description<'a>>,
}

#[derive(Serialize)]
struct Description<'a> {
    feature: &'a str,
    alternative: &'a str,
    captions: &'a [Caption],
}

impl crate::package::Installed {
    pub fn view(&self) -> View<'_> {
        View {
            drawing: &self.area.view,
            media: self
                .media
                .iter()
                .map(|item| Description {
                    feature: &item.feature,
                    alternative: &item.alternative,
                    captions: &item.captions,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::{Admission, install};
    use serde_json::json;

    #[test]
    fn export_alternatives_without_live_bindings() {
        let pkg = include_bytes!("../fixtures/club.pkg");
        let Admission::Graphics(app) = install(pkg, &["drawing/1"], 1).unwrap() else {
            panic!()
        };
        assert_eq!(app.features, ["drawing/1"]);
        let projection = serde_json::to_value(app.view()).unwrap();
        assert_eq!(projection["drawing"], app.area.view);
        for (i, item) in app.media.iter().enumerate() {
            assert_eq!(
                projection["media"][i],
                json!({
                    "alternative":item.alternative,"feature":item.feature,"captions":item.captions
                })
            );
        }
    }

    #[test]
    fn invalid_media_descriptions() {
        let original = json!({"file":"film.webm","feature":"video-webm/1","alternative":"Film",
            "captions":[{"ms":0,"text":"Opening"}],"sha256":"a".repeat(64)});
        let valid = |v| serde_json::from_value::<Media>(v).is_ok_and(|m| m.valid());
        assert!(valid(original.clone()));
        for (key, value) in [
            ("file", json!("../film.webm")),
            ("alternative", json!(" ")),
            ("handle", json!(42)),
            ("sha256", json!("abc")),
            ("feature", json!("image-png/1")),
            ("captions", json!([])),
            ("captions", json!([{"ms":1,"text":"a"},{"ms":1,"text":"b"}])),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            assert!(!valid(bad));
        }
    }
}
