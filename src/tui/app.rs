//! Application state: screens, the directive tree, and the value store.

use crate::emit;
use crate::schema::{Directive, FieldKind};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::widgets::ListState;
use serde_json::{json, Value as J};
use std::collections::HashSet;

use super::editors::{EditKind, EnumModal, ListModal, ListStage, Modal, TextModal};
use super::kubectl::KubectlState;

/// How long a transient footer message stays up before the key-hint line
/// returns on its own.
const MESSAGE_LIFETIME: std::time::Duration = std::time::Duration::from_secs(3);

/// Address of a node inside the value tree.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Seg {
    Key(String),
    Idx(usize),
}

pub fn path_str(path: &[Seg]) -> String {
    let mut s = String::new();
    for seg in path {
        match seg {
            Seg::Key(k) => {
                if !s.is_empty() {
                    s.push('.');
                }
                s.push_str(k);
            }
            Seg::Idx(i) => s.push_str(&format!("[{i}]")),
        }
    }
    s
}

/// One visible line of the directive tree.
#[derive(Clone)]
pub struct Row {
    pub path: Vec<Seg>,
    pub depth: usize,
    pub label: String,
    /// synthetic "+ add item" row for arrays of objects
    pub is_add: bool,
    pub expandable: bool,
    pub expanded: bool,
    pub value_preview: Option<String>,
    /// required by an entered parent branch but not filled in yet
    pub required_missing: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Menu,
    Browser,
    Generate,
    Done,
    Kubectl,
}

/// One selectable row on a menu page: a section (top level, opens its kind
/// list), a bundled kind, or the kubectl command builder.
#[derive(Clone, Copy, Debug)]
pub enum MenuEntry {
    Section(usize),
    Kind(usize),
    Kubectl,
}

/// How the right-hand documentation area behaves, cycled with `v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DocMode {
    /// fixed right pane with the selected option's documentation
    Help,
    /// live YAML render of every open document
    Render,
    /// floating tooltip near the selected option
    Hover,
    /// no documentation pane at all
    Hidden,
}

impl DocMode {
    pub fn next(self) -> Self {
        match self {
            DocMode::Help => DocMode::Render,
            DocMode::Render => DocMode::Hover,
            DocMode::Hover => DocMode::Hidden,
            DocMode::Hidden => DocMode::Help,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DocMode::Help => "help",
            DocMode::Render => "render",
            DocMode::Hover => "hover",
            DocMode::Hidden => "off",
        }
    }
}

pub struct GenState {
    pub path_input: String,
    pub cursor: usize,
    pub warnings: Vec<String>,
    pub preview: String,
    pub scroll: u16,
    pub error: Option<String>,
}

pub struct App {
    pub crd: Option<crate::schema::Crd>,
    pub values: J,
    pub screen: Screen,
    /// selection within the current menu page
    pub menu_sel: usize,
    /// open section of the drill-down menu (None = section list page)
    pub menu_section: Option<usize>,
    /// active menu search (`/` opens, Enter opens the match, Esc closes)
    pub menu_search: Option<String>,
    pub rows: Vec<Row>,
    pub tree_state: ListState,
    pub expanded: HashSet<String>,
    pub modal: Modal,
    pub doc_scroll: u16,
    pub gen: Option<GenState>,
    pub written: Option<String>,
    /// transient footer feedback (action results, errors); expires on its
    /// own and any key press brings the key-hint line back
    pub message: Option<String>,
    /// when the current message expires (set together with `message`)
    pub message_until: Option<std::time::Instant>,
    /// set when editing an imported manifest: default output path
    pub source_path: Option<String>,
    /// active search (`/` opens, Enter cycles matches, Esc closes)
    pub search: Option<(String, usize)>,
    /// last searched term, for `n`
    pub last_query: Option<String>,
    /// include documentation comments in the generated manifest
    pub comments: bool,
    /// right-pane display mode (help / live render / hover / off), cycled
    /// with `v`
    pub doc_mode: DocMode,
    /// focus sits on the YAML render pane (Tab toggles) so arrows scroll it
    pub render_focus: bool,
    pub render_scroll: u16,
    /// live YAML preview of every open document (rebuilt on each edit)
    pub render_text: String,
    /// documents queued before the current one; generate writes them all
    /// into one `---`-separated file
    pub staged: Vec<(crate::schema::Crd, J)>,
    /// open document picker (`s`): Some(selected index) — index runs over
    /// the staged documents plus the current one
    pub docs_sel: Option<usize>,
    /// kubectl command builder, active while `Screen::Kubectl` is up
    pub kubectl: Option<KubectlState>,
    /// set when an external command took over the terminal: the loop must
    /// `terminal.clear()` before the next draw
    pub needs_clear: bool,
    /// layout: true = the primary screens (menu, kubectl wizard) span the
    /// whole terminal; false = compact centered windows. Toggled with `f`.
    pub wide: bool,
    pub quit: bool,
}

impl App {
    pub fn new() -> Self {
        App {
            crd: None,
            values: json!({}),
            screen: Screen::Menu,
            menu_sel: 0,
            menu_section: None,
            menu_search: None,
            rows: Vec::new(),
            tree_state: ListState::default(),
            expanded: HashSet::new(),
            modal: Modal::None,
            doc_scroll: 0,
            gen: None,
            written: None,
            message: None,
            message_until: None,
            source_path: None,
            search: None,
            last_query: None,
            comments: true,
            doc_mode: DocMode::Help,
            render_focus: false,
            render_scroll: 0,
            render_text: String::new(),
            staged: Vec::new(),
            docs_sel: None,
            kubectl: None,
            needs_clear: false,
            wide: true,
            quit: false,
        }
    }

    pub fn select_crd(&mut self, key: &str) -> anyhow::Result<()> {
        let crd = crate::schema::load_crd(key)?;
        self.crd = Some(crd);
        self.values = json!({});
        self.expanded = HashSet::from([String::new()]);
        self.screen = Screen::Browser;
        self.modal = Modal::None;
        self.doc_scroll = 0;
        self.gen = None;
        self.source_path = None;
        self.render_focus = false;
        self.render_scroll = 0;
        self.rebuild_rows();
        self.tree_state.select(Some(0));
        Ok(())
    }

    /// Loads an existing manifest for editing: matches every document's
    /// apiVersion/kind against the bundled CRDs and prefills the values.
    /// A `---`-separated multi-document file opens whole: the last document
    /// is the one being edited and the rest queue in file order (`s`
    /// switches between them, `g` writes all back in the same order).
    pub fn edit_file(&mut self, path: &std::path::Path) -> anyhow::Result<()> {
        let docs = crate::import::import_file(path)?;
        let (earlier, current) = docs.split_at(docs.len() - 1);
        // resolve every schema before touching state, so a failure leaves
        // the app as it was
        let mut queued = Vec::new();
        for d in earlier {
            queued.push((crate::schema::load_crd(d.crd_key)?, d.values.clone()));
        }
        let current = &current[0];
        self.select_crd(current.crd_key)?;
        self.staged.extend(queued);
        self.values = current.values.clone();
        self.source_path = Some(path.display().to_string());
        self.expand_set_branches();
        self.rebuild_rows();
        self.tree_state.select(Some(0));
        if docs.len() > 1 {
            self.say(format!(
                "loaded {} documents from the file — s switches between them",
                docs.len()
            ));
        }
        Ok(())
    }

    /// Expands objects (and arrays) that contain at least one set value, so an
    /// imported manifest is immediately visible in the tree.
    fn expand_set_branches(&mut self) {
        let Some(crd) = self.crd.as_ref() else { return };
        let mut expanded = std::mem::take(&mut self.expanded);
        for c in crd.root.kind.object_children().unwrap_or(&[]) {
            let mut path = vec![Seg::Key(c.name.clone())];
            expand_rec(c, &mut path, &self.values, &mut expanded);
        }
        self.expanded = expanded;
    }

    pub fn selected(&self) -> Option<&Row> {
        let sel = self.tree_state.selected().unwrap_or(0);
        self.rows.get(sel)
    }

    // ------------------------------------------------------------------
    // tree building

    pub fn rebuild_rows(&mut self) {
        let Some(crd) = self.crd.as_ref() else {
            self.rows.clear();
            return;
        };
        let mut rows = Vec::new();
        let expanded = self.expanded.clone();
        let children = crd.root.kind.object_children().unwrap_or(&[]);
        for c in children {
            let mut path = vec![Seg::Key(c.name.clone())];
            walk(c, &mut path, 1, true, &self.values, &expanded, &mut rows);
        }
        self.rows = rows;
        let sel = self
            .tree_state
            .selected()
            .unwrap_or(0)
            .min(self.rows.len().saturating_sub(1));
        self.tree_state.select(Some(sel));
        // keep the live YAML render in sync with every edit
        self.render_text = self.render_all();
    }

    /// Every open document, in emit order: the queued ones first, then the
    /// document currently being edited.
    pub fn all_docs(&self) -> Vec<(&crate::schema::Crd, &J)> {
        let mut docs: Vec<(&crate::schema::Crd, &J)> =
            self.staged.iter().map(|(c, v)| (c, v)).collect();
        if let Some(crd) = &self.crd {
            docs.push((crd, &self.values));
        }
        docs
    }

    /// Live multi-document YAML preview — exactly what the generate screen
    /// will write, with comments off for a clean look.
    fn render_all(&self) -> String {
        let (text, _) = emit::render_docs(&self.all_docs(), false);
        text
    }
}

/// Free-function twin of [`App::expand_set_branches`]'s walk (avoids split
/// borrows on App): expands every object/array branch that holds data.
fn expand_rec(dir: &Directive, path: &mut Vec<Seg>, values: &J, expanded: &mut HashSet<String>) {
    let Some(v) = value_at(values, path) else {
        return;
    };
    let has_data = v.as_object().map(|o| !o.is_empty()).unwrap_or(false)
        || v.as_array().map(|a| !a.is_empty()).unwrap_or(false);
    if !has_data {
        return;
    }
    expanded.insert(path_str(path));
    match &dir.kind {
        FieldKind::Object { children } => {
            for c in children {
                path.push(Seg::Key(c.name.clone()));
                expand_rec(c, path, values, expanded);
                path.pop();
            }
        }
        FieldKind::Array { item, .. } => {
            if let Some(children) = item.object_children() {
                let n = v.as_array().map(|a| a.len()).unwrap_or(0);
                for i in 0..n {
                    for c in children {
                        path.push(Seg::Idx(i));
                        path.push(Seg::Key(c.name.clone()));
                        expand_rec(c, path, values, expanded);
                        path.pop();
                        path.pop();
                    }
                }
            }
        }
        _ => {}
    }
}

/// Depth-first walk of the schema (only through expanded branches), emitting
/// one Row per visible directive. Array items of entered arrays appear as
/// `name[i]` rows followed by an "+ add" row.
fn walk(
    dir: &Directive,
    path: &mut Vec<Seg>,
    depth: usize,
    parent_active: bool,
    values: &J,
    expanded: &HashSet<String>,
    rows: &mut Vec<Row>,
) {
    let v = value_at(values, path);
    let is_null = v.map(|v| v.is_null()).unwrap_or(true);
    let branch_active = v
        .and_then(J::as_object)
        .map(|o| !o.is_empty())
        .unwrap_or(false);

    let expandable = match &dir.kind {
        FieldKind::Object { .. } => true,
        FieldKind::Array { item, .. } => item.object_children().is_some(),
        _ => false,
    };
    // Suppress the required marker on expandable branches: an empty `spec` is
    // flagged by the generate-time validation instead of a constant red `!`.
    // Fields with a documented default are filled by the API server — no
    // marker for those either.
    let required_missing =
        dir.required && !expandable && dir.default.is_none() && is_null && parent_active;

    rows.push(Row {
        path: path.clone(),
        depth,
        label: dir.name.clone(),
        is_add: false,
        expandable,
        expanded: expandable && expanded.contains(&path_str(path)),
        value_preview: preview_of(v),
        required_missing,
    });

    let Some(expanded_now) = rows.last().map(|r| r.expanded) else {
        return;
    };
    if !expanded_now {
        return;
    }

    match &dir.kind {
        FieldKind::Object { children } => {
            for c in children {
                path.push(Seg::Key(c.name.clone()));
                walk(c, path, depth + 1, branch_active, values, expanded, rows);
                path.pop();
            }
        }
        FieldKind::Array {
            item,
            item_description,
        } => {
            let n = v.and_then(J::as_array).map(|a| a.len()).unwrap_or(0);
            if item.object_children().is_some() {
                for i in 0..n {
                    let item_dir = Directive {
                        name: format!("{}[{i}]", dir.name),
                        description: item_description.clone(),
                        kind: (**item).clone(),
                        default: None,
                        required: false,
                    };
                    path.push(Seg::Idx(i));
                    walk(&item_dir, path, depth + 1, true, values, expanded, rows);
                    path.pop();
                }
                rows.push(Row {
                    path: path.clone(),
                    depth: depth + 1,
                    label: dir.name.clone(),
                    is_add: true,
                    expandable: false,
                    expanded: false,
                    value_preview: None,
                    required_missing: false,
                });
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------
// value access

/// DFS helper for [`App::schema_search`]: walks the directive tree
/// collecting the first path whose string form contains the query.
fn schema_search_rec(
    dir: &Directive,
    path: &mut Vec<Seg>,
    values: &J,
    norm: &str,
    hit: &mut Option<Vec<Seg>>,
) {
    if hit.is_some() {
        return;
    }
    if path_str(path).to_lowercase().contains(norm) {
        *hit = Some(path.clone());
        return;
    }
    match &dir.kind {
        FieldKind::Object { children } => {
            for c in children {
                path.push(Seg::Key(c.name.clone()));
                schema_search_rec(c, path, values, norm, hit);
                path.pop();
                if hit.is_some() {
                    return;
                }
            }
        }
        FieldKind::Array { item, .. } if item.object_children().is_some() => {
            let n = value_at(values, path)
                .and_then(J::as_array)
                .map(|a| a.len())
                .unwrap_or(0)
                .max(1); // one candidate item even when the array is empty
            for i in 0..n {
                path.push(Seg::Idx(i));
                if let FieldKind::Object { children } = &**item {
                    for c in children {
                        path.push(Seg::Key(c.name.clone()));
                        schema_search_rec(c, path, values, norm, hit);
                        path.pop();
                        if hit.is_some() {
                            break;
                        }
                    }
                }
                path.pop();
                if hit.is_some() {
                    return;
                }
            }
        }
        _ => {}
    }
}

pub fn value_at<'a>(root: &'a J, path: &[Seg]) -> Option<&'a J> {
    let mut cur = root;
    for seg in path {
        match seg {
            Seg::Key(k) => cur = cur.as_object()?.get(k)?,
            Seg::Idx(i) => cur = cur.as_array()?.get(*i)?,
        }
    }
    Some(cur)
}

fn set_rec(cur: &mut J, path: &[Seg], v: J) {
    let Some((seg, rest)) = path.split_first() else {
        *cur = v;
        return;
    };
    match seg {
        Seg::Key(k) => {
            if !cur.is_object() {
                *cur = json!({});
            }
            let entry = cur
                .as_object_mut()
                .unwrap()
                .entry(k.clone())
                .or_insert_with(|| json!({}));
            if entry.is_null() {
                *entry = json!({});
            }
            set_rec(entry, rest, v);
        }
        Seg::Idx(i) => {
            let Some(a) = cur.as_array_mut() else { return };
            let Some(slot) = a.get_mut(*i) else { return };
            set_rec(slot, rest, v);
        }
    }
}

fn remove_rec(cur: &mut J, path: &[Seg]) {
    let Some((seg, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        match seg {
            Seg::Key(k) => {
                if let Some(o) = cur.as_object_mut() {
                    o.remove(k);
                }
            }
            Seg::Idx(i) => {
                if let Some(a) = cur.as_array_mut() {
                    a.remove(*i);
                }
            }
        }
        return;
    }
    match seg {
        Seg::Key(k) => {
            let Some(o) = cur.as_object_mut() else { return };
            let Some(next) = o.get_mut(k) else { return };
            remove_rec(next, rest);
        }
        Seg::Idx(i) => {
            let Some(a) = cur.as_array_mut() else { return };
            let Some(next) = a.get_mut(*i) else { return };
            remove_rec(next, rest);
        }
    }
}

impl App {
    pub fn set_value(&mut self, path: &[Seg], v: J) {
        set_rec(&mut self.values, path, v);
    }

    pub fn remove_value(&mut self, path: &[Seg]) {
        if path.is_empty() {
            return;
        }
        remove_rec(&mut self.values, path);
        self.prune();
    }

    pub fn push_array_item(&mut self, path: &[Seg]) {
        let mut cur = &mut self.values;
        for seg in path {
            match seg {
                Seg::Key(k) => {
                    if !cur.is_object() {
                        *cur = json!({});
                    }
                    let entry = cur
                        .as_object_mut()
                        .unwrap()
                        .entry(k.clone())
                        .or_insert_with(|| json!([]));
                    if entry.is_null() {
                        *entry = json!([]);
                    }
                    cur = entry;
                }
                Seg::Idx(i) => {
                    let Some(a) = cur.as_array_mut() else { return };
                    match a.get_mut(*i) {
                        Some(slot) => cur = slot,
                        None => return,
                    }
                }
            }
        }
        if !cur.is_array() {
            *cur = json!([]);
        }
        cur.as_array_mut().unwrap().push(json!({}));
    }

    /// Drops object entries and array items that became empty after a removal.
    fn prune(&mut self) {
        let Some(crd) = self.crd.as_ref() else { return };
        let values = &mut self.values;
        prune_dir(&crd.root, values);
    }
}

fn prune_dir(dir: &Directive, v: &mut J) {
    match &dir.kind {
        FieldKind::Object { children } => {
            let Some(obj) = v.as_object_mut() else { return };
            for c in children {
                if let Some(cv) = obj.get_mut(&c.name) {
                    prune_dir(c, cv);
                }
            }
            obj.retain(|_, cv| !(cv.as_object().map(|o| o.is_empty()).unwrap_or(false)));
        }
        FieldKind::Array { item, .. } => {
            let Some(arr) = v.as_array_mut() else { return };
            if let Some(children) = item.object_children() {
                for it in arr.iter_mut() {
                    if let Some(o) = it.as_object_mut() {
                        for c in children {
                            if let Some(cv) = o.get_mut(&c.name) {
                                prune_dir(c, cv);
                            }
                        }
                        o.retain(|_, cv| !(cv.as_object().map(|o| o.is_empty()).unwrap_or(false)));
                    }
                }
            }
            arr.retain(|it| !(it.as_object().map(|o| o.is_empty()).unwrap_or(false)));
        }
        _ => {}
    }
}

// ------------------------------------------------------------------
// previews

pub fn scalar_str(v: &J) -> Option<String> {
    match v {
        J::String(s) => Some(s.clone()),
        J::Number(n) => Some(n.to_string()),
        J::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn preview_of(v: Option<&J>) -> Option<String> {
    let v = v?;
    match v {
        J::Null => None,
        J::String(s) => Some(truncate(&s.replace('\n', " ⏎ "), 28)),
        J::Number(n) => Some(n.to_string()),
        J::Bool(b) => Some(b.to_string()),
        J::Object(o) => Some(format!("{{{}}}", o.len())),
        J::Array(a) => Some(format!("[{}]", a.len())),
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let cut: String = s.chars().take(n).collect();
        format!("{cut}…")
    }
}

// ------------------------------------------------------------------
// schema resolution

/// Immutable cursor into the schema, resolved by path. Also used by the doc
/// pane: `Idx` segments resolve to the array's item documentation.
pub struct DocCursor<'a> {
    pub name: String,
    pub description: String,
    pub kind: &'a FieldKind,
    pub default: Option<&'a str>,
    pub required: bool,
}

impl App {
    pub fn cursor_at(&self, path: &[Seg]) -> Option<DocCursor<'_>> {
        let crd = self.crd.as_ref()?;
        let mut cur = DocCursor {
            name: String::new(),
            description: crd.root.description.clone(),
            kind: &crd.root.kind,
            default: crd.root.default.as_deref(),
            required: crd.root.required,
        };
        for seg in path {
            match seg {
                Seg::Key(k) => {
                    let children = cur.kind.object_children()?;
                    let c = children.iter().find(|c| c.name == *k)?;
                    cur = DocCursor {
                        name: c.name.clone(),
                        description: c.description.clone(),
                        kind: &c.kind,
                        default: c.default.as_deref(),
                        required: c.required,
                    };
                }
                Seg::Idx(i) => {
                    let FieldKind::Array {
                        item,
                        item_description,
                    } = cur.kind
                    else {
                        return None;
                    };
                    cur = DocCursor {
                        name: format!("{}[{i}]", cur.name),
                        description: item_description.clone(),
                        kind: item,
                        default: None,
                        required: false,
                    };
                }
            }
        }
        Some(cur)
    }
}

// ------------------------------------------------------------------
// generate screen

impl App {
    pub fn open_generate(&mut self) {
        // every open document, queued ones first, joined with `---`
        let (preview, warnings) = emit::render_docs(&self.all_docs(), self.comments);
        let default = self.default_manifest_path();
        self.gen = Some(GenState {
            cursor: default.len(),
            path_input: default,
            warnings,
            preview,
            scroll: 0,
            error: None,
        });
        self.screen = Screen::Generate;
    }

    /// Default output path for the manifest: the imported file when editing
    /// one, a shared file when documents are queued, otherwise
    /// `<name>.yaml` or `<kind>.yaml`. Also the prefill for the kubectl
    /// builder's `apply -f`.
    pub fn default_manifest_path(&self) -> String {
        if let Some(sp) = &self.source_path {
            // editing an imported manifest: write back to it by default
            return sp.clone();
        }
        let name = value_at(
            &self.values,
            &[Seg::Key("metadata".into()), Seg::Key("name".into())],
        )
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
        let kind = self
            .crd
            .as_ref()
            .map(|c| c.kind.to_lowercase())
            .unwrap_or_default();
        if !self.staged.is_empty() {
            "manifest.yaml".to_string()
        } else if name.is_empty() {
            format!("{kind}.yaml")
        } else {
            format!("{name}.yaml")
        }
    }

    pub fn write_manifest(&mut self) {
        let Some(gen) = self.gen.as_mut() else { return };
        match std::fs::write(&gen.path_input, &gen.preview) {
            Ok(()) => {
                self.written = Some(gen.path_input.clone());
                self.screen = Screen::Done;
            }
            Err(e) => gen.error = Some(format!("{e}")),
        }
    }
}

// ------------------------------------------------------------------
// modal openers

/// Decision produced while the schema is borrowed; applied after.
enum Action {
    Expand,
    Modal(Modal),
}

impl App {
    /// Opens the right editor for a (non-add) row.
    pub fn open_editor_for(&mut self, path: &[Seg]) {
        let action = self.build_action(path);
        match action {
            Action::Expand => self.toggle_expand(path),
            Action::Modal(mut modal) => {
                if let Modal::Text(ref mut m) = modal {
                    m.cursor = m.input.chars().count();
                }
                self.modal = modal;
            }
        }
    }

    fn build_action(&self, path: &[Seg]) -> Action {
        let Some(cursor) = self.cursor_at(path) else {
            return Action::Modal(Modal::None);
        };
        let title = path_str(path);
        let desc: Vec<String> = emit::wrap(&cursor.description, 64);
        let current = value_at(&self.values, path);
        let default_hint = cursor.default.map(|d| format!("default: {d}"));
        // CEL fields of the admission-policy kinds get a dedicated editor
        // mode: syntax highlighting, evaluation-context help and snippets.
        let is_cel = matches!(
            self.crd.as_ref().map(|c| c.kind.as_str()),
            Some("ValidatingAdmissionPolicy") | Some("MutatingAdmissionPolicy")
        ) && matches!(cursor.name.as_str(), "expression" | "messageExpression");
        let text = |info: String, edit: EditKind| {
            let input = prefill(current, cursor.default);
            let multiline = input.contains('\n');
            Modal::Text(TextModal {
                title: title.clone(),
                desc: desc.clone(),
                info,
                input,
                cursor: 0,
                edit,
                path: path.to_vec(),
                error: None,
                cel: is_cel,
                snippet: 0,
                multiline,
            })
        };

        match cursor.kind {
            FieldKind::Object { .. } => Action::Expand,
            FieldKind::Array { item, .. } if item.object_children().is_some() => Action::Expand,
            FieldKind::Boolean => {
                let mut selected = 0;
                if let Some(J::Bool(false)) = current {
                    selected = 1;
                }
                Action::Modal(Modal::Enum(EnumModal {
                    title,
                    desc,
                    info: req_info(cursor.required, "boolean"),
                    values: vec!["true".into(), "false".into()],
                    selected,
                    bool_mode: true,
                    path: path.to_vec(),
                }))
            }
            FieldKind::Enum { values } => {
                let cur = current.and_then(|v| v.as_str()).map(str::to_string);
                let selected = cur
                    .as_ref()
                    .and_then(|c| values.iter().position(|v| v == c))
                    .unwrap_or(0);
                let mut info = req_info(cursor.required, "string (enum)");
                if let Some(d) = &default_hint {
                    info = format!("{info} · {d}");
                }
                Action::Modal(Modal::Enum(EnumModal {
                    title,
                    desc,
                    info,
                    values: values.clone(),
                    selected,
                    bool_mode: false,
                    path: path.to_vec(),
                }))
            }
            FieldKind::Str { pattern } => Action::Modal(text(
                info_line(&default_hint, pattern.as_deref(), "string", cursor.required),
                EditKind::Text {
                    pattern: pattern.clone(),
                },
            )),
            FieldKind::Integer => Action::Modal(text(
                info_line(&default_hint, None, "integer", cursor.required),
                EditKind::Int,
            )),
            FieldKind::Number => Action::Modal(text(
                info_line(&default_hint, None, "number", cursor.required),
                EditKind::Number,
            )),
            FieldKind::Quantity => Action::Modal(text(
                info_line(
                    &default_hint,
                    None,
                    "integer or quantity string (e.g. 10Gi)",
                    cursor.required,
                ),
                EditKind::Quantity,
            )),
            FieldKind::FreeForm => Action::Modal(Modal::Text(TextModal {
                title,
                desc,
                info: "free-form: enter inline YAML, e.g. {key: value}".into(),
                input: match current {
                    None => String::new(),
                    Some(v) => serde_yaml::to_string(v)
                        .unwrap_or_default()
                        .trim_end()
                        .to_string(),
                },
                cursor: 0,
                edit: EditKind::FreeForm,
                path: path.to_vec(),
                error: None,
                cel: false,
                snippet: 0,
                multiline: false,
            })),
            FieldKind::Map { value } => {
                let items = current
                    .and_then(J::as_object)
                    .map(|o| {
                        o.iter()
                            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                Action::Modal(Modal::List(ListModal {
                    title,
                    desc,
                    info: req_info(
                        cursor.required,
                        &format!("map of {} values", value.type_name()),
                    ),
                    kv: true,
                    items,
                    selected: 0,
                    path: path.to_vec(),
                    input: String::new(),
                    cursor: 0,
                    stage: ListStage::Idle,
                    item: EditKind::Text { pattern: None },
                    multiline: false,
                }))
            }
            FieldKind::Array { item, .. } => {
                let item_edit = match **item {
                    FieldKind::Integer => EditKind::Int,
                    FieldKind::Number => EditKind::Number,
                    _ => EditKind::Text { pattern: None },
                };
                let items = current
                    .and_then(J::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|v| (String::new(), scalar_str(v).unwrap_or_default()))
                            .collect()
                    })
                    .unwrap_or_default();
                Action::Modal(Modal::List(ListModal {
                    title,
                    desc,
                    info: req_info(
                        cursor.required,
                        &format!("list of {} items", item.type_name()),
                    ),
                    kv: false,
                    items,
                    selected: 0,
                    path: path.to_vec(),
                    input: String::new(),
                    cursor: 0,
                    stage: ListStage::Idle,
                    item: item_edit,
                    multiline: false,
                }))
            }
        }
    }
}

fn info_line(default: &Option<String>, pattern: Option<&str>, ty: &str, required: bool) -> String {
    let mut parts = vec![format!("type: {ty}")];
    if let Some(d) = default {
        parts.push(format!("default: {d}"));
    }
    if let Some(p) = pattern {
        parts.push(format!("pattern: {p}"));
    }
    parts.push(required_flag(required));
    parts.join(" · ")
}

/// "required" / "optional" suffix used in modal info lines.
fn required_flag(required: bool) -> String {
    if required {
        "required".into()
    } else {
        "optional".into()
    }
}

fn req_info(required: bool, base: &str) -> String {
    format!("{base} · {}", required_flag(required))
}

fn prefill(current: Option<&J>, default: Option<&str>) -> String {
    if let Some(v) = current {
        if let Some(s) = scalar_str(v) {
            return s;
        }
    }
    default.unwrap_or("").to_string()
}

// ------------------------------------------------------------------
// key handling

impl App {
    /// Sets the transient footer message. It replaces the key-hint line,
    /// expires on its own after [`MESSAGE_LIFETIME`], and any key press
    /// clears it — the hint never stays hidden.
    pub fn say(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
        self.message_until = Some(std::time::Instant::now() + MESSAGE_LIFETIME);
    }

    /// Drops an expired message (called from the run loop each tick).
    pub fn expire_message(&mut self) {
        if let Some(t) = self.message_until {
            if std::time::Instant::now() >= t {
                self.message = None;
                self.message_until = None;
            }
        }
    }

    /// Toggles the layout between filling the whole terminal and the compact
    /// centered windows (menu pages and the kubectl wizard). The macOS
    /// window itself is the terminal's to control — this key decides what
    /// the app does with whatever size it is given.
    pub fn toggle_wide(&mut self) {
        self.wide = !self.wide;
        self.say(if self.wide {
            "layout: full terminal — screens span the whole window (f: centered)"
        } else {
            "layout: centered — compact boxes (f: full terminal)"
        });
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        // any key dismisses the footer message so the key-hint line returns;
        // handlers that produce new feedback set a fresh one afterwards
        self.message = None;
        self.message_until = None;
        match self.screen {
            Screen::Menu => self.menu_key(key.code),
            Screen::Browser => {
                if !matches!(self.modal, Modal::None) {
                    self.modal_key(key);
                } else {
                    self.browser_key(key.code);
                }
            }
            Screen::Generate => self.generate_key(key.code),
            Screen::Done => self.done_key(key.code),
            Screen::Kubectl => self.kubectl_key(key.code),
        }
    }

    fn menu_key(&mut self, code: KeyCode) {
        if self.docs_sel.is_some() {
            self.docs_key(code);
            return;
        }
        if self.menu_search.is_some() {
            self.menu_search_key(code);
            return;
        }
        let n = self.menu_entries().len().max(1);
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => {
                if self.menu_section.is_some() {
                    self.menu_section = None;
                    self.menu_sel = 0;
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Up => self.menu_sel = (self.menu_sel + n - 1) % n,
            KeyCode::Down => self.menu_sel = (self.menu_sel + 1) % n,
            KeyCode::Char('/') => self.menu_search = Some(String::new()),
            KeyCode::Char('s') => self.open_docs_picker(),
            KeyCode::Char('f') => self.toggle_wide(),
            KeyCode::Enter => match self.menu_entries().into_iter().nth(self.menu_sel) {
                Some(MenuEntry::Section(s)) => {
                    self.menu_section = Some(s);
                    self.menu_sel = 0;
                }
                Some(MenuEntry::Kind(i)) => {
                    let key = crate::schema::BUNDLED[i].key;
                    if let Err(e) = self.select_crd(key) {
                        self.say(e.to_string());
                    }
                }
                Some(MenuEntry::Kubectl) => self.open_kubectl(),
                None => {}
            },
            _ => {}
        }
    }

    /// Menu-page search: typing filters the visible entries (globally from
    /// the section list, within the section otherwise); Enter opens the
    /// selected kind, Esc closes the search.
    fn menu_search_key(&mut self, code: KeyCode) {
        let Some(mut q) = self.menu_search.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.menu_search = None;
                self.menu_sel = 0;
            }
            KeyCode::Backspace => {
                q.pop();
                self.menu_search = Some(q);
                self.menu_sel = 0;
            }
            KeyCode::Char(c) => {
                q.push(c);
                self.menu_search = Some(q);
                self.menu_sel = 0;
            }
            KeyCode::Up | KeyCode::Down => {
                let n = self.menu_entries().len().max(1);
                self.menu_sel = if code == KeyCode::Up {
                    (self.menu_sel + n - 1) % n
                } else {
                    (self.menu_sel + 1) % n
                };
            }
            KeyCode::Enter => {
                if q.is_empty() {
                    self.menu_search = None;
                    return;
                }
                // compute the selection while the filter is still active
                let entry = self.menu_entries().into_iter().nth(self.menu_sel);
                self.menu_search = None;
                match entry {
                    Some(MenuEntry::Kind(i)) => {
                        let key = crate::schema::BUNDLED[i].key;
                        if let Err(e) = self.select_crd(key) {
                            self.say(e.to_string());
                        }
                    }
                    Some(MenuEntry::Kubectl) => self.open_kubectl(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The rows selectable on the current menu page: sections at the top
    /// level, the section's kinds one level down; a search query replaces
    /// the list with matching kinds (all sections from the top page, just
    /// this section inside one). The kubectl command builder rides along at
    /// the top level and in searches for "kubectl" / "command". Exact label
    /// matches rank first, so "certificate" opens Certificate rather than a
    /// kind that merely mentions certificates in its description.
    pub fn menu_entries(&self) -> Vec<MenuEntry> {
        let q = self
            .menu_search
            .as_deref()
            .map(str::to_lowercase)
            .filter(|q| !q.is_empty());
        let matches = |i: usize| {
            let b = &crate::schema::BUNDLED[i];
            q.as_deref().is_none_or(|q| {
                b.label.to_lowercase().contains(q)
                    || b.blurb.to_lowercase().contains(q)
                    || b.api_version.contains(q)
            })
        };
        // the builder rides on the unfiltered top page and in searches that
        // name it ("kubectl", "command", "builder"…), never on the plain
        // kind list of one section
        let kubectl_entry = |entries: &mut Vec<MenuEntry>, on_unfiltered: bool| {
            let hit = match q.as_deref() {
                None => on_unfiltered,
                Some(q) => {
                    q.is_empty()
                        || "kubectl command builder".contains(q)
                        || "interactively assemble kubectl commands".contains(q)
                }
            };
            if hit {
                entries.push(MenuEntry::Kubectl);
            }
        };
        // rank exact label matches ahead of substring ones, keeping the
        // registry order inside each group
        let exact_first = |mut ids: Vec<usize>| {
            if let Some(q) = q.as_deref() {
                ids.sort_by_key(|&i| (crate::schema::BUNDLED[i].label.to_lowercase() != q, i));
            }
            ids.into_iter().map(MenuEntry::Kind).collect()
        };
        match self.menu_section {
            None => match q {
                None => {
                    // the builder leads the top page: it would sit below
                    // the fold after nine sections of three-line rows
                    let mut entries: Vec<MenuEntry> = vec![MenuEntry::Kubectl];
                    entries.extend((0..crate::schema::sections().len()).map(MenuEntry::Section));
                    entries
                }
                Some(_) => {
                    let mut entries = exact_first(
                        (0..crate::schema::BUNDLED.len())
                            .filter(|&i| matches(i))
                            .collect(),
                    );
                    kubectl_entry(&mut entries, false);
                    entries
                }
            },
            Some(s) => {
                let mut entries = crate::schema::sections()
                    .get(s)
                    .map(|(_, items)| {
                        exact_first(items.iter().copied().filter(|&i| matches(i)).collect())
                    })
                    .unwrap_or_default();
                kubectl_entry(&mut entries, false);
                entries
            }
        }
    }

    fn browser_key(&mut self, code: KeyCode) {
        // the document picker is open: arrows and Enter switch documents
        if self.docs_sel.is_some() {
            self.docs_key(code);
            return;
        }
        // search input is active: keys edit/jump instead of navigating
        if self.search.is_some() {
            self.search_key(code);
            return;
        }
        // the live render pane has focus: arrows scroll it, Tab/Esc go back
        if self.render_focus {
            self.render_focus_key(code);
            return;
        }
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('g') => self.open_generate(),
            KeyCode::Up => self.move_sel(-1),
            KeyCode::Down => self.move_sel(1),
            KeyCode::Left => self.collapse_current(),
            KeyCode::Right | KeyCode::Enter => self.activate_selected(),
            KeyCode::Char('x') => self.clear_selected(),
            KeyCode::Char('d') => self.delete_selected_item(),
            KeyCode::Char('o') => self.stage_current(),
            KeyCode::Char('s') => self.open_docs_picker(),
            KeyCode::Char('f') => self.toggle_wide(),
            KeyCode::Char('/') => {
                self.message = None;
                self.search = Some((String::new(), 0));
            }
            KeyCode::Char('n') => {
                if let Some(q) = self.last_query.clone() {
                    self.jump_to_match(&q);
                }
            }
            KeyCode::Char('c') => {
                self.comments = !self.comments;
                self.say(if self.comments {
                    "documentation comments: ON (included in the generated manifest)"
                } else {
                    "documentation comments: OFF (clean manifest)"
                });
            }
            KeyCode::Char('v') => {
                self.doc_mode = self.doc_mode.next();
                self.render_focus = false;
                self.say(match self.doc_mode {
                    DocMode::Help => "view: documentation pane",
                    DocMode::Render => {
                        "view: live YAML render of every open document (Tab scrolls)"
                    }
                    DocMode::Hover => "view: help floats next to the selected option",
                    DocMode::Hidden => "view: documentation hidden",
                });
            }
            KeyCode::Tab if self.doc_mode == DocMode::Render => self.render_focus = true,
            KeyCode::PageUp => self.doc_scroll = self.doc_scroll.saturating_sub(10),
            KeyCode::PageDown => self.doc_scroll = self.doc_scroll.saturating_add(10),
            _ => {}
        }
    }

    /// Keys while the YAML render pane is focused.
    fn render_focus_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('g') => self.open_generate(),
            KeyCode::Char('f') => self.toggle_wide(),
            KeyCode::Tab | KeyCode::Esc => self.render_focus = false,
            KeyCode::Up => self.render_scroll = self.render_scroll.saturating_sub(1),
            KeyCode::Down => self.render_scroll = self.render_scroll.saturating_add(1),
            KeyCode::PageUp => self.render_scroll = self.render_scroll.saturating_sub(10),
            KeyCode::PageDown => self.render_scroll = self.render_scroll.saturating_add(10),
            _ => {}
        }
    }

    /// Queues the current document and returns to the kind menu to start
    /// another one; generate then writes every queued document, in order,
    /// into one `---`-separated file.
    fn stage_current(&mut self) {
        let has_values = self
            .values
            .as_object()
            .map(|o| !o.is_empty())
            .unwrap_or(false);
        if let (Some(crd), true) = (self.crd.take(), has_values) {
            self.staged.push((crd, std::mem::take(&mut self.values)));
        } else {
            self.values = json!({});
        }
        self.screen = Screen::Menu;
        self.menu_section = None;
        self.menu_sel = 0;
        self.menu_search = None;
        self.modal = Modal::None;
        self.search = None;
        self.render_focus = false;
        self.docs_sel = None;
        self.rebuild_rows();
    }

    // ------------------------------------------------------------------
    // open-document picker (s)

    /// Opens the switcher when more than one document is open.
    fn open_docs_picker(&mut self) {
        if self.staged.is_empty() {
            self.say(if self.screen == Screen::Menu {
                "no queued documents yet — open a kind, then press o to add another"
            } else {
                "only one document open — press o to queue it and start another"
            });
            return;
        }
        self.docs_sel = Some(0);
        self.message = None;
    }

    /// Number of entries the picker lists (queued docs plus the current one
    /// while a document is being edited).
    pub fn docs_count(&self) -> usize {
        self.staged.len() + usize::from(self.crd.is_some())
    }

    /// Keys while the picker overlay is open.
    fn docs_key(&mut self, code: KeyCode) {
        let n = self.docs_count().max(1);
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => self.docs_sel = None,
            KeyCode::Up => {
                if let Some(sel) = &mut self.docs_sel {
                    *sel = (*sel + n - 1) % n;
                }
            }
            KeyCode::Down => {
                if let Some(sel) = &mut self.docs_sel {
                    *sel = (*sel + 1) % n;
                }
            }
            KeyCode::Enter => self.switch_doc(),
            _ => {}
        }
    }

    /// Makes the picked document the one being edited. In the browser the
    /// previously-current document takes its slot in the queue, so the
    /// documents keep their output order; at the menu (no current document)
    /// the picked one simply becomes current and will emit last.
    fn switch_doc(&mut self) {
        let Some(idx) = self.docs_sel else { return };
        let at_menu = self.screen == Screen::Menu;
        if idx >= self.staged.len() {
            // the current document itself — just close
            self.docs_sel = None;
            return;
        }
        let (crd, values) = self.staged.remove(idx);
        if !at_menu {
            // swap: the document being edited takes the picked one's slot
            let has_values = self
                .values
                .as_object()
                .map(|o| !o.is_empty())
                .unwrap_or(false);
            if let (Some(cur), true) = (self.crd.take(), has_values) {
                self.staged
                    .insert(idx, (cur, std::mem::take(&mut self.values)));
            }
        }
        self.crd = Some(crd);
        self.values = values;
        self.screen = Screen::Browser;
        self.modal = Modal::None;
        self.search = None;
        self.doc_scroll = 0;
        self.render_focus = false;
        self.render_scroll = 0;
        self.docs_sel = None;
        self.expanded = HashSet::from([String::new()]);
        self.expand_set_branches();
        self.rebuild_rows();
        self.tree_state.select(Some(0));
        let name = self
            .values
            .get("metadata")
            .and_then(|m| m.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("(unnamed)");
        self.say(format!(
            "editing {} '{}' — {} documents open",
            self.crd.as_ref().map(|c| c.kind.as_str()).unwrap_or("?"),
            name,
            self.docs_count()
        ));
    }

    // ------------------------------------------------------------------
    // search

    fn search_key(&mut self, code: KeyCode) {
        let Some((query, cursor)) = self.search.as_mut() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.search = None;
            }
            KeyCode::Enter => {
                let q = query.clone();
                self.last_query = Some(q.clone());
                self.jump_to_match(&q);
            }
            KeyCode::Backspace => {
                if *cursor > 0 {
                    *cursor -= 1;
                    query.remove(*cursor);
                }
            }
            KeyCode::Delete => {
                if *cursor < query.len() {
                    query.remove(*cursor);
                }
            }
            KeyCode::Left => *cursor = cursor.saturating_sub(1),
            KeyCode::Right => {
                if *cursor < query.len() {
                    *cursor += 1;
                }
            }
            KeyCode::Home => *cursor = 0,
            KeyCode::End => *cursor = query.len(),
            KeyCode::Char(c) => {
                query.insert(*cursor, c);
                *cursor += 1;
            }
            _ => {}
        }
    }

    /// Selects the next row whose path contains the query (case-insensitive,
    /// `.spec.instances` and `instance` both work), expanding its ancestors so
    /// it becomes visible. Cycles around the end.
    fn jump_to_match(&mut self, query: &str) {
        let norm = query.trim_start_matches('.').trim().to_lowercase();
        if norm.is_empty() || self.rows.is_empty() {
            return;
        }
        let sel = self.tree_state.selected().unwrap_or(0);
        let n = self.rows.len();
        let mut hit = None;
        for k in 1..=n {
            let idx = (sel + k) % n;
            if path_str(&self.rows[idx].path)
                .to_lowercase()
                .contains(&norm)
            {
                hit = Some(self.rows[idx].path.clone());
                break;
            }
        }
        // nothing visible matches: the field may live under a collapsed
        // branch — search the whole schema tree instead
        let path = match hit {
            Some(p) => p,
            None => match self.schema_search(&norm) {
                Some(p) => p,
                None => {
                    self.say(format!("no match for '{norm}'"));
                    return;
                }
            },
        };
        // expand every ancestor so the row is rendered
        for i in 1..path.len() {
            let prefix = path_str(&path[..i]);
            self.expanded.insert(prefix);
        }
        let want = path_str(&path);
        self.rebuild_rows();
        if let Some(i) = self.rows.iter().position(|r| path_str(&r.path) == want) {
            self.tree_state.select(Some(i));
            self.doc_scroll = 0;
        } else {
            // a match inside a not-yet-created array item: land on the
            // closest existing ancestor instead
            for l in (1..path.len()).rev() {
                let anc = path_str(&path[..l]);
                if let Some(i) = self.rows.iter().position(|r| path_str(&r.path) == anc) {
                    self.tree_state.select(Some(i));
                    self.doc_scroll = 0;
                    break;
                }
            }
        }
        self.message = None;
    }

    /// Searches the full schema tree (independent of what is expanded),
    /// enumerating array items that exist in the values plus one candidate
    /// item for empty arrays of objects.
    fn schema_search(&self, norm: &str) -> Option<Vec<Seg>> {
        let crd = self.crd.as_ref()?;
        let mut hit = None;
        for c in crd.root.kind.object_children().unwrap_or(&[]) {
            let mut path = vec![Seg::Key(c.name.clone())];
            schema_search_rec(c, &mut path, &self.values, norm, &mut hit);
            if hit.is_some() {
                break;
            }
        }
        hit
    }

    fn move_sel(&mut self, d: i32) {
        let len = self.rows.len();
        if len == 0 {
            return;
        }
        let cur = self.tree_state.selected().unwrap_or(0) as i32;
        let next = (cur + d).clamp(0, len as i32 - 1) as usize;
        if next != cur as usize {
            self.doc_scroll = 0;
        }
        self.tree_state.select(Some(next));
    }

    fn activate_selected(&mut self) {
        let Some(row) = self.selected() else { return };
        let path = row.path.clone();
        if row.is_add {
            self.add_array_item_at(&path);
            return;
        }
        self.open_editor_for(&path);
    }

    fn add_array_item_at(&mut self, path: &[Seg]) {
        self.push_array_item(path);
        self.expanded.insert(path_str(path));
        self.rebuild_rows();
        let n = value_at(&self.values, path)
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        if n == 0 {
            return;
        }
        let mut want = path.to_vec();
        want.push(Seg::Idx(n - 1));
        let want = path_str(&want);
        if let Some(i) = self.rows.iter().position(|r| path_str(&r.path) == want) {
            self.tree_state.select(Some(i));
        }
    }

    fn collapse_current(&mut self) {
        let Some(row) = self.selected() else { return };
        let key = path_str(&row.path);
        if row.expanded {
            self.expanded.remove(&key);
            self.rebuild_rows();
        } else if row.path.len() > 1 {
            let parent = &row.path[..row.path.len() - 1];
            self.expanded.remove(&path_str(parent));
            self.rebuild_rows();
        }
    }

    fn clear_selected(&mut self) {
        let Some(row) = self.selected() else { return };
        if row.is_add {
            return;
        }
        let path = row.path.clone();
        if value_at(&self.values, &path).is_some() {
            self.remove_value(&path);
            self.rebuild_rows();
        }
    }

    fn delete_selected_item(&mut self) {
        let Some(row) = self.selected() else { return };
        if !matches!(row.path.last(), Some(Seg::Idx(_))) {
            return;
        }
        let path = row.path.clone();
        self.remove_value(&path);
        self.rebuild_rows();
    }

    fn toggle_expand(&mut self, path: &[Seg]) {
        let key = path_str(path);
        if self.expanded.contains(&key) {
            self.expanded.remove(&key);
        } else {
            self.expanded.insert(key);
        }
        self.rebuild_rows();
    }

    fn generate_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.screen = Screen::Browser;
                return;
            }
            KeyCode::Enter => {
                self.write_manifest();
                return;
            }
            // toggle documentation comments; the preview refreshes live —
            // from every open document, not just the current one
            KeyCode::Char('c') => {
                self.comments = !self.comments;
                let (preview, warnings) =
                    emit::render_docs(&self.all_docs(), self.comments);
                if let Some(gen) = self.gen.as_mut() {
                    gen.preview = preview;
                    gen.warnings = warnings;
                }
                return;
            }
            _ => {}
        }
        let Some(gen) = self.gen.as_mut() else { return };
        match code {
            KeyCode::Up => gen.scroll = gen.scroll.saturating_sub(1),
            KeyCode::Down => gen.scroll = gen.scroll.saturating_add(1),
            KeyCode::Backspace => {
                if gen.cursor > 0 {
                    gen.cursor -= 1;
                    gen.path_input.remove(gen.cursor);
                }
            }
            KeyCode::Delete => {
                if gen.cursor < gen.path_input.len() {
                    gen.path_input.remove(gen.cursor);
                }
            }
            KeyCode::Left => gen.cursor = gen.cursor.saturating_sub(1),
            KeyCode::Right => {
                if gen.cursor < gen.path_input.len() {
                    gen.cursor += 1;
                }
            }
            KeyCode::Home => gen.cursor = 0,
            KeyCode::End => gen.cursor = gen.path_input.len(),
            KeyCode::Char(c) => {
                gen.path_input.insert(gen.cursor, c);
                gen.cursor += 1;
            }
            _ => {}
        }
    }

    fn done_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('r') => self.screen = Screen::Browser,
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            _ => {}
        }
    }
}
