//! Files owns the available answers. Only the line adapter interprets command words.
use super::super::console::window::file_input;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::desktop) enum Answer {
    Text(String),
    Accept,
    Decline,
    Anyone,
    Community,
    Exact,
    Following,
    Clear,
    Continue,
}

#[derive(Clone, Copy)]
pub(in crate::desktop) enum Question<'a> {
    Text(&'a str),
    Decision(&'a str),
    Audience,
    LinkSource,
    LinkKind,
    Edit(&'a str),
    Return,
}

#[derive(Serialize)]
pub(in crate::desktop) struct Prompt<'a> {
    label: &'a str,
    entry: Option<&'static str>,
    choices: &'static [(Answer, &'static str)],
    review: bool,
    max_bytes: usize,
}

const MAX_BYTES: usize = 4096;

impl<'a> Question<'a> {
    pub(in crate::desktop) fn prompt(self) -> Prompt<'a> {
        use Answer::*;
        let (label, entry, choices): (_, _, &[_]) = match self {
            Self::Text(label) => (label, Some("Continue"), &[]),
            Self::Decision(label) => (label, None, &[(Decline, "No"), (Accept, "Yes")]),
            Self::Audience => (
                "Who can read this share?",
                Some("Use up to 8 named reader GUIDs"),
                &[
                    (Anyone, "Anyone with a forwardable secret link"),
                    (Community, "Community"),
                ],
            ),
            Self::LinkSource => (
                "Open a private link",
                Some("Use link file"),
                &[(Community, "Community")],
            ),
            Self::LinkKind => (
                "Link type",
                None,
                &[(Exact, "Exact revision"), (Following, "Follow changes")],
            ),
            Self::Edit(label) => (label, Some("Continue"), &[(Clear, "Clear")]),
            Self::Return => ("Return to the desktop", None, &[(Continue, "Continue")]),
        };
        Prompt {
            label,
            entry,
            choices,
            review: matches!(self, Self::Decision(_)),
            max_bytes: MAX_BYTES,
        }
    }

    pub(super) fn ask(self) -> Result<Answer> {
        let prompt = self.prompt();
        let answer = if let Some(reply) = file_input(&prompt) {
            reply?
        } else {
            let label = match self {
                Self::Decision(label) => format!("{label} [yes/no]"),
                Self::Text(label) => label.into(),
                Self::Audience => "Up to 8 named reader GUIDs (fixed list), anyone for a forwardable secret link, or community".into(),
                Self::LinkSource => "Private link file (or community)".into(),
                Self::LinkKind => "Link type (exact or following)".into(),
                Self::Edit(label) => format!("{label}, - clears it"),
                Self::Return => "Press Enter to return to the desktop".into(),
            };
            self.parse_line(line(&label)?)
        };
        prompt.validate(answer)
    }

    fn parse_line(self, value: String) -> Answer {
        match (self, value.as_str()) {
            (Self::Decision(_), "yes") => Answer::Accept,
            (Self::Decision(_), "no") => Answer::Decline,
            (Self::Audience, "anyone") => Answer::Anyone,
            (Self::Audience | Self::LinkSource, "community") => Answer::Community,
            (Self::LinkKind, "exact") => Answer::Exact,
            (Self::LinkKind, "following") => Answer::Following,
            (Self::Edit(_), "-") => Answer::Clear,
            (Self::Return, "") => Answer::Continue,
            _ => Answer::Text(value),
        }
    }
}

impl Prompt<'_> {
    fn validate(&self, answer: Answer) -> Result<Answer> {
        if let Answer::Text(value) = &answer {
            ensure!(
                self.entry.is_some()
                    && value.len() <= self.max_bytes
                    && !value.chars().any(char::is_control),
                "invalid file input"
            );
        } else {
            ensure!(
                self.choices.iter().any(|(choice, _)| *choice == answer),
                "invalid file choice"
            );
        }
        Ok(answer)
    }
}

pub(super) fn input(label: &str) -> Result<String> {
    let Answer::Text(text) = Question::Text(label).ask()? else {
        bail!("expected text")
    };
    Ok(text)
}

pub(super) fn decide(label: &str) -> Result<bool> {
    Ok(Question::Decision(label).ask()? == Answer::Accept)
}

pub(super) fn confirm(label: &str) -> Result<()> {
    ensure!(decide(label)?, "declined");
    Ok(())
}

fn line(message: &str) -> Result<String> {
    print!("{message} > ");
    io::stdout().flush()?;
    let mut line = String::new();
    // Private prompt answers share stdin with the desktop. Do not buffer a
    // following activation into the private reader, or vice versa.
    let mut source = io::BufReader::with_capacity(1, fs::File::from(rustix::io::dup(io::stdin())?));
    ensure!(
        source.by_ref().take(4098).read_line(&mut line)? > 0,
        "input closed"
    );
    if !line.ends_with('\n') {
        source.skip_until(b'\n')?;
        anyhow::bail!("invalid input");
    }
    let value = line.trim();
    ensure!(
        value.len() <= 4096 && !value.chars().any(char::is_control),
        "invalid input"
    );
    Ok(value.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisions_accept_only_the_offered_choices() {
        let question = Question::Decision("¿Cambiar los lectores?");
        for text in ["sí", "", "no", "yes"] {
            assert!(
                question
                    .prompt()
                    .validate(Answer::Text(text.into()))
                    .is_err()
            );
        }
        for text in ["sí", "", "n"] {
            assert!(
                question
                    .prompt()
                    .validate(question.parse_line(text.into()))
                    .is_err()
            );
        }
        assert_eq!(question.parse_line("yes".into()), Answer::Accept);
        assert_eq!(question.parse_line("no".into()), Answer::Decline);
        assert!(question.prompt().validate(Answer::Accept).is_ok());
        assert!(question.prompt().validate(Answer::Decline).is_ok());
        assert!(question.prompt().validate(Answer::Community).is_err());
        assert!(Question::Return.prompt().validate(Answer::Accept).is_err());
        assert!(
            Question::LinkKind
                .prompt()
                .validate(Answer::Anyone)
                .is_err()
        );
        assert!(
            Question::LinkSource
                .prompt()
                .validate(Answer::Anyone)
                .is_err()
        );
    }

    #[test]
    fn command_words_are_local_to_their_line_prompt() {
        let text = Question::Text("Title");
        for word in ["yes", "anyone", "-", "exact", "community"] {
            assert_eq!(text.parse_line(word.into()), Answer::Text(word.into()));
        }
        let source = Question::LinkSource;
        assert_eq!(source.parse_line("community".into()), Answer::Community);
        let path = "community".to_owned();
        assert_eq!(
            source
                .prompt()
                .validate(Answer::Text(path.clone()))
                .unwrap(),
            Answer::Text(path)
        );
        assert!(
            text.prompt()
                .validate(Answer::Text("é".repeat(2048)))
                .is_ok()
        );
        assert!(
            text.prompt()
                .validate(Answer::Text("é".repeat(2049)))
                .is_err()
        );
        assert!(text.prompt().validate(Answer::Text("a\nb".into())).is_err());
    }
}
