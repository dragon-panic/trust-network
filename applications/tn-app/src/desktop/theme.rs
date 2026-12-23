//! Profile-local guest presentation. Host identity, focus, warnings and
//! review controls have no configurable roles here.
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

const FILE: &str = "theme-v1.json";
const LIMIT: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Theme {
    pub compact: bool,
    pub ink: String,
    pub muted: String,
    pub accent: String,
    pub paper: String,
    pub panel: String,
    pub soft: String,
    pub font: String,
    pub size: u8,
    pub spacing: u8,
    pub radius: u8,
}

// Load only the data roles above. Omitted overrides inherit the chosen style.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    #[serde(default)]
    compact: bool,
    ink: Option<String>,
    muted: Option<String>,
    accent: Option<String>,
    paper: Option<String>,
    panel: Option<String>,
    soft: Option<String>,
    font: Option<String>,
    size: Option<u8>,
    spacing: Option<u8>,
    radius: Option<u8>,
}

impl Default for Theme {
    fn default() -> Self {
        Self::journal()
    }
}

impl Theme {
    pub fn journal() -> Self {
        Self {
            compact: false,
            ink: "#21362e".into(),
            muted: "#52655b".into(),
            accent: "#145640".into(),
            paper: "#faf9f3".into(),
            panel: "#fffefa".into(),
            soft: "#e6eee2".into(),
            font: "serif".into(),
            size: 18,
            spacing: 24,
            radius: 14,
        }
    }

    pub fn compact() -> Self {
        Self {
            compact: true,
            ink: "#e7eef0".into(),
            muted: "#abc2cd".into(),
            accent: "#a0e4ca".into(),
            paper: "#17222c".into(),
            panel: "#1d2c38".into(),
            soft: "#284038".into(),
            font: "sans-serif".into(),
            size: 15,
            spacing: 12,
            radius: 4,
        }
    }

    pub fn name(&self) -> &'static str {
        if self == &Self::journal() {
            "Journal"
        } else if self == &Self::compact() {
            "Compact"
        } else {
            "Custom"
        }
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        Self::parse(&crate::release::read_limit(path, LIMIT)?)
    }

    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let values: Overrides = serde_json::from_slice(bytes)?;
        let base = if values.compact {
            Self::compact()
        } else {
            Self::journal()
        };
        let theme = Self {
            compact: values.compact,
            ink: values.ink.unwrap_or(base.ink),
            muted: values.muted.unwrap_or(base.muted),
            accent: values.accent.unwrap_or(base.accent),
            paper: values.paper.unwrap_or(base.paper),
            panel: values.panel.unwrap_or(base.panel),
            soft: values.soft.unwrap_or(base.soft),
            font: values.font.unwrap_or(base.font),
            size: values.size.unwrap_or(base.size),
            spacing: values.spacing.unwrap_or(base.spacing),
            radius: values.radius.unwrap_or(base.radius),
        };
        theme.validate()?;
        Ok(theme)
    }

    fn validate(&self) -> io::Result<()> {
        if !matches!(self.font.as_str(), "serif" | "sans-serif" | "monospace")
            || !(12..=32).contains(&self.size)
            || !(4..=36).contains(&self.spacing)
            || self.radius > 24
        {
            return Err(io::Error::other("Unsupported theme type or spacing"));
        }
        let colors = [
            &self.ink,
            &self.muted,
            &self.accent,
            &self.paper,
            &self.panel,
            &self.soft,
        ];
        if colors.iter().any(|s| {
            s.len() != 7 || !s.starts_with('#') || !s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
        }) {
            return Err(io::Error::other("Use #RRGGBB for each theme colour"));
        }
        let light = colors.map(|s| luminance(Self::rgb(s)));
        for fg in &light[..3] {
            for bg in &light[3..] {
                if (fg.max(*bg) + 0.05) / (fg.min(*bg) + 0.05) < 4.5 {
                    return Err(io::Error::other(
                        "Theme text needs at least 4.5 to 1 contrast",
                    ));
                }
            }
        }
        Ok(())
    }

    /// Extract terminal channels from a validated theme colour.
    pub fn rgb(color: &str) -> [u8; 3] {
        [1, 3, 5].map(|i| u8::from_str_radix(&color[i..i + 2], 16).expect("validated colour"))
    }
}

fn luminance(rgb: [u8; 3]) -> f64 {
    let [r, g, b] = rgb.map(|channel| {
        let x = f64::from(channel) / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[derive(Default)]
pub struct Preferences {
    path: Option<PathBuf>,
    saved: Theme,
    preview: Option<Theme>,
    invalid: bool,
}

impl Preferences {
    /// The host holds the desktop profile lock. Broken presentation data
    /// must leave the settings and recovery paths usable.
    pub fn open(profile: Option<&Path>) -> Self {
        let mut prefs = Self::default();
        if let Some(path) = profile.map(|dir| dir.join(FILE)) {
            match Theme::load(&path) {
                Ok(theme) => prefs.saved = theme,
                Err(error) => prefs.invalid = error.kind() != io::ErrorKind::NotFound,
            }
            prefs.path = Some(path);
        }
        prefs
    }

    pub fn invalid(&self) -> bool {
        self.invalid
    }

    pub fn active(&self) -> &Theme {
        self.preview.as_ref().unwrap_or(&self.saved)
    }

    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }

    pub fn preview(&mut self, theme: Theme) {
        self.preview = Some(theme);
    }

    pub fn cancel(&mut self) {
        self.preview = None;
    }

    pub fn apply(&mut self) -> io::Result<()> {
        if let Some(theme) = &self.preview {
            theme.validate()?;
            if let Some(path) = &self.path {
                crate::storage::atomic(path, &serde_json::to_vec(theme)?, true)
                    .map_err(io::Error::other)?;
            }
            self.saved = theme.clone();
            self.preview = None;
            self.invalid = false;
        }
        Ok(())
    }

    pub fn reset(&mut self) -> io::Result<()> {
        self.preview(Theme::default());
        self.apply()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    #[test]
    fn partial_theme_inherits_exactly_one_base() {
        let journal = Theme::parse(b"{}").unwrap();
        let compact = Theme::parse(br#"{"compact":true}"#).unwrap();
        assert_eq!(journal, Theme::default());
        assert_eq!(journal.name(), "Journal");
        assert_eq!(compact.name(), "Compact");
        let custom = Theme::parse(br#"{"compact":true,"size":24}"#).unwrap();
        assert_eq!(
            custom,
            Theme {
                size: 24,
                ..compact
            }
        );
        assert_eq!(custom.name(), "Custom");
        assert_eq!(Theme::rgb("#ab01Cf"), [0xab, 1, 0xcf]);
    }

    #[test]
    fn reject_host_overrides_low_contrast_and_unavailable_font_names() {
        for bytes in [
            r##"{"approval":"#000000"}"##,
            r##"{"focus":"#000000"}"##,
            r##"{"font":"Unknown Display Font"}"##,
            r##"{"font":"url(http://example.invalid/font)"}"##,
            r##"{"accent":"#ffffff"}"##,
            r##"{"compact":true,"soft":"#abc2cd"}"##,
            r##"{"ink":"#1234é"}"##,
            r##"{"paper":"#fffffe;"}"##,
            r##"{"size":11}"##,
            r##"{"spacing":37}"##,
            r##"{"radius":25}"##,
            r##"{"radius":1,"radius":0}"##,
        ] {
            assert!(Theme::parse(bytes.as_bytes()).is_err(), "{bytes}");
        }
    }

    #[test]
    fn only_applied_themes_survive_restart_and_reset_replaces_invalid_data() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("tn-theme-{}", trust_network::Id::new()?));
        fs::create_dir(&dir)?;
        let path = dir.join(FILE);
        let prefs = || Preferences::open(Some(&dir));
        let mut first = prefs();
        assert!(!first.invalid());
        let custom = Theme::parse(include_bytes!("../../themes/indigo.json"))?;
        first.preview(custom.clone());
        assert_eq!(first.active(), &custom);
        assert!(first.previewing());
        assert!(!path.exists());
        first.apply()?;
        assert!(!first.previewing());
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
        let mut second = prefs();
        assert_eq!(second.active(), &custom);
        second.preview(Theme::journal());
        second.cancel();
        assert_eq!(second.active(), &custom);

        fs::write(&path, b"{")?;
        assert!(prefs().invalid());
        fs::write(&path, vec![b' '; LIMIT + 1])?;
        assert!(prefs().invalid());
        fs::remove_file(&path)?;
        let target = dir.join("other");
        fs::write(&target, br#"{"compact":true}"#)?;
        symlink(&target, &path)?;
        let mut broken = prefs();
        assert!(broken.invalid());
        assert_eq!(broken.active(), &Theme::default());
        broken.reset()?;
        assert!(!prefs().invalid());
        assert_eq!(prefs().active(), &Theme::default());
        assert_eq!(Theme::load(&target)?, Theme::compact());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
