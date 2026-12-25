//! Local A2UI 1.0 forms. An imported action is a message to the producer.
//! Only the host that owns a signed instance can interpret a guest activation.
mod export;
mod returned;
pub use returned::Submission;
#[cfg(test)]
mod tests;
mod wire;

use crate::{
    Binding, Control, Field, Group, GroupKind, PublicPost, prepare_controls, validate_controls,
};
use std::collections::BTreeSet;
use wire::{Create, Initial, Map, Node, Path, Text, Update, decode, identifier};

pub const BASIC: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
pub const FORMS: &str = "urn:trust-network:a2ui:forms:1";
pub const MAX_WIRE_BYTES: usize = 524_288;

/// No private text or producer-supplied strings in diagnostics.
#[derive(Debug, Clone, Copy)]
pub struct Error;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Invalid or unsupported tn-forms/1 presentation")
    }
}

impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

/// One independent surface. String identities never double as native handles.
#[derive(Clone)]
pub struct Form {
    surface: String,
    guest: bool,
    catalog: String,
    nodes: Map<Node>,
    definitions: Vec<String>,
    model: Map<String>,
    edits: Map<String>,
    recovery: Map<String>,
    layout: Layout,
}

#[derive(Clone, Default)]
struct Layout {
    controls: Vec<Control>,
    bindings: Vec<Binding>,
    handles: Map<u32>,
    next: u64,
}

#[derive(Default, PartialEq, Eq)]
struct Targets<'a> {
    nodes: Vec<&'a Node>,
    audience: Option<&'a str>,
}

impl Form {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let Initial {
            version,
            create_surface: c,
        } = decode(bytes)?;
        Self::create(version, c, false)
    }

    fn create(version: String, c: Create, guest: bool) -> Result<Self> {
        if version != "1.0"
            || c.send_data_model
            || !(1..=64).contains(&c.surface_id.len())
            || !matches!(c.catalog_id.as_str(), BASIC | FORMS)
            || c.data_model.keys().any(|key| !identifier(key))
        {
            return Err(Error);
        }
        let mut form = Form {
            surface: c.surface_id,
            guest,
            catalog: c.catalog_id,
            nodes: Map::new(),
            definitions: Vec::new(),
            model: c.data_model,
            edits: Map::new(),
            recovery: Map::new(),
            layout: Layout::default(),
        };
        form.replace(c.components)?;
        Ok(form)
    }

    pub fn controls(&self) -> &[Control] {
        &self.layout.controls
    }
    pub fn bindings(&self) -> &[Binding] {
        &self.layout.bindings
    }
    pub fn deleted(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Serialize the visible form including local values. Only for an explicitly
    /// selected local consumer. Action messages carry just their declared context.
    pub fn export(&self) -> Result<Vec<u8>> {
        if self.deleted() {
            return Err(Error);
        }
        let mut data_model = self.model.clone();
        data_model.extend(self.edits.clone());
        let bytes = serde_json::to_vec(&Initial {
            version: "1.0".into(),
            create_surface: Create {
                surface_id: self.surface.clone(),
                catalog_id: self.catalog.clone(),
                components: self
                    .definitions
                    .iter()
                    .map(|key| self.nodes[key].clone())
                    .collect(),
                send_data_model: false,
                data_model,
            },
        })
        .map_err(|_| Error)?;
        if bytes.len() > MAX_WIRE_BYTES {
            return Err(Error);
        }
        Ok(bytes)
    }

    fn assign_guest_ids(&mut self, controls: &[Control]) -> Result<()> {
        self.layout.handles = controls
            .iter()
            .filter_map(Control::id)
            .map(|id| (format!("c{id}"), id))
            .collect();
        self.layout.next = self
            .layout
            .handles
            .values()
            .max()
            .map_or(0, |&id| u64::from(id) + 1);
        self.refresh()
    }

    fn replace(&mut self, components: Vec<Node>) -> Result<()> {
        let mut changed = BTreeSet::new();
        if components.is_empty() {
            return Err(Error);
        }
        for node in components {
            if !identifier(node.id())
                || !changed.insert(node.id().to_owned())
                || (self.catalog == BASIC && !node.basic())
            {
                return Err(Error);
            }
            if !self.nodes.contains_key(node.id()) {
                self.definitions.push(node.id().to_owned());
            }
            self.nodes.insert(node.id().to_owned(), node);
        }
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        self.walk("root", 0, &mut seen, &mut order)?;
        if !changed.is_subset(&seen) || seen.len() > 129 {
            return Err(Error);
        }
        self.nodes.retain(|id, _| seen.contains(id));
        self.definitions.retain(|id| seen.contains(id));
        self.project(order)
    }

    // The span includes nested headers but excludes root and button captions.
    fn walk(
        &self,
        id: &str,
        depth: usize,
        seen: &mut BTreeSet<String>,
        order: &mut Vec<(String, u32)>,
    ) -> Result<()> {
        if depth > 9 || !seen.insert(id.into()) {
            return Err(Error);
        }
        let node = self.nodes.get(id).ok_or(Error)?;
        if depth == 0 && !matches!(node, Node::Column { label: None, .. }) {
            return Err(Error);
        }
        let index = order.len();
        if depth > 0 {
            if index == 64 {
                return Err(Error);
            }
            order.push((id.into(), 0));
        }
        match node {
            Node::Column { children, .. }
            | Node::List { children, .. }
            | Node::Details { children, .. }
            | Node::PublicFeed { children, .. } => {
                if children.len() > 64 || (depth > 0 && children.is_empty()) {
                    return Err(Error);
                }
                for child in children {
                    self.walk(child, depth + 1, seen, order)?;
                }
                if depth > 0 {
                    order[index].1 = (order.len() - index - 1) as u32;
                }
            }
            Node::Button { child, .. } | Node::Shortcut { child, .. }
                if !seen.insert(child.clone())
                    || !matches!(
                        self.nodes.get(child),
                        Some(Node::Text {
                            text: Text::Literal(_),
                            live: None,
                            ..
                        })
                    ) =>
            {
                return Err(Error);
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve(&self, path: &Path) -> Result<&String> {
        let key = path.key()?;
        self.edits
            .get(key)
            .or_else(|| self.model.get(key))
            .ok_or(Error)
    }

    fn refresh(&mut self) -> Result<()> {
        let mut order = Vec::new();
        self.walk("root", 0, &mut BTreeSet::new(), &mut order)?;
        self.project(order)
    }

    fn project(&mut self, order: Vec<(String, u32)>) -> Result<()> {
        let mut layout = Layout {
            next: self.layout.next,
            ..Layout::default()
        };
        for (name, _) in &order {
            if matches!(
                self.nodes[name],
                Node::TextField { .. }
                    | Node::Address { .. }
                    | Node::Button { .. }
                    | Node::Shortcut { .. }
            ) {
                let id = if let Some(id) = self.layout.handles.get(name) {
                    *id
                } else {
                    let id = layout.next.try_into().map_err(|_| Error)?;
                    layout.next += 1;
                    id
                };
                layout.handles.insert(name.clone(), id);
            }
        }
        let mut paths = 0;
        for (name, count) in order {
            let node = &self.nodes[&name];
            let handle = || layout.handles[&name];
            let control = match node {
                Node::Column { label, .. }
                | Node::List { label, .. }
                | Node::Details { label, .. }
                | Node::PublicFeed { label, .. } => {
                    let kind = match node {
                        Node::Column { .. } => GroupKind::Section,
                        Node::List { .. } => GroupKind::List,
                        Node::PublicFeed {
                            action,
                            draft,
                            destination,
                            ..
                        } => {
                            let (
                                Some(Node::TextField { value, .. }),
                                Some(Node::Button { action: send, .. }),
                            ) = (self.nodes.get(draft), self.nodes.get(action))
                            else {
                                return Err(Error);
                            };
                            if !send.event.context.values().any(|path| path == value) {
                                return Err(Error);
                            }
                            layout.bindings.push(Binding::PublicPost(PublicPost {
                                action: *layout.handles.get(action).ok_or(Error)?,
                                draft: *layout.handles.get(draft).ok_or(Error)?,
                                destination: destination.clone(),
                            }));
                            GroupKind::PublicFeed
                        }
                        _ => GroupKind::Details,
                    };
                    Control::Group(Group {
                        label: label.as_ref().map_or_else(String::new, |l| l.label.clone()),
                        kind,
                        count,
                    })
                }
                Node::Heading { text, .. } => Control::Heading(text.clone()),
                Node::Status { text, .. } => Control::Status(text.clone()),
                Node::Text { text, live, .. } => {
                    let text = match text {
                        Text::Literal(s) => s,
                        Text::Bound(p) => self.resolve(p)?,
                    };
                    match live {
                        Some(l) if l.live == "polite" => Control::Status(text.clone()),
                        None => Control::Label(text.clone()),
                        _ => return Err(Error),
                    }
                }
                Node::Address { label, value, .. } => Control::Address(Field {
                    id: handle(),
                    label: label.clone(),
                    value: value.clone(),
                }),
                Node::TextField {
                    label,
                    value,
                    variant,
                    ..
                } => {
                    let field = Field {
                        id: handle(),
                        label: label.clone(),
                        value: self.resolve(value)?.clone(),
                    };
                    match variant.as_str() {
                        "shortText" if !field.value.contains(['\n', '\r']) => {
                            Control::TextField(field)
                        }
                        "longText" => Control::Multiline(field),
                        _ => return Err(Error),
                    }
                }
                Node::Button { child, action, .. } | Node::Shortcut { child, action, .. } => {
                    let event = &action.event;
                    // A full guest view has at most 32 buttons × 32 fields.
                    paths += event.context.len();
                    if paths > 1024 {
                        return Err(Error);
                    }
                    if !identifier(&event.name) {
                        return Err(Error);
                    }
                    let mut total = 0;
                    for (key, path) in &event.context {
                        total += self.resolve(path)?.len();
                        if !identifier(key) || total > 32768 {
                            return Err(Error);
                        }
                    }
                    if let Node::Shortcut { target, .. } = node {
                        layout.bindings.push(Binding::Navigate((handle(), *target)));
                    }
                    let Node::Text {
                        text: Text::Literal(caption),
                        ..
                    } = &self.nodes[child]
                    else {
                        return Err(Error);
                    };
                    Control::Button((handle(), caption.clone()))
                }
            };
            layout.controls.push(control);
        }
        // Validate public relationships without replacing localized captions.
        // An imported claim is never a host-verified audience or destination.
        if !validate_controls(&layout.controls)
            || !prepare_controls(&mut layout.controls.clone(), &layout.bindings)
        {
            return Err(Error);
        }
        let model_len: usize = self
            .model
            .iter()
            .map(|(key, value)| self.edits.get(key).unwrap_or(value).len())
            .sum();
        if model_len > 32768 {
            return Err(Error);
        }
        // Patches can each fit on the wire while the merged, escaped snapshot
        // no longer does. Check the committed and edited projections before
        // they become visible. Guest frames have fixed short binding names.
        if !self.guest {
            self.export()?;
        }
        self.layout = layout;
        Ok(())
    }

    fn node(&self, handle: u32) -> Result<&Node> {
        let (name, _) = self
            .layout
            .handles
            .iter()
            .find(|(_, id)| **id == handle)
            .ok_or(Error)?;
        self.nodes.get(name).ok_or(Error)
    }

    /// Edit shared paths locally. Keep the committed baseline valid for cancel.
    pub fn edit(&mut self, id: u32, value: String) -> Result<()> {
        let Node::TextField { value: path, .. } = self.node(id)? else {
            return Err(Error);
        };
        if value.len() > 4000 || value.contains('\0') {
            return Err(Error);
        }
        let key = path.key()?.to_owned();
        let mut next = self.clone();
        if value == next.model[&key] {
            next.edits.remove(&key);
        } else {
            next.edits.insert(key, value);
        }
        next.refresh()?;
        *self = next;
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.edits.clear();
        if !self.deleted() {
            self.refresh().expect("validated baseline");
        }
    }

    /// A replacement retires conflicting drafts. Keep them private for explicit recovery.
    pub fn recovered(&self, key: &str) -> Option<&str> {
        self.recovery.get(key).map(String::as_str)
    }

    pub fn update(&mut self, bytes: &[u8]) -> Result<()> {
        self.apply(decode(bytes)?)
    }

    /// Apply one bounded producer reply. A failure leaves the entire view intact.
    pub fn update_batch(&mut self, bytes: &[u8]) -> Result<()> {
        let updates = wire::decode_batch(bytes)?;
        if updates.len() > 64 {
            return Err(Error);
        }
        if updates.is_empty() {
            return Ok(());
        }
        let mut next = self.clone();
        for update in updates {
            next.apply(update)?;
        }
        // A producer can replace the meaning of a button without changing
        // its component ID. Retire the line display's numeric handles once
        // per reply, keeping the external IDs and any surviving edits.
        if !next.deleted() {
            next.layout.handles.clear();
            next.refresh()?;
        }
        *self = next;
        Ok(())
    }

    // Compare both sides of a patch. Even an unchanged field can acquire a
    // new recipient. Include captions and public terms, but not ordinary
    // status or echo text. Look only at the validated producer baseline.
    fn targets(&self, key: &str) -> Result<Targets<'_>> {
        let bound = |path: &Path| path.path.strip_prefix('/') == Some(key);
        let consumes = |node: &Node| {
            matches!(node, Node::Button { action, .. } | Node::Shortcut { action, .. }
                if action.event.context.values().any(bound))
        };
        let mut targets = Targets::default();
        for node in self.nodes.values() {
            match node {
                Node::TextField { value, .. } if bound(value) => targets.nodes.push(node),
                Node::Button { child, .. } | Node::Shortcut { child, .. } if consumes(node) => {
                    targets.nodes.extend([node, &self.nodes[child]]);
                }
                Node::PublicFeed {
                    action, children, ..
                } if consumes(&self.nodes[action]) => {
                    targets.nodes.push(node);
                    for child in children {
                        let audience = &self.nodes[child];
                        if let Node::Text { text, .. } = audience {
                            targets.nodes.push(audience);
                            if let Text::Bound(path) = text {
                                targets.audience = Some(&self.model[path.key()?]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(targets)
    }

    fn apply(&mut self, update: Update) -> Result<()> {
        if self.guest {
            return Err(Error);
        }
        if update.version != "1.0" {
            return Err(Error);
        }
        let mut next = self.clone();
        let mut dirty = std::mem::take(&mut next.edits);
        match (
            update.update_data_model,
            update.update_components,
            update.delete_surface,
        ) {
            (Some(data), None, None) if data.surface_id == self.surface && !self.deleted() => {
                let path = Path { path: data.path };
                let key = path.key()?;
                *next.model.get_mut(key).ok_or(Error)? = data.value;
                if let Some(draft) = dirty.remove(key) {
                    next.recovery.insert(key.to_owned(), draft);
                }
                next.refresh()?;
            }
            (None, Some(patch), None) if patch.surface_id == self.surface && !self.deleted() => {
                next.replace(patch.components)?;
            }
            (None, None, Some(delete)) => {
                if !(1..=64).contains(&delete.surface_id.len()) {
                    return Err(Error);
                }
                if delete.surface_id != self.surface {
                    return Ok(());
                }
                next.nodes.clear();
                next.definitions.clear();
                next.model.clear();
                next.layout = Layout::default();
                next.recovery.extend(dirty);
                *self = next;
                return Ok(());
            }
            _ => return Err(Error),
        }
        for (key, draft) in dirty {
            if self.targets(&key)? == next.targets(&key)? {
                next.edits.insert(key, draft);
            } else {
                next.recovery.insert(key, draft);
            }
        }
        next.refresh()?;
        *self = next;
        Ok(())
    }

    /// Called only after the display has consumed its private, current input ticket.
    pub fn action(&mut self, id: u32, timestamp: &str) -> Result<Vec<u8>> {
        if !returned::valid_time(timestamp) {
            return Err(Error);
        }
        let node = self.node(id)?;
        let (Node::Button { action, .. } | Node::Shortcut { action, .. }) = node else {
            return Err(Error);
        };
        let event = &action.event;
        let mut context = Map::new();
        let mut next = self.clone();
        for (name, path) in &event.context {
            context.insert(name.clone(), self.resolve(path)?);
            let key = path.key()?;
            if let Some(edit) = next.edits.remove(key) {
                next.model.insert(key.into(), edit);
            }
        }
        let bytes = serde_json::to_vec(&serde_json::json!({
            "version": "1.0",
            "action": {"surfaceId": self.surface, "sourceComponentId": node.id(),
                       "name": event.name, "timestamp": timestamp, "context": context}
        }))
        .map_err(|_| Error)?;
        // A partial submission must also leave a valid cancel target.
        let edits = std::mem::take(&mut next.edits);
        next.refresh()?;
        next.edits = edits;
        next.refresh()?;
        *self = next;
        Ok(bytes)
    }
}
