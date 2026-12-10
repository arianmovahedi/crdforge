//! Modal editors: single-field text input, enum picker, and list/map editor.

use crossterm::event::{KeyCode, KeyEvent};
use serde_json::{json, Map, Value as J};

use super::app::{scalar_str, App, Seg};

#[derive(Clone, Debug, Default)]
pub enum Modal {
    #[default]
    None,
    Text(TextModal),
    Enum(EnumModal),
    List(ListModal),
}

#[derive(Clone, Debug)]
pub struct TextModal {
    pub title: String,
    pub desc: Vec<String>,
    pub info: String,
    pub input: String,
    pub cursor: usize,
    pub edit: EditKind,
    pub path: Vec<Seg>,
    pub error: Option<String>,
    /// CEL expression editor mode (admission-policy expression fields)
    pub cel: bool,
    /// rotating snippet index for Tab-insert
    pub snippet: usize,
    /// block-text mode: the value may span several lines. Entered by typing
    /// `|` on an empty input (or editing a value that already has newlines);
    /// Enter adds a line, Tab saves.
    pub multiline: bool,
}

/// Snippets Tab cycles through in the CEL editor.
pub const CEL_SNIPPETS: &[&str] = &[
    "object.",
    "object.metadata.name",
    "object.metadata.namespace",
    "object.spec.",
    "has(object.spec.)",
    "oldObject.",
    "request.operation == 'CREATE'",
    "request.userInfo.username",
    "variables.",
    "params.",
    "size(object.spec.containers)",
    "object.spec.replicas >= 1",
];

#[derive(Clone, Debug, PartialEq)]
pub enum EditKind {
    Text { pattern: Option<String> },
    Int,
    Number,
    Quantity,
    FreeForm,
}

#[derive(Clone, Debug)]
pub struct EnumModal {
    pub title: String,
    pub desc: Vec<String>,
    pub info: String,
    pub values: Vec<String>,
    pub selected: usize,
    pub bool_mode: bool,
    pub path: Vec<Seg>,
}

#[derive(Clone, Debug)]
pub enum ListStage {
    Idle,
    AddKey,
    /// pending value for `String` (the map key); empty for plain lists
    AddValue(String),
    EditValue(usize),
}

#[derive(Clone, Debug)]
pub struct ListModal {
    pub title: String,
    pub desc: Vec<String>,
    pub info: String,
    pub kv: bool,
    pub items: Vec<(String, String)>,
    pub selected: usize,
    pub path: Vec<Seg>,
    pub input: String,
    pub cursor: usize,
    pub stage: ListStage,
    pub item: EditKind,
    /// block-text mode for the value being entered (`|` on an empty input):
    /// Enter adds a line, Tab saves. Mirrors TextModal::multiline.
    pub multiline: bool,
}

/// Byte offset of the `ci`-th char (clamped to the string length).
fn char_to_byte(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

/// Char index of the byte offset `bi` (clamped to the string length).
fn byte_to_char(s: &str, bi: usize) -> usize {
    s[..bi.min(s.len())].chars().count()
}

/// Moves a byte-index cursor up/down one line inside a multi-line input,
/// keeping the column when the target line is shorter.
///
/// The cursor handed in and out counts **chars** (as `split_cursor` in the
/// renderer does); the line arithmetic runs on bytes.
fn move_cursor_line(input: &str, cursor: usize, up: bool) -> usize {
    let c = char_to_byte(input, cursor);
    let before = &input[..c];
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = c - line_start;
    let line_end = input[line_start..]
        .find('\n')
        .map(|i| line_start + i)
        .unwrap_or(input.len());
    let target = if up {
        if line_start == 0 {
            return cursor;
        }
        let prev_end = line_start - 1;
        let prev_start = input[..prev_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
        (prev_start + col).min(prev_end)
    } else {
        if line_end == input.len() {
            return cursor;
        }
        let next_start = line_end + 1;
        let next_end = input[next_start..]
            .find('\n')
            .map(|i| next_start + i)
            .unwrap_or(input.len());
        (next_start + col).min(next_end)
    };
    byte_to_char(input, target)
}

/// Saves the (possibly multi-line) text-editor input as the field value.
/// Multi-line values skip pattern validation: block text is free-form.
fn commit_text(app: &mut App, m: &mut TextModal) -> bool {
    let input = m.input.trim_end().to_string();
    if m.multiline {
        if input.is_empty() {
            app.remove_value(&m.path);
        } else {
            app.set_value(&m.path, J::String(input));
        }
        return true;
    }
    match validate_input(&m.edit, &input) {
        Err(e) => {
            m.error = Some(e);
            false
        }
        Ok(None) => {
            app.remove_value(&m.path);
            true
        }
        Ok(Some(v)) => {
            app.set_value(&m.path, v);
            true
        }
    }
}

/// Validates the input for the given edit kind.
/// `Ok(None)` means "unset / remove the field".
pub fn validate_input(edit: &EditKind, s: &str) -> Result<Option<J>, String> {
    if s.is_empty() {
        return Ok(None);
    }
    match edit {
        EditKind::Text { pattern } => {
            if let Some(p) = pattern {
                if let Ok(re) = regex::Regex::new(p) {
                    if !re.is_match(s) {
                        return Err(format!("value does not match the documented pattern: {p}"));
                    }
                }
            }
            Ok(Some(J::String(s.to_string())))
        }
        EditKind::Int => s
            .parse::<i64>()
            .map(|n| Some(json!(n)))
            .map_err(|_| format!("'{s}' is not an integer")),
        EditKind::Number => s
            .parse::<f64>()
            .map(|n| Some(json!(n)))
            .map_err(|_| format!("'{s}' is not a number")),
        EditKind::Quantity => Ok(Some(J::String(s.to_string()))),
        EditKind::FreeForm => serde_yaml::from_str::<J>(s)
            .map(Some)
            .map_err(|e| format!("invalid YAML fragment: {e}")),
    }
}

impl App {
    pub fn modal_key(&mut self, key: KeyEvent) {
        let modal = std::mem::take(&mut self.modal);
        let (next, changed) = match modal {
            Modal::None => (Modal::None, false),
            Modal::Text(m) => self.text_key(m, key),
            Modal::Enum(m) => self.enum_key(m, key),
            Modal::List(m) => self.list_key(m, key),
        };
        self.modal = next;
        if changed {
            self.rebuild_rows();
        }
    }

    fn text_key(&mut self, mut m: TextModal, key: KeyEvent) -> (Modal, bool) {
        match key.code {
            KeyCode::Esc => (Modal::None, false),
            KeyCode::Enter if m.multiline => {
                m.input.insert(char_to_byte(&m.input, m.cursor), '\n');
                m.cursor += 1;
                (Modal::Text(m), false)
            }
            KeyCode::Enter => {
                if commit_text(self, &mut m) {
                    (Modal::None, true)
                } else {
                    (Modal::Text(m), false)
                }
            }
            // multi-line values are confirmed with Tab, not Enter
            KeyCode::Tab if !m.cel && m.multiline => {
                if commit_text(self, &mut m) {
                    (Modal::None, true)
                } else {
                    (Modal::Text(m), false)
                }
            }
            KeyCode::Up if m.multiline => {
                m.cursor = move_cursor_line(&m.input, m.cursor, true);
                (Modal::Text(m), false)
            }
            KeyCode::Down if m.multiline => {
                m.cursor = move_cursor_line(&m.input, m.cursor, false);
                (Modal::Text(m), false)
            }
            KeyCode::Backspace => {
                if m.cursor > 0 {
                    let end = char_to_byte(&m.input, m.cursor);
                    let start = char_to_byte(&m.input, m.cursor - 1);
                    m.input.drain(start..end);
                    m.cursor -= 1;
                }
                (Modal::Text(m), false)
            }
            KeyCode::Delete => {
                let start = char_to_byte(&m.input, m.cursor);
                let end = char_to_byte(&m.input, m.cursor + 1);
                if end > start {
                    m.input.drain(start..end);
                }
                (Modal::Text(m), false)
            }
            KeyCode::Left => {
                m.cursor = m.cursor.saturating_sub(1);
                (Modal::Text(m), false)
            }
            KeyCode::Right => {
                if m.cursor < m.input.len() {
                    m.cursor += 1;
                }
                (Modal::Text(m), false)
            }
            KeyCode::Home => {
                m.cursor = 0;
                (Modal::Text(m), false)
            }
            KeyCode::End => {
                m.cursor = m.input.chars().count();
                (Modal::Text(m), false)
            }
            KeyCode::Tab if m.cel => {
                let s = CEL_SNIPPETS[m.snippet % CEL_SNIPPETS.len()];
                m.snippet += 1;
                m.input.insert_str(char_to_byte(&m.input, m.cursor), s);
                m.cursor += s.chars().count();
                (Modal::Text(m), false)
            }
            // `|` on an empty input enters multi-line (block) mode
            KeyCode::Char('|')
                if !m.cel
                    && !m.multiline
                    && m.input.is_empty()
                    && matches!(
                        m.edit,
                        EditKind::Text { .. } | EditKind::Quantity | EditKind::FreeForm
                    ) =>
            {
                m.multiline = true;
                m.error = None;
                (Modal::Text(m), false)
            }
            KeyCode::Char(c) => {
                m.input.insert(char_to_byte(&m.input, m.cursor), c);
                m.cursor += 1;
                (Modal::Text(m), false)
            }
            _ => (Modal::Text(m), false),
        }
    }

    fn enum_key(&mut self, mut m: EnumModal, key: KeyEvent) -> (Modal, bool) {
        let n = m.values.len().max(1);
        match key.code {
            KeyCode::Esc => (Modal::None, false),
            KeyCode::Up => {
                m.selected = (m.selected + n - 1) % n;
                (Modal::Enum(m), false)
            }
            KeyCode::Down => {
                m.selected = (m.selected + 1) % n;
                (Modal::Enum(m), false)
            }
            KeyCode::Enter => {
                let v = m.values[m.selected].clone();
                let value = if m.bool_mode {
                    json!(v == "true")
                } else {
                    json!(v)
                };
                self.set_value(&m.path, value);
                (Modal::None, true)
            }
            _ => (Modal::Enum(m), false),
        }
    }

    fn list_key(&mut self, mut m: ListModal, key: KeyEvent) -> (Modal, bool) {
        match m.stage.clone() {
            ListStage::Idle => match key.code {
                KeyCode::Esc => {
                    self.commit_list(&m);
                    (Modal::None, true)
                }
                KeyCode::Up => {
                    let n = m.items.len().max(1);
                    m.selected = (m.selected + n - 1) % n;
                    (Modal::List(m), false)
                }
                KeyCode::Down => {
                    let n = m.items.len().max(1);
                    m.selected = (m.selected + 1) % n;
                    (Modal::List(m), false)
                }
                KeyCode::Char('a') => {
                    m.input.clear();
                    m.cursor = 0;
                    m.multiline = false;
                    m.stage = if m.kv {
                        ListStage::AddKey
                    } else {
                        ListStage::AddValue(String::new())
                    };
                    (Modal::List(m), false)
                }
                KeyCode::Char('e') => {
                    if !m.items.is_empty() {
                        let (_, v) = m.items[m.selected].clone();
                        m.multiline = v.contains('\n');
                        m.input = v;
                        m.cursor = m.input.chars().count();
                        m.stage = ListStage::EditValue(m.selected);
                    }
                    (Modal::List(m), false)
                }
                KeyCode::Char('d') => {
                    if !m.items.is_empty() {
                        m.items.remove(m.selected);
                        m.selected = m.selected.saturating_sub(1);
                    }
                    (Modal::List(m), false)
                }
                _ => (Modal::List(m), false),
            },
            stage => match key.code {
                KeyCode::Esc => {
                    m.stage = ListStage::Idle;
                    m.input.clear();
                    m.cursor = 0;
                    m.multiline = false;
                    (Modal::List(m), false)
                }
                // multi-line input: Enter starts a new line, Tab confirms
                KeyCode::Enter if m.multiline => {
                    m.input.insert(char_to_byte(&m.input, m.cursor), '\n');
                    m.cursor += 1;
                    (Modal::List(m), false)
                }
                KeyCode::Up if m.multiline => {
                    m.cursor = move_cursor_line(&m.input, m.cursor, true);
                    (Modal::List(m), false)
                }
                KeyCode::Down if m.multiline => {
                    m.cursor = move_cursor_line(&m.input, m.cursor, false);
                    (Modal::List(m), false)
                }
                KeyCode::Tab if m.multiline => {
                    let input = m.input.trim_end().to_string();
                    match stage {
                        ListStage::AddValue(key) => {
                            if !input.is_empty() {
                                m.items.push((key, input));
                                m.selected = m.items.len() - 1;
                            }
                        }
                        ListStage::EditValue(i) => {
                            if input.is_empty() {
                                m.items.remove(i);
                                m.selected = m.selected.saturating_sub(1);
                            } else {
                                m.items[i].1 = input;
                            }
                        }
                        ListStage::AddKey | ListStage::Idle => {}
                    }
                    m.stage = ListStage::Idle;
                    m.input.clear();
                    m.cursor = 0;
                    m.multiline = false;
                    (Modal::List(m), false)
                }
                // `|` on an empty value input enters multi-line (block) mode
                // (not for map keys — those are single-line identifiers)
                KeyCode::Char('|')
                    if !m.multiline
                        && m.input.is_empty()
                        && !matches!(stage, ListStage::AddKey) =>
                {
                    m.multiline = true;
                    (Modal::List(m), false)
                }
                KeyCode::Backspace => {
                    if m.cursor > 0 {
                        let end = char_to_byte(&m.input, m.cursor);
                        let start = char_to_byte(&m.input, m.cursor - 1);
                        m.input.drain(start..end);
                        m.cursor -= 1;
                    }
                    (Modal::List(m), false)
                }
                KeyCode::Left => {
                    m.cursor = m.cursor.saturating_sub(1);
                    (Modal::List(m), false)
                }
                KeyCode::Right => {
                    if m.cursor < m.input.len() {
                        m.cursor += 1;
                    }
                    (Modal::List(m), false)
                }
                KeyCode::Enter => {
                    let input = m.input.trim_end().to_string();
                    match stage {
                        ListStage::AddKey => {
                            m.stage = ListStage::AddValue(input);
                            m.input.clear();
                            m.cursor = 0;
                        }
                        ListStage::AddValue(key) => {
                            if let Ok(Some(v)) = validate_input(&m.item, &input) {
                                let scalar = scalar_str(&v).unwrap_or_else(|| input.clone());
                                if !scalar.is_empty() {
                                    m.items.push((key, scalar));
                                    m.selected = m.items.len() - 1;
                                }
                            }
                            m.stage = ListStage::Idle;
                            m.input.clear();
                            m.cursor = 0;
                        }
                        ListStage::EditValue(i) => {
                            if input.is_empty() {
                                m.items.remove(i);
                                m.selected = m.selected.saturating_sub(1);
                            } else if let Ok(Some(v)) = validate_input(&m.item, &input) {
                                let scalar = scalar_str(&v).unwrap_or(input);
                                m.items[i].1 = scalar;
                            }
                            m.stage = ListStage::Idle;
                            m.input.clear();
                            m.cursor = 0;
                        }
                        ListStage::Idle => unreachable!(),
                    }
                    (Modal::List(m), false)
                }
                KeyCode::Char(c) => {
                    m.input.insert(char_to_byte(&m.input, m.cursor), c);
                    m.cursor += 1;
                    (Modal::List(m), false)
                }
                _ => (Modal::List(m), false),
            },
        }
    }

    fn commit_list(&mut self, m: &ListModal) {
        if m.items.is_empty() {
            self.remove_value(&m.path);
            return;
        }
        if m.kv {
            let mut obj = Map::new();
            for (k, v) in &m.items {
                obj.insert(k.clone(), J::String(v.clone()));
            }
            self.set_value(&m.path, J::Object(obj));
        } else {
            let mut arr = Vec::new();
            for (_, s) in &m.items {
                if s.is_empty() {
                    continue;
                }
                match validate_input(&m.item, s) {
                    Ok(Some(v)) => arr.push(v),
                    _ => arr.push(J::String(s.clone())),
                }
            }
            if arr.is_empty() {
                self.remove_value(&m.path);
            } else {
                self.set_value(&m.path, J::Array(arr));
            }
        }
    }
}

/// What the list modal is currently waiting for.
pub fn stage_label(m: &ListModal) -> &'static str {
    match m.stage {
        ListStage::Idle => "",
        ListStage::AddKey => "enter new key",
        ListStage::AddValue(_) if m.kv => "enter value",
        ListStage::AddValue(_) => "enter new item",
        ListStage::EditValue(_) => "editing value — empty removes",
    }
}
