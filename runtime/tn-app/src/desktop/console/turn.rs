//! Each presentation of the desktop accepts at most one response. This
//! includes host prompts that advance without a new guest generation.
use super::{Desktop, Event, Overlay};

pub(in crate::desktop) enum ThemeAction {
    Toggle,
    Save,
    Cancel,
    Reset,
}

impl Desktop {
    fn change_theme(&mut self, action: ThemeAction) {
        use super::super::theme::Theme;
        let result = match action {
            ThemeAction::Toggle => {
                let next = if self.themes.active().compact {
                    Theme::journal()
                } else {
                    Theme::compact()
                };
                self.themes.preview(next);
                Ok(())
            }
            ThemeAction::Cancel => {
                self.themes.cancel();
                Ok(())
            }
            ThemeAction::Save if self.themes.previewing() => self.themes.apply(),
            ThemeAction::Save => return,
            ThemeAction::Reset => self.themes.reset(),
        };
        if result.is_err() {
            self.notice = "Could not save appearance";
        }
    }

    // Only the host may turn a displayed menu index into a selection.
    fn select_row(&mut self, index: usize) -> bool {
        if self.prompt() {
            return false;
        }
        let count = match &self.overlay {
            Some(Overlay::Dialog(d)) => d.rows.len(),
            Some(Overlay::Menu(menu, _)) => menu.rows(self).len(),
            Some(Overlay::Overview { .. }) => return false,
            None => {
                let page = if self.navigating {
                    self.nav.as_ref()
                } else {
                    Some(&self.page)
                };
                if page.is_some_and(|p| p.suspended) {
                    return index == 0;
                }
                let Some(p) = page.filter(|p| p.guest.is_none()) else {
                    return false;
                };
                p.rows.len()
            }
        };
        if index >= count {
            return false;
        }
        match &mut self.overlay {
            Some(Overlay::Dialog(d)) => d.focus = index,
            Some(Overlay::Menu(_, focus)) => *focus = index,
            None if self.navigating => self.nav.as_mut().unwrap().focus = index,
            None => self.page.focus = index,
            _ => return false,
        }
        true
    }
}

#[derive(PartialEq)]
struct Target {
    context: super::super::Context,
    instance: u64,
    generation: Option<u64>,
    companion: Option<(u64, Option<u64>)>,
    navigating: bool,
    prompt: bool,
}

impl Target {
    fn current(desk: &Desktop) -> Self {
        let page = desk.visible_page();
        Self {
            context: desk.context,
            instance: page.instance,
            generation: page.guest.as_ref().map(|g| g.generation()),
            companion: desk
                .companion_page()
                .map(|p| (p.instance, p.guest.as_ref().map(|g| g.generation()))),
            navigating: desk.navigating,
            prompt: desk.prompt(),
        }
    }
}

#[derive(Default)]
pub(super) struct Interaction {
    serial: u64,
    shown: Option<(Target, (usize, usize))>,
    copied: Option<String>,
}

pub(super) enum Response {
    Failed(std::io::Error),
    Refresh,
    Wait,
    Copied(String),
    Continue,
    Quit,
}

impl Interaction {
    /// Give replacement displays a new ticket range even if the first page
    /// and generation are identical. Reserve the high bit for Files questions.
    pub(super) fn window() -> std::io::Result<Self> {
        let seed = u64::from_le_bytes(crypto::random().map_err(std::io::Error::other)?);
        Ok(Self {
            serial: seed >> 2,
            ..Self::default()
        })
    }

    pub fn show(&mut self, desk: &Desktop, size: (usize, usize)) -> u64 {
        self.serial = self
            .serial
            .checked_add(1)
            .expect("display counter exhausted");
        self.shown = Some((Target::current(desk), size));
        self.serial
    }

    // A click in the unfocused Home spends one ticket for both the focus
    // change and the selection. The ordinary navigation turn checks both
    // pages for replacement or worker loss before changing either one.
    pub(super) fn dispatch_home(
        &mut self,
        desk: &mut Desktop,
        ticket: u64,
        event: Event,
    ) -> Response {
        if desk.navigating {
            return Response::Refresh;
        }
        let Some(home) = desk.companion() else {
            return Response::Refresh;
        };
        let valid = match event {
            Event::Activate(id) => home
                .controls
                .iter()
                .any(|c| matches!(c, app_runtime::Control::Button((button, _)) if *button == id)),
            Event::SelectRow(i) => i < home.rows.len(),
            _ => false,
        };
        if !valid
            || !matches!(
                self.dispatch(desk, ticket, Event::Navigation),
                Response::Continue
            )
            || !desk.navigating
        {
            return Response::Refresh;
        }
        let event = if let Event::SelectRow(i) = event {
            if !desk.select_row(i) {
                return Response::Refresh;
            }
            Event::Enter
        } else {
            event
        };
        desk.handle(event);
        Response::Continue
    }

    pub fn dispatch(&mut self, desk: &mut Desktop, ticket: u64, mut event: Event) -> Response {
        if ticket != self.serial {
            return Response::Refresh;
        }
        let Some((target, (width, height))) = self.shown.take() else {
            return Response::Refresh;
        };
        if (desk.poll() || Target::current(desk) != target)
            && !matches!(event, Event::Quit | Event::Host)
        {
            return Response::Refresh;
        }
        if !desk.surface().fits()
            && !matches!(
                event,
                Event::Quit | Event::Host | Event::Back | Event::Answer(false)
            )
        {
            return Response::Refresh;
        }
        if desk.imported.is_none() && matches!(event, Event::Language(_) | Event::RemoveTranslation)
        {
            let change = match event {
                Event::Language(list) => {
                    let next = list.as_deref().unwrap_or(if desk.languages.host() == "es" {
                        "en"
                    } else {
                        "es"
                    });
                    desk.languages.change(&desk.profile, Some(next), None)
                }
                Event::RemoveTranslation if desk.overlay.is_none() && !desk.navigating => {
                    let Some(guest) = &desk.page.guest else {
                        return Response::Refresh;
                    };
                    desk.languages.remove(&desk.profile, guest)
                }
                _ => return Response::Refresh,
            };
            if change.is_ok() {
                desk.scroll = 0;
                desk.reflow_review();
            } else {
                desk.notice = "Language settings unchanged";
            }
            return Response::Refresh;
        }
        if let Event::Theme(action) = event {
            desk.change_theme(action);
            desk.reflow_review();
            return Response::Refresh;
        }
        if let Event::SwitchPage(target) | Event::ReviewClose(target) = event {
            if desk.graphical && desk.playground && desk.companion_page().is_some() {
                use super::super::managers::{Command, RunningTarget};
                desk.overlay = None;
                let switch = matches!(event, Event::SwitchPage(_));
                match target {
                    RunningTarget::Worker(worker) => desk.manager_command(if switch {
                        Command::Resume(worker)
                    } else {
                        Command::AskClose(worker)
                    }),
                    RunningTarget::SystemManager if switch => desk.show_manager(),
                    RunningTarget::SystemManager if desk.in_system() => {
                        desk.inspect_command(super::super::inspector::Command::Close);
                    }
                    RunningTarget::SystemManager => desk.background_manager = None,
                }
            }
            return Response::Refresh;
        }
        if let Event::SelectNetwork(index) = event {
            if desk.playground && desk.companion_page().is_some() {
                desk.review_network(index);
            }
            return Response::Refresh;
        }
        if desk.imported.is_none()
            && let Event::SelectRow(index) = event
        {
            if !desk.select_row(index) {
                return Response::Refresh;
            }
            event = Event::Enter;
        }
        if desk.inspector_dialog_open()
            && let Some(Overlay::Dialog(dialog)) = &mut desk.overlay
        {
            let step = height.saturating_sub(6).max(1);
            let target = match event {
                Event::InspectorFocus(index) => Some(index),
                Event::Scroll(true) => Some(dialog.focus.saturating_add(step)),
                Event::Scroll(false) => Some(dialog.focus.saturating_sub(step)),
                _ => None,
            };
            if let Some(index) = target {
                dialog.focus = index.min(dialog.rows.len().saturating_sub(1));
                return Response::Refresh;
            }
        }
        if let Event::Scroll(down) = event
            && desk.active_controls().is_some()
        {
            let step = height.saturating_sub(6).max(1) as isize;
            desk.scroll = (desk.scroll + if down { step } else { -step }).clamp(-32768, 32768);
            return Response::Refresh;
        }
        // Restoring the focus marker cannot also run a hidden action.
        if desk.scroll != 0 {
            desk.scroll = 0;
            if !matches!(event, Event::Quit | Event::Back | Event::Host) {
                return Response::Refresh;
            }
        }
        if let Event::Copy(id) = event {
            if let Some(value) = desk.address(id).map(str::to_owned) {
                self.copied = Some(value.clone());
                desk.notice = if desk.graphical {
                    "Address copied. Paste it into an empty field."
                } else {
                    "Address copied here. Ctrl-V to paste in an empty field"
                };
                return Response::Copied(value);
            }
            desk.notice = "No address to copy";
            return Response::Refresh;
        }
        if matches!(event, Event::PasteAddress)
            && desk.inspector_dialog_open()
            && desk.accepts_link()
        {
            if let Some(link) = &self.copied {
                desk.handle(Event::ApplicationLink(link.clone()));
            }
            return Response::Refresh;
        }
        if matches!(event, Event::PasteAddress | Event::PasteInto(_)) {
            let field = desk.active_controls().and_then(|controls| match event {
                Event::PasteInto(id) => controls
                    .iter()
                    .filter_map(app_runtime::Control::editable)
                    .find(|field| field.id == id),
                _ => controls.get(desk.page.focus)?.editable(),
            });
            if let (Some(field), Some(value)) = (field, &self.copied)
                && field.value.is_empty()
            {
                event = Event::Change(field.id, value.clone());
            } else {
                desk.notice = "Copy an address and select an empty field";
                return Response::Refresh;
            }
        }
        // A standalone form can use local editing and display operations.
        // No event from it reaches a host menu, guest or approval.
        if let Some(local) = &mut desk.imported {
            return local.dispatch(event, &mut desk.page.focus, &mut desk.notice);
        }
        if let Some(Overlay::Dialog(d)) = &desk.overlay
            && d.approval()
            && matches!(event, Event::Answer(true) | Event::Rule(_))
            && !d.reviewed(height)
        {
            return Response::Refresh;
        }
        if matches!(event, Event::Wait) {
            return Response::Wait;
        }
        if matches!(event, Event::Enter)
            && desk
                .networks
                .selection()
                .is_some_and(|name| name.len() + 3 > width)
        {
            return Response::Refresh;
        }
        #[cfg(feature = "test-interrupt")]
        if let Event::Exchange(activation) = event {
            return activation.dispatch(desk);
        }
        // A validated Home selection can leave a menu. Reviews and
        // outstanding requests never have a selectable companion.
        if desk.playground
            && desk.graphical
            && matches!(event, Event::Navigation)
            && desk.companion_page().is_some()
        {
            desk.overlay = None;
        }
        if desk.handle(event) {
            Response::Continue
        } else {
            Response::Quit
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Home;
    use super::*;

    #[test]
    fn queued_answer_cannot_cross_a_redraw_or_answer_the_next_review() {
        let mut desk = Desktop::new(Home::None);
        let mut interaction = Interaction::default();
        let instance = desk.page.instance;
        desk.overlay = Some(Overlay::Overview { instance });
        // An incomplete question can still be dismissed, never approved.
        let empty = interaction.show(&desk, (100, 30));
        assert!(matches!(
            interaction.dispatch(&mut desk, empty, Event::Answer(true)),
            Response::Refresh
        ));
        assert!(desk.prompt());
        desk.page.rows.push("Friday".into());
        let old = interaction.show(&desk, (100, 30));
        let new = interaction.show(&desk, (65, 15));
        assert!(matches!(
            interaction.dispatch(&mut desk, old, Event::Answer(true)),
            Response::Refresh
        ));
        assert!(desk.prompt());
        assert!(matches!(
            interaction.dispatch(&mut desk, new, Event::Answer(false)),
            Response::Continue
        ));
        assert!(!desk.prompt());
        desk.overlay = Some(Overlay::Overview { instance });
        assert!(matches!(
            interaction.dispatch(&mut desk, new, Event::Answer(true)),
            Response::Refresh
        ));
        assert!(desk.prompt());
        let next = interaction.show(&desk, (65, 15));
        desk.context.persona ^= 1;
        assert!(matches!(
            interaction.dispatch(&mut desk, next, Event::Answer(true)),
            Response::Refresh
        ));
        assert!(desk.prompt());
    }
}
