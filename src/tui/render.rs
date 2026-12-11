//! Rendering: sectioned drill-down menu, tree browser with the documentation
//! tooltip pane, generate screen, done screen, and modal overlays.

use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

use super::app::{path_str, DocMode, MenuEntry, Row, Screen};
use super::editors::{stage_label, ListStage, Modal};
use super::kubectl::{
    command_text, command_text_live, flags_for, kinds_for, pipeline, warnings, FlagKind,
    FlagValue, KubectlAction, KubectlStage, KubectlState, ACTIONS, CUSTOM_CHOICE,
    JSONPATH_CHEATSHEET, JSONPATH_CHOICE, JSONPATH_TEMPLATES,
};
use super::App;
use crate::schema::{section_of, sections, FieldKind, BUNDLED};

const HINT_BROWSER: &str =
    "↑↓ move · Enter edit · ← collapse · / search · x unset · d del · v view · o add doc · s docs · c comments · g gen · q quit";
const HINT_SEARCH: &str =
    "type to search (e.g. .spec.instances or instance) · Enter: next match · Esc: close";
const HINT_RENDER: &str =
    "↑↓/PgUp/PgDn scroll the render · Tab/Esc: back to the tree · g generate · q quit";

/// Variables a CEL expression in an admission policy can reference.
const CEL_VARS: &[(&str, &str)] = &[
    ("object", "the incoming object"),
    ("oldObject", "the existing object (on UPDATE/DELETE)"),
    (
        "request",
        "admission request attributes: operation, userInfo, name, namespace…",
    ),
    ("namespaceObject", "metadata of the object's namespace"),
    (
        "params",
        "the paramKind resource matched by matchConstraints",
    ),
    ("variables", "expressions declared in spec.variables"),
    ("authorizer", "authorization checks (matchConditions only)"),
];

/// One accent color per menu section, so each ecosystem keeps its identity
/// through the whole flow.
fn section_color(name: &str) -> Color {
    match name {
        "CloudNativePG" => Color::LightGreen,
        "HashiCorp Vault" => Color::LightMagenta,
        "Native Kubernetes" => Color::LightBlue,
        "ArgoCD" => Color::Yellow,
        "Kyverno" => Color::Magenta,
        "Gateway API" => Color::LightCyan,
        "Capsule (multi-tenant Kubernetes)" => Color::LightYellow,
        "KEDA (event-driven autoscaler)" => Color::LightRed,
        "cert-manager" => Color::LightGreen,
        "Prometheus Operator" => Color::Red,
        "Jaeger" => Color::Cyan,
        "Argo Rollouts" => Color::Indexed(172),
        "Velero" => Color::Blue,
        "Rook Ceph" => Color::Green,
        "Elastic (ECK)" => Color::Indexed(208),
        "Grafana Operator" => Color::Indexed(214),
        "Loki Operator" => Color::Indexed(179),
        "OpenTelemetry" => Color::Indexed(39),
        "Cilium" => Color::Indexed(84),
        _ => Color::White,
    }
}

fn rounded(title: impl Into<Line<'static>>) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .title(title)
}

fn rounded_styled(title: impl Into<Line<'static>>, color: Color) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .title(title)
}

pub fn draw(f: &mut Frame, app: &mut App) {
    match app.screen {
        Screen::Menu => {
            draw_menu(f, app);
            draw_docs_picker(f, app);
        }
        Screen::Browser => {
            draw_browser(f, app);
            draw_modal(f, app);
            draw_docs_picker(f, app);
        }
        Screen::Generate => draw_generate(f, app),
        Screen::Done => draw_done(f, app),
        Screen::Kubectl => draw_kubectl(f, app),
    }
}

// ------------------------------------------------------------------
// open-document picker (s) — overlay listing every queued document plus the
// one being edited, to switch between them.

fn draw_docs_picker(f: &mut Frame, app: &App) {
    let Some(sel) = app.docs_sel else { return };
    let docs = app.all_docs();
    let n = docs.len();
    if n == 0 {
        return;
    }
    let w = 56u16;
    let h = (n as u16 + 2).min(f.area().height.saturating_sub(2));
    let area = f.area();
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let r = Rect {
        x,
        y,
        width: w.min(area.width),
        height: h,
    };
    f.render_widget(Clear, r);

    let title = Line::from(Span::styled(
        format!(" open documents ({n}) — Enter: edit · Esc: close "),
        Style::new().bold(),
    ));
    let mut lines: Vec<Line> = Vec::new();
    for (i, (crd, values)) in docs.iter().enumerate() {
        let name = values
            .get("metadata")
            .and_then(|m| m.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("(unnamed)");
        let is_current = i + 1 == n && app.crd.is_some();
        let text = format!("{}. {:<22} {}", i + 1, crd.kind, name);
        let picked = i == sel;
        let mut spans = vec![
            Span::styled(
                if picked { "▶ " } else { "  " },
                Style::new().light_green().bold(),
            ),
            Span::styled(
                text,
                if is_current {
                    Style::new().yellow()
                } else {
                    Style::new().reset()
                },
            ),
        ];
        if is_current {
            spans.push(Span::styled(
                "  · editing",
                Style::new().dark_gray().italic(),
            ));
        }
        lines.push(Line::from(spans));
    }
    let list = Paragraph::new(lines).block(rounded_styled(title, Color::Rgb(40, 90, 160)));
    f.render_widget(list, r);
}

// ------------------------------------------------------------------
// menu — a two-level drill-down: pick an ecosystem, then a kind; `/` search
// jumps straight to a kind from any level.

fn draw_menu(f: &mut Frame, app: &App) {
    let area = f.area();
    let inner = shell(app.wide, area, 74, 78);
    f.render_widget(Clear, inner);

    let in_section = app.menu_section.is_some();
    let secs = sections();
    let queued = if app.staged.is_empty() {
        None
    } else {
        Some(format!("  · {} documents queued", app.staged.len() + 1))
    };
    let title = if let Some(s) = app.menu_section.and_then(|s| secs.get(s)) {
        let mut spans = vec![
            Span::styled(" crdforge ", Style::new().bold().cyan()),
            Span::raw("│ "),
            Span::styled(s.0, Style::new().bold().fg(section_color(s.0))),
        ];
        if let Some(q) = queued {
            spans.push(Span::styled(q, Style::new().fg(Color::LightYellow)));
        }
        Line::from(spans)
    } else {
        let mut spans = vec![Span::styled(
            " crdforge — choose an ecosystem ",
            Style::new().bold().cyan(),
        )];
        if let Some(q) = queued {
            spans.push(Span::styled(q, Style::new().fg(Color::LightYellow)));
        }
        Line::from(spans)
    };
    f.render_widget(rounded_styled(title, Color::Cyan), inner);

    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(inner);

    // search bar while typing (same look as the browser search)
    if let Some(q) = &app.menu_search {
        let (before, at, after) = split_cursor(q, q.chars().count());
        let search_line = Line::from(vec![
            Span::styled("/ ", Style::new().bold().cyan()),
            Span::raw(before),
            Span::styled(at, Style::new().reversed()),
            Span::raw(after),
        ]);
        f.render_widget(Paragraph::new(search_line), chunks[0]);
    }

    let mut items: Vec<ListItem> = Vec::new();
    let mut sel_row = 0;
    for (row, entry) in app.menu_entries().iter().enumerate() {
        match entry {
            MenuEntry::Section(s) => {
                if row == app.menu_sel {
                    sel_row = items.len();
                }
                let (name, kinds) = secs.get(*s).map(|(n, k)| (*n, k.len())).unwrap_or(("", 0));
                let color = section_color(name);
                items.push(ListItem::new(vec![
                    Line::from(vec![
                        Span::styled(name.to_string(), Style::new().bold().fg(color)),
                        Span::styled(format!("  ({kinds} kinds)"), Style::new().dark_gray()),
                    ]),
                    Line::from(Span::styled(
                        "  pick a resource managed by this ecosystem ↵",
                        Style::new().dark_gray(),
                    )),
                    Line::from(""),
                ]));
            }
            MenuEntry::Kind(i) => {
                if row == app.menu_sel {
                    sel_row = items.len();
                }
                let b = &BUNDLED[*i];
                let color = section_color(section_of(b));
                let section_tag = if app.menu_section.is_none() || app.menu_search.is_some() {
                    format!("  · {}", section_of(b))
                } else {
                    String::new()
                };
                items.push(ListItem::new(vec![
                    Line::from(vec![
                        Span::styled(b.label.to_string(), Style::new().bold().fg(color)),
                        Span::styled(format!("  {}", b.api_version), Style::new().dark_gray()),
                        Span::styled(section_tag, Style::new().dark_gray().italic()),
                    ]),
                    Line::from(Span::styled(
                        format!("  {}", b.blurb),
                        Style::new().dark_gray(),
                    )),
                    Line::from(""),
                ]));
            }
            MenuEntry::Kubectl => {
                if row == app.menu_sel {
                    sel_row = items.len();
                }
                items.push(ListItem::new(vec![
                    Line::from(vec![
                        Span::styled(
                            "kubectl command builder".to_string(),
                            Style::new().bold().light_cyan(),
                        ),
                    ]),
                    Line::from(Span::styled(
                        "  interactively assemble kubectl commands: action → kind → name →",
                        Style::new().dark_gray(),
                    )),
                    Line::from(Span::styled(
                        "  flags → command, with a JSONPath helper and one-key copy/run",
                        Style::new().dark_gray(),
                    )),
                    Line::from(""),
                ]));
            }
        }
    }
    if items.is_empty() {
        items.push(ListItem::new(Span::styled(
            "(no match)",
            Style::new().dark_gray(),
        )));
    }

    let list = List::new(items).highlight_style(Style::new().reversed());
    let mut state = ListState::default();
    state.select(Some(sel_row));
    f.render_stateful_widget(list, chunks[1], &mut state);

    let hint = if app.menu_search.is_some() {
        "type to filter · ↑↓ pick · Enter: open · Esc: close"
    } else if in_section {
        "↑↓ select · Enter confirm · Esc back · / search this section · q quit"
    } else {
        "↑↓ select · Enter open · / search all kinds · f layout · q quit"
    };
    // transient feedback (load errors, picker hints) outranks the hint line
    // and clears itself after a few seconds / the next key press
    let footer = match &app.message {
        Some(m) => Span::styled(format!(" {m}"), Style::new().fg(Color::Yellow)),
        None => Span::styled(hint, Style::new().dark_gray()),
    };
    f.render_widget(Paragraph::new(footer), chunks[2]);
}

// ------------------------------------------------------------------
// browser

fn draw_browser(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);

    // header (or the search bar while searching)
    if let Some((query, cursor)) = &app.search {
        let (before, at, after) = split_cursor(query, *cursor);
        let search_line = Line::from(vec![
            Span::styled("/ ", Style::new().bold().cyan()),
            Span::raw(before),
            Span::styled(at, Style::new().reversed()),
            Span::raw(after),
        ]);
        f.render_widget(Paragraph::new(search_line), rows[0]);
    } else {
        let (kind, api) = match &app.crd {
            Some(crd) => (crd.kind.clone(), crd.api_version.clone()),
            None => (String::new(), String::new()),
        };
        let mut header_spans = vec![
            Span::styled(" crdforge ", Style::new().bold().cyan()),
            Span::raw("│ "),
            Span::styled(kind, Style::new().bold()),
            Span::styled(format!(" · {api}"), Style::new().dark_gray()),
            Span::styled(
                if app.comments {
                    " · comments on"
                } else {
                    " · comments off"
                },
                Style::new().dark_gray(),
            ),
            Span::styled(
                format!(" · view: {}", app.doc_mode.label()),
                Style::new().dark_gray(),
            ),
        ];
        if !app.staged.is_empty() {
            header_spans.push(Span::styled(
                format!(" · {} docs", app.staged.len() + 1),
                Style::new().fg(Color::LightYellow),
            ));
        }
        let header = Paragraph::new(Line::from(header_spans));
        f.render_widget(header, rows[0]);
    }

    // layout by view mode: help/render split the screen, hover/off give the
    // tree the full width (help floats next to the selection in hover mode)
    let cols = match app.doc_mode {
        DocMode::Help => {
            Layout::horizontal([Constraint::Percentage(44), Constraint::Percentage(56)])
                .split(rows[1])
        }
        DocMode::Render => {
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[1])
        }
        DocMode::Hover | DocMode::Hidden => {
            Layout::horizontal([Constraint::Percentage(100)]).split(rows[1])
        }
    };

    // left: directive tree
    let items: Vec<ListItem> = app.rows.iter().map(tree_line).collect();
    let list = List::new(items)
        .block(rounded_styled(
            Line::from(Span::styled(
                " configuration ",
                Style::new().bold().fg(Color::Cyan),
            )),
            Color::Rgb(40, 80, 110),
        ))
        .highlight_style(Style::new().reversed())
        .highlight_symbol("▶ ");
    let mut state = app.tree_state.clone();
    f.render_stateful_widget(list, cols[0], &mut state);
    app.tree_state = state;

    // right side: documentation, live render, floating hover, or nothing
    match app.doc_mode {
        DocMode::Help => {
            let doc_title = app
                .selected()
                .map(|r| format!(" {} ", path_str(&r.path)))
                .unwrap_or_else(|| " documentation ".into());
            let doc_lines = doc_tooltip(app);
            let doc = Paragraph::new(doc_lines)
                .block(rounded_styled(doc_title, Color::Rgb(110, 40, 110)))
                .wrap(Wrap { trim: false })
                .scroll((app.doc_scroll, 0));
            f.render_widget(doc, cols[1]);
        }
        DocMode::Render => {
            let doc_count = app.staged.len() + usize::from(app.crd.is_some());
            let title = if app.render_focus {
                format!(" YAML render ({doc_count} docs) — Tab: back to tree ")
            } else {
                format!(" YAML render ({doc_count} docs) — Tab: scroll ")
            };
            let doc = Paragraph::new(app.render_text.as_str())
                .block(rounded_styled(title, Color::LightGreen))
                .wrap(Wrap { trim: false })
                .scroll((app.render_scroll, 0));
            f.render_widget(doc, cols[1]);
        }
        DocMode::Hover => draw_hover(f, app, cols[0]),
        DocMode::Hidden => {}
    }

    // footer
    let footer = if app.render_focus {
        Paragraph::new(Span::styled(HINT_RENDER, Style::new().dark_gray()))
    } else if let Some((_, _)) = &app.search {
        Paragraph::new(Span::styled(HINT_SEARCH, Style::new().dark_gray()))
    } else if let Some(m) = &app.message {
        Paragraph::new(Span::styled(format!(" {m}"), Style::new().yellow()))
    } else {
        Paragraph::new(Span::styled(HINT_BROWSER, Style::new().dark_gray()))
    };
    f.render_widget(footer, rows[2]);
}

/// Hover mode: the selected option's documentation floats next to its row
/// instead of living in a fixed pane.
fn draw_hover(f: &mut Frame, app: &App, tree_area: Rect) {
    if app.rows.is_empty() {
        return;
    }
    let lines = doc_tooltip(app);
    if lines.is_empty() {
        return;
    }
    let screen = f.area();
    let h = (lines.len() as u16 + 2).min(screen.height / 2).max(5);
    let w = ((screen.width as u32 * 42 / 100) as u16).clamp(30, screen.width.saturating_sub(2));
    // vertical position tracks the selected row (the tree's own scroll
    // offset from the previous frame tells us where it sits on screen)
    let sel = app.tree_state.selected().unwrap_or(0);
    let off = app.tree_state.offset();
    let row_y = tree_area.y + 1 + (sel.saturating_sub(off)) as u16;
    let y = row_y
        .saturating_sub(1)
        .min(screen.height.saturating_sub(h + 1));
    let x = screen.width.saturating_sub(w + 1);
    let r = Rect {
        x,
        y,
        width: w,
        height: h,
    };
    f.render_widget(Clear, r);
    let doc = Paragraph::new(lines)
        .block(rounded_styled(" help ", Color::Rgb(110, 40, 110)))
        .wrap(Wrap { trim: false });
    f.render_widget(doc, r);
}

fn tree_line(row: &Row) -> ListItem<'static> {
    let pad = "  ".repeat(row.depth);
    if row.is_add {
        return ListItem::new(Line::from(vec![
            Span::raw(pad),
            Span::styled(
                format!("+ add {} item", row.label),
                Style::new().dark_gray().italic(),
            ),
        ]));
    }
    let marker = if row.expandable {
        if row.expanded {
            "▾ "
        } else {
            "▸ "
        }
    } else {
        "  "
    };
    let mut spans = vec![
        Span::raw(pad),
        Span::styled(marker.to_string(), Style::new().fg(Color::LightBlue)),
    ];
    if row.required_missing {
        spans.push(Span::styled(
            format!("{}!", row.label),
            Style::new().fg(Color::Red).bold(),
        ));
    } else {
        spans.push(Span::styled(
            row.label.clone(),
            Style::new().bold().fg(Color::White),
        ));
    }
    if let Some(p) = &row.value_preview {
        spans.push(Span::styled(
            format!(": {p}"),
            Style::new().fg(Color::LightGreen),
        ));
    }
    ListItem::new(Line::from(spans))
}

/// One line of an option list in the tooltip: name, type, and whether the
/// child is required or optional.
fn child_option_line(c: &crate::schema::Directive) -> Line<'static> {
    let mut spans = vec![Span::raw(format!("  {}", c.name))];
    if let Some(d) = &c.default {
        spans.push(Span::styled(
            format!("  ({} — default {d})", c.kind.type_name()),
            Style::new().dark_gray(),
        ));
    } else {
        spans.push(Span::styled(
            format!("  ({})", c.kind.type_name()),
            Style::new().dark_gray(),
        ));
    }
    if c.required {
        spans.push(Span::styled("  required", Style::new().fg(Color::Red)));
    } else {
        spans.push(Span::styled("  optional", Style::new().dark_gray()));
    }
    Line::from(spans)
}

/// The per-item tooltip: what the field does plus every available option.
fn doc_tooltip(app: &App) -> Vec<Line<'static>> {
    let Some(row) = app.selected() else {
        return vec![Line::from(Span::styled(
            "Nothing selected.",
            Style::new().dark_gray(),
        ))];
    };
    if row.is_add {
        let label = row.label.clone();
        return vec![
            Line::from(Span::styled(
                format!("Add an item to {label}"),
                Style::new().bold(),
            )),
            Line::from(""),
            Line::from("Press Enter to append a new empty item to this list,"),
            Line::from("then fill in its fields. Press d on an item to delete it."),
        ];
    }
    let Some(cur) = app.cursor_at(&row.path) else {
        return vec![];
    };

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut title = vec![
        Span::styled(cur.name.clone(), Style::new().bold().cyan()),
        Span::styled(
            format!("  —  {}", cur.kind.type_name()),
            Style::new().dark_gray(),
        ),
    ];
    if cur.required {
        title.push(Span::styled("  [required]", Style::new().fg(Color::Red)));
    } else {
        title.push(Span::styled("  [optional]", Style::new().dark_gray()));
    }
    lines.push(Line::from(title));

    if let Some(p) = &row.value_preview {
        lines.push(Line::from(Span::styled(
            format!("current value: {p}"),
            Style::new().green(),
        )));
    }
    lines.push(Line::from(""));

    // what it does
    let desc = if cur.description.is_empty() {
        "(no documentation available)".to_string()
    } else {
        cur.description.clone()
    };

    // CEL evaluation context for admission-policy expression fields, shown
    // first: a quick variable cheat-sheet before the (very long) upstream
    // description that documents them in prose.
    if let Some(crd) = &app.crd {
        if matches!(
            crd.kind.as_str(),
            "ValidatingAdmissionPolicy" | "MutatingAdmissionPolicy"
        ) && matches!(cur.name.as_str(), "expression" | "messageExpression")
        {
            lines.push(Line::from(Span::styled(
                "CEL evaluation context:",
                Style::new().bold().yellow(),
            )));
            for (v, d) in CEL_VARS {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {v}"), Style::new().fg(Color::LightCyan)),
                    Span::styled(format!("  — {d}"), Style::new().dark_gray()),
                ]));
            }
            lines.push(Line::from(""));
        }
    }

    for l in crate::emit::wrap(&desc, 62) {
        lines.push(Line::from(l));
    }
    lines.push(Line::from(""));

    // all available options
    match cur.kind {
        FieldKind::Enum { values } => {
            lines.push(Line::from(Span::styled(
                "Allowed values:",
                Style::new().bold().yellow(),
            )));
            for v in values {
                let marker = if row.value_preview.as_deref() == Some(v.as_str()) {
                    "  ● "
                } else {
                    "  ○ "
                };
                lines.push(Line::from(format!("{marker}{v}")));
            }
        }
        FieldKind::Str { pattern } => {
            if let Some(p) = pattern {
                lines.push(Line::from(Span::styled(
                    format!("Must match: {p}"),
                    Style::new().yellow(),
                )));
            }
        }
        FieldKind::Object { children } => {
            lines.push(Line::from(Span::styled(
                format!(
                    "Contains {} options (required ones marked):",
                    children.len()
                ),
                Style::new().bold().yellow(),
            )));
            for c in children {
                lines.push(Line::from(child_option_line(c)));
            }
        }
        FieldKind::Array {
            item,
            item_description,
        } => {
            lines.push(Line::from(Span::styled(
                format!("Array of {} items", item.type_name()),
                Style::new().bold().yellow(),
            )));
            if !item_description.is_empty() {
                for l in crate::emit::wrap(&format!("Each item: {item_description}"), 62) {
                    lines.push(Line::from(l));
                }
            }
            if let Some(children) = item.object_children() {
                lines.push(Line::from(Span::styled(
                    "Each item may set (required ones marked):",
                    Style::new().bold().yellow(),
                )));
                for c in children {
                    lines.push(Line::from(child_option_line(c)));
                }
            }
        }
        FieldKind::Map { value } => {
            lines.push(Line::from(Span::styled(
                format!(
                    "Map — any keys allowed, values of type {}.",
                    value.type_name()
                ),
                Style::new().yellow(),
            )));
        }
        FieldKind::FreeForm => {
            lines.push(Line::from(Span::styled(
                "Free-form — any fields allowed (enter inline YAML, e.g. {key: value}).",
                Style::new().yellow(),
            )));
        }
        FieldKind::Quantity => {
            lines.push(Line::from(Span::styled(
                "Accepts an integer or a quantity string (e.g. 10Gi, 512Mi).",
                Style::new().yellow(),
            )));
        }
        _ => {}
    }

    if let Some(d) = cur.default {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Default: {d}"),
            Style::new().green(),
        )));
    }
    lines
}

// ------------------------------------------------------------------
// generate screen

fn draw_generate(f: &mut Frame, app: &mut App) {
    let Some(gen) = app.gen.as_ref() else { return };
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);

    // output path input with cursor
    let (before, at, after) = split_cursor(&gen.path_input, gen.cursor);
    let path_line = Line::from(vec![
        Span::raw(before),
        Span::styled(at, Style::new().reversed()),
        Span::raw(after),
    ]);
    let path_block = if gen.error.is_some() {
        rounded_styled(" Output file (fix the error below) ", Color::Red)
    } else {
        rounded_styled(" Output file ", Color::Cyan)
    };
    f.render_widget(Paragraph::new(path_line).block(path_block), rows[0]);

    // warnings + preview
    let body = if gen.warnings.is_empty() {
        rows[1]
    } else {
        let split = Layout::vertical([
            Constraint::Length(gen.warnings.len() as u16 + 2),
            Constraint::Min(0),
        ])
        .split(rows[1]);
        let warn_lines: Vec<Line> = gen
            .warnings
            .iter()
            .map(|w| {
                Line::from(Span::styled(
                    format!("! {w}"),
                    Style::new().fg(Color::Yellow),
                ))
            })
            .collect();
        f.render_widget(
            Paragraph::new(warn_lines).block(rounded_styled(
                " Required fields still missing — the manifest may be rejected ",
                Color::Yellow,
            )),
            split[0],
        );
        split[1]
    };
    f.render_widget(
        Paragraph::new(gen.preview.as_str())
            .block(rounded_styled(
                if app.comments {
                    " Preview (comments show each option's documentation) "
                } else {
                    " Preview (comments off — press c to include them) "
                },
                Color::LightGreen,
            ))
            .scroll((gen.scroll, 0)),
        body,
    );

    let mut footer = format!(
        " Enter: write file · Esc: back · c: comments {} · ↑↓: scroll preview ",
        if app.comments { "ON" } else { "OFF" }
    );
    if let Some(e) = &gen.error {
        footer = format!(" {e} ");
    }
    f.render_widget(
        Paragraph::new(Span::styled(footer, Style::new().dark_gray())),
        rows[2],
    );
}

// ------------------------------------------------------------------
// done screen

fn draw_done(f: &mut Frame, app: &App) {
    let area = f.area();
    let inner = centered(area, 60, 60);
    f.render_widget(Clear, inner);
    let msg = app
        .written
        .clone()
        .unwrap_or_else(|| "manifest".to_string());
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "✓ Manifest written",
            Style::new().bold().fg(Color::Green),
        )),
        Line::from(""),
        Line::from(msg),
        Line::from(""),
        Line::from(Span::styled(
            "r: back to editor · q: quit",
            Style::new().dark_gray(),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .block(rounded_styled("", Color::Green))
            .alignment(ratatui::prelude::Alignment::Center),
        inner,
    );
}

// ------------------------------------------------------------------
// kubectl command builder — staged wizard over KubectlState

fn draw_kubectl(f: &mut Frame, app: &App) {
    let Some(k) = app.kubectl.as_ref() else { return };
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);

    // header with the wizard's position in its pipeline
    let (step, total, stage_name) = kubectl_progress(k);
    let header = Line::from(vec![
        Span::styled(" crdforge ", Style::new().bold().cyan()),
        Span::raw("│ "),
        Span::styled("kubectl command builder", Style::new().bold().light_cyan()),
        Span::styled(
            format!("  · step {step}/{total}: {stage_name}"),
            Style::new().dark_gray(),
        ),
    ]);
    f.render_widget(Paragraph::new(header), rows[0]);

    let wide = app.wide;
    match k.stage {
        KubectlStage::Action => draw_k_action(f, k, wide, rows[1]),
        KubectlStage::Kind => draw_k_kind(f, k, wide, rows[1]),
        KubectlStage::KindOther | KubectlStage::Name | KubectlStage::Exec => {
            draw_k_text(f, k, wide, rows[1])
        }
        KubectlStage::Extra | KubectlStage::Custom | KubectlStage::FlagValue(_) => {
            draw_k_text(f, k, wide, rows[1])
        }
        KubectlStage::Flags => draw_k_flags(f, k, wide, rows[1]),
        KubectlStage::FlagEnum(i) => draw_k_enum(f, k, i, wide, rows[1]),
        KubectlStage::JsonPath(i) => draw_k_jsonpath(f, k, i, wide, rows[1]),
        KubectlStage::Review => draw_k_review(f, app, k, wide, rows[1]),
    }

    // footer: stage error, then the app message (copy ✓), then the hint
    let footer = if let Some(e) = &k.error {
        Paragraph::new(Span::styled(format!(" ! {e}"), Style::new().fg(Color::Red)))
    } else if let Some(m) = &app.message {
        Paragraph::new(Span::styled(format!(" {m}"), Style::new().fg(Color::Green)))
    } else {
        Paragraph::new(Span::styled(k.stage_hint(), Style::new().dark_gray()))
    };
    f.render_widget(footer, rows[2]);
}

/// (step, total, stage label) for the header — sub-stages count as their
/// parent, so the picker overlays don't advance the counter.
fn kubectl_progress(k: &KubectlState) -> (usize, usize, &'static str) {
    let a = k.action.unwrap_or(KubectlAction::Get);
    let p = pipeline(a);
    let target = match k.stage {
        KubectlStage::KindOther => KubectlStage::Kind,
        KubectlStage::FlagValue(_) | KubectlStage::FlagEnum(_) | KubectlStage::JsonPath(_) => {
            KubectlStage::Flags
        }
        other => other,
    };
    let ix = p.iter().position(|s| *s == target).unwrap_or(0);
    let name = match k.stage {
        KubectlStage::Action => "pick the action",
        KubectlStage::Kind | KubectlStage::KindOther => "pick the resource kind",
        KubectlStage::Name => "resource name",
        KubectlStage::Flags | KubectlStage::FlagValue(_) | KubectlStage::FlagEnum(_) => {
            "flags & options"
        }
        KubectlStage::JsonPath(_) => "JSONPath output",
        KubectlStage::Exec => "the command to run inside the pod",
        KubectlStage::Extra => "extra arguments",
        KubectlStage::Custom => "type the command",
        KubectlStage::Review => "review",
    };
    (ix + 1, p.len(), name)
}

/// The action picker: one line per action, blurb to the right.
fn draw_k_action(f: &mut Frame, k: &KubectlState, wide: bool, area: Rect) {
    let inner = shell(wide, area, 64, 72);
    f.render_widget(Clear, inner);
    let items: Vec<ListItem> = ACTIONS
        .iter()
        .map(|a| {
            Line::from(vec![
                Span::styled(format!("{:<14}", a.label), Style::new().bold().yellow()),
                Span::styled(a.blurb.to_string(), Style::new().dark_gray()),
            ])
        })
        .map(ListItem::new)
        .collect();
    let list = List::new(items)
        .highlight_style(Style::new().reversed())
        .block(rounded_styled(" kubectl — what do you want to do? ", Color::LightCyan));
    let mut state = ListState::default();
    state.select(Some(k.sub_sel.min(ACTIONS.len() - 1)));
    f.render_stateful_widget(list, inner, &mut state);
}

/// The resource-kind picker; `other…` switches to free-text entry.
fn draw_k_kind(f: &mut Frame, k: &KubectlState, wide: bool, area: Rect) {
    let Some(a) = k.action else { return };
    let kinds = kinds_for(a);
    let inner = shell(wide, area, 54, 64);
    f.render_widget(Clear, inner);
    let items: Vec<ListItem> = kinds
        .iter()
        .map(|name| {
            if *name == "other…" {
                Line::from(vec![
                    Span::styled(format!("{:<14}", name), Style::new().bold().light_cyan()),
                    Span::styled("type the kind yourself", Style::new().dark_gray().italic()),
                ])
            } else {
                Line::from(Span::styled((*name).to_string(), Style::new().bold()))
            }
        })
        .map(ListItem::new)
        .collect();
    let list = List::new(items)
        .highlight_style(Style::new().reversed())
        .block(rounded_styled(
            format!(" kubectl {} — which resource? ", a.word()),
            Color::LightCyan,
        ));
    let mut state = ListState::default();
    state.select(Some(k.sub_sel.min(kinds.len().saturating_sub(1))));
    f.render_stateful_widget(list, inner, &mut state);
}

/// Free-text stages (kind / name / exec command / extra args / custom tail /
/// a flag's value): a live preview of the command above the input.
fn draw_k_text(f: &mut Frame, k: &KubectlState, wide: bool, area: Rect) {
    let flag_title = |k: &KubectlState| -> Option<String> {
        let i = match k.stage {
            KubectlStage::FlagValue(i) => i,
            _ => return None,
        };
        let a = k.action?;
        let def = flags_for(a).get(i)?;
        Some(format!(" {} — {} ", def.label, def.help))
    };
    let title: String = match flag_title(k) {
        Some(t) => t,
        None => match k.stage {
            KubectlStage::KindOther => {
                " Resource kind (e.g. cronjobs, clusters.postgresql.cnpg.io) ".into()
            }
            KubectlStage::Name => {
                " Resource name (empty lists everything, where kubectl allows it) ".into()
            }
            KubectlStage::Exec => {
                " Command — runs inside the pod, added after -- (e.g. ls /data) ".into()
            }
            KubectlStage::Extra => " Extra arguments, appended verbatim (empty skips) ".into(),
            KubectlStage::Custom => " kubectl … — type the full command tail ".into(),
            _ => return,
        },
    };
    let vlines = if k.multiline {
        k.input.split('\n').count().max(1) as u16
    } else {
        1
    };
    let show = vlines.min(10);
    // full layout stretches the input box to the terminal width; height
    // stays content-driven either way
    let w = if wide {
        area.width
    } else {
        72u16.min(area.width.saturating_sub(2))
    };
    let h = (5 + show).min(area.height.saturating_sub(2));
    let r = centered_abs(area, w, h);
    f.render_widget(Clear, r);
    let chunks = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(show),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(r);
    let border = if k.error.is_some() {
        Color::Red
    } else if k.multiline {
        Color::LightYellow
    } else {
        Color::Cyan
    };
    let block_title = if k.multiline {
        Line::from(vec![
            Span::styled(title.to_string(), Style::new().bold()),
            Span::styled(" — multi-line block", Style::new().bold().light_yellow()),
        ])
    } else {
        Line::from(Span::styled(title.to_string(), Style::new().bold()))
    };
    f.render_widget(
        Paragraph::new("").block(rounded(block_title).border_style(Style::new().fg(border))),
        r,
    );

    // live preview of the assembled command, dim
    let live = command_text_live(k);
    let preview = if live.is_empty() {
        Span::styled("(the command so far…)", Style::new().dark_gray())
    } else {
        Span::styled(live, Style::new().fg(Color::DarkGray))
    };
    f.render_widget(
        Paragraph::new(Line::from(preview)).wrap(Wrap { trim: false }),
        chunks[0],
    );

    let input = if k.multiline {
        multiline_input(&k.input, k.cursor)
    } else {
        let (before, at, after) = split_cursor(&k.input, k.cursor);
        vec![Line::from(vec![
            Span::styled("> ", Style::new().cyan()),
            Span::raw(before),
            Span::styled(at, Style::new().reversed()),
            Span::raw(after),
        ])]
    };
    f.render_widget(Paragraph::new(input), chunks[1]);
    if let Some(e) = &k.error {
        f.render_widget(
            Paragraph::new(Span::styled(e.clone(), Style::new().fg(Color::Red))),
            chunks[2],
        );
    }
    let hint = if k.multiline {
        "Enter: new line · ↑↓: move · Tab: save · Esc: back"
    } else {
        "Enter: continue · Esc: back · | on empty input: multi-line block"
    };
    f.render_widget(
        Paragraph::new(Span::styled(hint, Style::new().dark_gray())),
        chunks[3],
    );
}

/// The flag list: label + live value on one line, help below it.
fn draw_k_flags(f: &mut Frame, k: &KubectlState, wide: bool, area: Rect) {
    let Some(a) = k.action else { return };
    let defs = flags_for(a);
    if defs.is_empty() {
        // apply/custom carry no flags: the stage is a pass-through
        let inner = shell(wide, area, 50, 10);
        f.render_widget(Clear, inner);
        f.render_widget(
            Paragraph::new(Span::styled(
                "no options for this action — Tab: continue",
                Style::new().dark_gray(),
            ))
            .block(rounded_styled(" Options ", Color::Cyan))
            .alignment(Alignment::Center),
            inner,
        );
        return;
    }
    let inner = shell(wide, area, 70, 78);
    f.render_widget(Clear, inner);
    let items: Vec<ListItem> = defs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (val, style) = match (&d.kind, k.flag_values.get(i)) {
                (FlagKind::Toggle, Some(FlagValue::Bool(true))) => {
                    ("on".to_string(), Style::new().light_green().bold())
                }
                (FlagKind::Toggle, _) => ("off".to_string(), Style::new().dark_gray()),
                (_, Some(FlagValue::Text(x)) | Some(FlagValue::Choice(x))) => {
                    (x.clone(), Style::new().light_green())
                }
                (_, Some(FlagValue::JsonPath(x))) => (
                    format!("jsonpath={x}"),
                    Style::new().light_green(),
                ),
                (_, Some(FlagValue::Bool(true))) => ("on".to_string(), Style::new().light_green()),
                _ => ("(not set)".to_string(), Style::new().dark_gray()),
            };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!("{:<12}", d.label), Style::new().bold().cyan()),
                    Span::styled(val, style),
                ]),
                Line::from(Span::styled(format!("     {}", d.help), Style::new().dark_gray())),
            ])
        })
        .collect();
    let list = List::new(items)
        .highlight_style(Style::new().reversed())
        .highlight_symbol("▶ ")
        .block(rounded_styled(
            " Options — Enter: set · d: clear · Tab: continue ",
            Color::Cyan,
        ));
    let mut state = ListState::default();
    state.select(Some(k.flag_sel.min(defs.len() - 1)));
    f.render_stateful_widget(list, inner, &mut state);
}

/// Choice picker for one flag row (e.g. the -o formats).
fn draw_k_enum(f: &mut Frame, k: &KubectlState, i: usize, wide: bool, area: Rect) {
    let Some(a) = k.action else { return };
    let Some(def) = flags_for(a).get(i) else { return };
    let FlagKind::Choice { values } = def.kind else {
        return;
    };
    let inner = shell(wide, area, 50, 60);
    f.render_widget(Clear, inner);
    let items: Vec<ListItem> = values
        .iter()
        .map(|v| {
            let note = match *v {
                JSONPATH_CHOICE => "opens the JSONPath helper",
                CUSTOM_CHOICE => "type any format kubectl accepts",
                _ => "",
            };
            let mut line = vec![Span::styled((*v).to_string(), Style::new().bold())];
            if !note.is_empty() {
                line.push(Span::styled(
                    format!("   — {note}"),
                    Style::new().dark_gray().italic(),
                ));
            }
            ListItem::new(Line::from(line))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(Style::new().reversed())
        .block(rounded_styled(format!(" {} ", def.label), Color::Cyan));
    let mut state = ListState::default();
    state.select(Some(k.sub_sel.min(values.len().saturating_sub(1))));
    f.render_stateful_widget(list, inner, &mut state);
}

/// JSONPath helper: cheat-sheet, insertable templates, and the expression
/// input with a live cursor.
fn draw_k_jsonpath(f: &mut Frame, k: &KubectlState, _i: usize, wide: bool, area: Rect) {
    let cheat_len = JSONPATH_CHEATSHEET.len() as u16;
    let w = if wide {
        area.width
    } else {
        78u16.min(area.width.saturating_sub(2))
    };
    let h = (cheat_len + 16)
        .min(area.height.saturating_sub(2))
        .max(12);
    let inner = centered_abs(area, w, h);
    f.render_widget(Clear, inner);
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(cheat_len),
        Constraint::Length(1),
        Constraint::Min(4),
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(inner);
    f.render_widget(
        Paragraph::new("").block(rounded_styled(
            Line::from(vec![
                Span::styled(" -o jsonpath='{…}' ", Style::new().bold()),
                Span::styled("— pick or type an expression", Style::new().dark_gray()),
            ]),
            Color::LightMagenta,
        )),
        inner,
    );

    // cheat sheet
    let cheat: Vec<Line> = JSONPATH_CHEATSHEET
        .iter()
        .map(|(syntax, meaning)| {
            Line::from(vec![
                Span::styled(format!("{:<24}", syntax), Style::new().fg(Color::LightCyan)),
                Span::styled((*meaning).to_string(), Style::new().dark_gray()),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(cheat), chunks[1]);

    // insertable templates
    let items: Vec<ListItem> = JSONPATH_TEMPLATES
        .iter()
        .map(|(tag, purpose, expr)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<5}", tag), Style::new().fg(Color::Yellow)),
                Span::styled(format!("{:<34}", purpose), Style::new().dark_gray()),
                Span::styled((*expr).to_string(), Style::new().fg(Color::LightGreen)),
            ]))
        })
        .collect();
    let list = List::new(items).highlight_style(Style::new().reversed());
    let mut state = ListState::default();
    state.select(Some(k.sub_sel.min(JSONPATH_TEMPLATES.len() - 1)));
    f.render_widget(Paragraph::new(Span::styled("templates", Style::new().dark_gray())), chunks[2]);
    f.render_stateful_widget(list, chunks[3], &mut state);

    // expression input
    let (before, at, after) = split_cursor(&k.input, k.cursor);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("expr ", Style::new().cyan()),
            Span::raw(before),
            Span::styled(at, Style::new().reversed()),
            Span::raw(after),
        ])),
        chunks[5],
    );
    f.render_widget(
        Paragraph::new(Span::styled(
            "↑↓/Enter/t: insert · Tab: save · Esc: discard",
            Style::new().dark_gray(),
        )),
        chunks[6],
    );
}

/// Review: the context the command would run against, the highlighted
/// command, and warnings about things kubectl would reject.
fn draw_k_review(f: &mut Frame, app: &App, k: &KubectlState, wide: bool, area: Rect) {
    let inner = shell(wide, area, 84, 50);
    f.render_widget(Clear, inner);
    let warns = warnings(k);
    let mut constraints = vec![Constraint::Length(1), Constraint::Length(1)];
    if !warns.is_empty() {
        constraints.push(Constraint::Length(warns.len() as u16));
    }
    constraints.push(Constraint::Min(3));
    constraints.push(Constraint::Length(2));
    let chunks = Layout::vertical(constraints).margin(1).split(inner);
    let title = match k.action.map(|a| a.word()) {
        Some(word) if !word.is_empty() => format!(" kubectl {word} — ready "),
        _ => " kubectl — ready ".to_string(),
    };
    f.render_widget(
        Paragraph::new("").block(rounded_styled(title, Color::LightCyan)),
        inner,
    );

    // the context the command will run against (or why it can't be shown)
    let ctx_line = if k.kubectl_missing {
        Line::from(vec![
            Span::styled("⚠ kubectl not found on PATH ", Style::new().fg(Color::Yellow)),
            Span::styled(
                "— the command can still be copied, but not run from here",
                Style::new().dark_gray(),
            ),
        ])
    } else {
        match &k.context {
            Some(name) if !name.is_empty() => Line::from(vec![
                Span::styled("runs against context ", Style::new().dark_gray()),
                Span::styled(name.clone(), Style::new().bold().light_green()),
                Span::styled(
                    "  · from your kubeconfig (kubectl config current-context)",
                    Style::new().dark_gray(),
                ),
            ]),
            _ => Line::from(Span::styled(
                "context: unknown (no current context in the kubeconfig)",
                Style::new().fg(Color::Yellow),
            )),
        }
    };
    f.render_widget(Paragraph::new(ctx_line), chunks[0]);

    // the command itself, highlighted
    let cmd = command_text(k).unwrap_or_default();
    let mut cmd_chunk = 2;
    if !warns.is_empty() {
        let warn_lines: Vec<Line> = warns
            .iter()
            .map(|w| {
                Line::from(Span::styled(format!("! {w}"), Style::new().fg(Color::Yellow)))
            })
            .collect();
        f.render_widget(Paragraph::new(warn_lines), chunks[2]);
        cmd_chunk = 3;
    }
    let mut spans = command_spans(&cmd);
    spans.insert(0, Span::styled("$ ", Style::new().bold().green()));
    f.render_widget(
        Paragraph::new(Line::from(spans))
            .wrap(Wrap { trim: false })
            .scroll((k.review_scroll, 0)),
        chunks[cmd_chunk],
    );

    // actions; the app message (✓ copied) also lands in the footer
    let mut action_hint = Line::from(vec![
        Span::styled("c", Style::new().bold().light_green()),
        Span::styled("/Enter: copy to clipboard  ", Style::new().dark_gray()),
        Span::styled("r", Style::new().bold().light_green()),
        Span::styled(": run it here (on the context above)  ", Style::new().dark_gray()),
        Span::styled("e", Style::new().bold().light_green()),
        Span::styled(": edit options  ", Style::new().dark_gray()),
        Span::styled("Esc", Style::new().bold().light_green()),
        Span::styled(": back  ", Style::new().dark_gray()),
        Span::styled("q", Style::new().bold().light_green()),
        Span::styled(": menu", Style::new().dark_gray()),
    ]);
    if let Some(m) = &app.message {
        action_hint = Line::from(Span::styled(format!("✓ {m}"), Style::new().fg(Color::Green)));
    }
    let last = chunks.len() - 1;
    f.render_widget(Paragraph::new(action_hint), chunks[last]);
}

/// Tokenizes an assembled kubectl command for display: `kubectl` bold cyan,
/// the action verb(s) bold yellow, flags magenta, `--` bold white, quoted
/// values light green, everything else default. Quote-aware so a JSONPath
/// expression containing spaces stays one token.
fn command_spans(cmd: &str) -> Vec<Span<'static>> {
    let mut words: Vec<String> = Vec::new();
    let mut token = String::new();
    let mut in_quote = false;
    for c in cmd.chars() {
        if c == '\'' {
            in_quote = !in_quote;
            token.push(c);
        } else if c == ' ' && !in_quote {
            if !token.is_empty() {
                words.push(std::mem::take(&mut token));
            }
        } else {
            token.push(c);
        }
    }
    if !token.is_empty() {
        words.push(token);
    }
    let first_after = words.get(1).cloned();
    let mut spans = Vec::new();
    for (ix, w) in words.iter().enumerate() {
        if ix > 0 {
            spans.push(Span::raw(" "));
        }
        let style = if ix == 0 {
            Style::new().bold().cyan()
        } else if ix == 1 {
            Style::new().bold().yellow()
        } else if ix == 2 && first_after.as_deref() == Some("rollout") {
            Style::new().bold().yellow()
        } else if w == "--" {
            Style::new().bold().white()
        } else if w.starts_with('-') {
            Style::new().magenta()
        } else if w.contains('\'') {
            Style::new().fg(Color::LightGreen)
        } else {
            Style::new()
        };
        spans.push(Span::styled(w.clone(), style));
    }
    spans
}

// ------------------------------------------------------------------
// modals

fn draw_modal(f: &mut Frame, app: &App) {
    let area = f.area();
    match &app.modal {
        Modal::None => {}
        Modal::Text(m) => {
            // multi-line input area grows with the text (windowed at 10 lines)
            let vlines = if m.multiline {
                m.input.split('\n').count().max(1) as u16
            } else {
                1
            };
            let show = vlines.min(10);
            let extra = if m.cel { 3 } else { 0 };
            let h = (m.desc.len() as u16 + 7 + extra + show - 1).min(area.height.saturating_sub(2));
            let w = (70u16).min(area.width.saturating_sub(2));
            let r = centered_abs(area, w, h);
            f.render_widget(Clear, r);
            let title = if m.cel {
                Line::from(vec![
                    Span::styled(m.title.clone(), Style::new().bold()),
                    Span::styled(
                        " — CEL expression",
                        Style::new().bold().fg(Color::LightMagenta),
                    ),
                ])
            } else if m.multiline {
                Line::from(vec![
                    Span::styled(format!(" {} ", m.title), Style::new().bold()),
                    Span::styled(
                        "— multi-line (block) value",
                        Style::new().bold().fg(Color::LightYellow),
                    ),
                ])
            } else {
                Line::from(Span::styled(format!(" {} ", m.title), Style::new().bold()))
            };
            let (border, title) = if m.cel {
                (Style::new().fg(Color::LightMagenta), title)
            } else if m.multiline {
                (Style::new().fg(Color::LightYellow), title)
            } else {
                (Style::new().fg(Color::Cyan), title)
            };
            let inner = rounded(title).border_style(border);
            let mut constraints = vec![
                Constraint::Length(m.desc.len() as u16),
                Constraint::Length(1),
                Constraint::Length(show),
                Constraint::Length(1),
            ];
            if m.cel {
                constraints.push(Constraint::Length(1));
                constraints.push(Constraint::Length(1));
            } else {
                // blank spacer line above the footer (keeps chunk indices
                // stable: footer is chunks[5] either way)
                constraints.push(Constraint::Length(1));
            }
            constraints.push(Constraint::Length(1));
            let chunks = Layout::vertical(constraints).margin(1).split(r);
            f.render_widget(inner, r);
            f.render_widget(
                Paragraph::new(
                    m.desc
                        .iter()
                        .map(|l| Line::from(l.as_str()))
                        .collect::<Vec<_>>(),
                )
                .wrap(Wrap { trim: false }),
                chunks[0],
            );
            f.render_widget(
                Paragraph::new(Span::styled(m.info.clone(), Style::new().dark_gray())),
                chunks[1],
            );
            let input = if m.multiline {
                multiline_input(&m.input, m.cursor)
            } else {
                let (before, at, after) = split_cursor(&m.input, m.cursor);
                if m.cel {
                    let mut spans = vec![
                        Span::styled("> ", Style::new().fg(Color::LightMagenta)),
                        Span::raw(" "),
                    ];
                    spans.extend(cel_spans(&before));
                    spans.push(Span::styled(at, Style::new().reversed()));
                    spans.extend(cel_spans(&after));
                    vec![Line::from(spans)]
                } else {
                    vec![Line::from(vec![
                        Span::styled("> ", Style::new().cyan()),
                        Span::raw(before),
                        Span::styled(at, Style::new().reversed()),
                        Span::raw(after),
                    ])]
                }
            };
            f.render_widget(Paragraph::new(input), chunks[2]);
            if let Some(e) = &m.error {
                f.render_widget(
                    Paragraph::new(Span::styled(e.clone(), Style::new().fg(Color::Red))),
                    chunks[3],
                );
            }
            let hint_idx = if m.cel { 6 } else { 5 };
            if m.cel {
                f.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("vars: ", Style::new().fg(Color::LightMagenta)),
                        Span::styled("object · oldObject · request · namespaceObject · params · variables · authorizer", Style::new().dark_gray()),
                    ])),
                    chunks[4],
                );
                f.render_widget(
                    Paragraph::new(Span::styled(
                        "Tab: insert snippet",
                        Style::new().dark_gray(),
                    )),
                    chunks[5],
                );
            }
            let footer = if m.multiline {
                "Enter: new line · ↑↓: move · Tab: save · Esc: cancel"
            } else {
                "Enter: save (empty clears) · Esc: cancel · starts with |: multi-line"
            };
            f.render_widget(
                Paragraph::new(Span::styled(footer, Style::new().dark_gray())),
                chunks[hint_idx],
            );
        }
        Modal::Enum(m) => {
            let h = (m.desc.len() as u16 + m.values.len() as u16 + 7)
                .min(area.height.saturating_sub(2));
            let w = (70u16).min(area.width.saturating_sub(2));
            let r = centered_abs(area, w, h);
            f.render_widget(Clear, r);
            let block =
                rounded(format!(" {} ", m.title)).border_style(Style::new().fg(Color::Cyan));
            let chunks = Layout::vertical([
                Constraint::Length(m.desc.len() as u16),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .margin(1)
            .split(r);
            f.render_widget(block, r);
            f.render_widget(
                Paragraph::new(
                    m.desc
                        .iter()
                        .map(|l| Line::from(l.as_str()))
                        .collect::<Vec<_>>(),
                )
                .wrap(Wrap { trim: false }),
                chunks[0],
            );
            let items: Vec<ListItem> = m.values.iter().map(|v| ListItem::new(v.as_str())).collect();
            let list = List::new(items).highlight_style(Style::new().reversed());
            let mut state = ListState::default();
            state.select(Some(m.selected));
            f.render_stateful_widget(list, chunks[1], &mut state);
            f.render_widget(
                Paragraph::new(Span::styled(
                    "↑↓ move · Enter: choose · Esc: cancel",
                    Style::new().dark_gray(),
                )),
                chunks[2],
            );
        }
        Modal::List(m) => {
            let list_h = m.items.len().max(4) as u16;
            let in_stage = !matches!(m.stage, ListStage::Idle);
            // a value being entered in block mode grows the input area
            let show = if in_stage && m.multiline {
                (m.input.split('\n').count().max(1) as u16).min(10)
            } else {
                1
            };
            let h = (m.desc.len() as u16 + list_h + 7 + in_stage as u16 + show - 1)
                .min(area.height.saturating_sub(2));
            let w = (70u16).min(area.width.saturating_sub(2));
            let r = centered_abs(area, w, h);
            f.render_widget(Clear, r);
            let block =
                rounded(format!(" {} ", m.title)).border_style(Style::new().fg(Color::Cyan));
            let mut constraints = vec![
                Constraint::Length(m.desc.len() as u16),
                Constraint::Length(list_h),
                Constraint::Length(1),
                Constraint::Length(show),
            ];
            if in_stage {
                constraints.push(Constraint::Length(1));
                constraints.push(Constraint::Length(1));
            } else {
                constraints.push(Constraint::Length(1));
            }
            let chunks = Layout::vertical(constraints).margin(1).split(r);
            f.render_widget(block, r);
            f.render_widget(
                Paragraph::new(
                    m.desc
                        .iter()
                        .map(|l| Line::from(l.as_str()))
                        .collect::<Vec<_>>(),
                )
                .wrap(Wrap { trim: false }),
                chunks[0],
            );

            if m.items.is_empty() {
                f.render_widget(
                    Paragraph::new(Span::styled("(empty)", Style::new().dark_gray())),
                    chunks[1],
                );
            } else {
                let items: Vec<ListItem> = m
                    .items
                    .iter()
                    .map(|(k, v)| {
                        let v = v.replace('\n', " ⏎ ");
                        let label = if m.kv { format!("{k}: {v}") } else { v };
                        ListItem::new(label)
                    })
                    .collect();
                let list = List::new(items).highlight_style(Style::new().reversed());
                let mut state = ListState::default();
                state.select(Some(m.selected));
                f.render_stateful_widget(list, chunks[1], &mut state);
            }

            let hint = if in_stage {
                format!(" {}", stage_label(m))
            } else {
                " a: add · e: edit · d: delete · ↑↓: select · Esc: done ".into()
            };
            f.render_widget(
                Paragraph::new(Span::styled(hint, Style::new().dark_gray())),
                chunks[2],
            );
            if in_stage {
                let input_lines = if m.multiline {
                    multiline_input(&m.input, m.cursor)
                } else {
                    let (before, at, after) = split_cursor(&m.input, m.cursor);
                    vec![Line::from(vec![
                        Span::styled("> ", Style::new().cyan()),
                        Span::raw(before),
                        Span::styled(at, Style::new().reversed()),
                        Span::raw(after),
                    ])]
                };
                f.render_widget(Paragraph::new(input_lines), chunks[3]);
                let footer = if m.multiline {
                    "Enter: new line · ↑↓: move · Tab: save · Esc: discard"
                } else {
                    "Enter: confirm · Esc: discard · starts with |: multi-line"
                };
                f.render_widget(
                    Paragraph::new(Span::styled(footer, Style::new().dark_gray())),
                    chunks[4],
                );
            }
        }
    }
}

// ------------------------------------------------------------------
// helpers

fn centered(area: Rect, pct_w: u16, pct_h: u16) -> Rect {
    let w = area.width.saturating_mul(pct_w) / 100;
    let h = area.height.saturating_mul(pct_h) / 100;
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

/// A popup of exactly w×h centered on the screen — for editors whose size
/// is already computed in columns/lines (`centered` takes percentages).
fn centered_abs(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width).max(3);
    let h = h.min(area.height).max(3);
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

/// Primary-screen container (menu pages, wizard pickers, review): full
/// layout uses the whole frame, centered layout keeps the compact window.
/// Editor modals and small overlays stay centered either way.
fn shell(wide: bool, area: Rect, pct_w: u16, pct_h: u16) -> Rect {
    if wide {
        area
    } else {
        centered(area, pct_w, pct_h)
    }
}

fn split_cursor(s: &str, cursor: usize) -> (String, String, String) {
    let chars: Vec<char> = s.chars().collect();
    let c = cursor.min(chars.len());
    let before: String = chars[..c].iter().collect();
    let at: String = chars
        .get(c)
        .map(|c| c.to_string())
        .unwrap_or_else(|| " ".into());
    let after: String = chars[(c + 1).min(chars.len())..].iter().collect();
    (before, at, after)
}

/// Renders a multi-line editor input: one line per row, the cursor cell in
/// reverse video, windowed to the last lines so the cursor stays visible.
fn multiline_input(s: &str, cursor: usize) -> Vec<Line<'static>> {
    let lines: Vec<&str> = if s.is_empty() {
        vec![""]
    } else {
        s.split('\n').collect()
    };
    let total = lines.len();
    // the cursor counts chars (as `split_cursor`); convert to a byte offset
    let c = s
        .char_indices()
        .nth(cursor)
        .map(|(b, _)| b)
        .unwrap_or(s.len());
    let cur_line = s[..c].matches('\n').count();
    let line_start = s[..c].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let show = 10usize;
    let start = if total <= show {
        0
    } else {
        cur_line.saturating_sub(show - 1).min(total - show)
    };
    let end = (start + show).min(total);
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate().take(end).skip(start) {
        let l = *l;
        if i == cur_line {
            let chars: Vec<char> = l.chars().collect();
            let cc = l
                .get(..c - line_start)
                .map(|p| p.chars().count())
                .unwrap_or(chars.len())
                .min(chars.len());
            let before: String = chars[..cc].iter().collect();
            let at: String = chars
                .get(cc)
                .map(|x| x.to_string())
                .unwrap_or_else(|| " ".into());
            let after: String = chars[(cc + 1).min(chars.len())..].iter().collect();
            out.push(Line::from(vec![
                Span::raw(before),
                Span::styled(at, Style::new().reversed()),
                Span::raw(after),
            ]));
        } else {
            out.push(Line::from(l.to_string()));
        }
    }
    out
}

/// Syntax-highlights a CEL expression: string literals green, numbers yellow,
/// admission variables light-cyan, known CEL functions magenta, keywords cyan.
fn cel_spans(s: &str) -> Vec<Span<'static>> {
    const KEYWORDS: &[&str] = &["true", "false", "null", "in", "as", "else", "is"];
    const FUNCTIONS: &[&str] = &[
        "size",
        "has",
        "all",
        "exists",
        "exists_one",
        "map",
        "filter",
        "startsWith",
        "endsWith",
        "contains",
        "matches",
        "string",
        "int",
        "double",
        "bool",
        "bytes",
        "duration",
        "timestamp",
        "abs",
        "ceil",
        "floor",
        "round",
        "sum",
        "min",
        "max",
        "getUrl",
        "getHeader",
    ];
    const OPERATORS: &str = "&|!=<>+-*/%";
    let mut spans = Vec::new();
    let mut word = String::new();
    let flush_word = |word: &mut String, spans: &mut Vec<Span<'static>>| {
        if word.is_empty() {
            return;
        }
        let first = word.split('.').next().unwrap_or(word.as_str());
        let style = if KEYWORDS.contains(&first) {
            Style::new().fg(Color::LightCyan)
        } else if FUNCTIONS.contains(&first) {
            Style::new().fg(Color::Magenta)
        } else {
            match first {
                "object" | "oldObject" | "request" | "params" | "variables" | "authorizer"
                | "namespaceObject" => Style::new().fg(Color::LightBlue),
                _ => Style::new(),
            }
        };
        spans.push(Span::styled(word.clone(), style));
        word.clear();
    };

    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' || c == '"' {
            flush_word(&mut word, &mut spans);
            let quote = c;
            let mut lit = String::new();
            lit.push(c);
            i += 1;
            while i < chars.len() && chars[i] != quote {
                lit.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                lit.push(quote);
                i += 1;
            }
            spans.push(Span::styled(lit, Style::new().fg(Color::LightGreen)));
        } else if c.is_ascii_digit() {
            flush_word(&mut word, &mut spans);
            let mut num = String::new();
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                num.push(chars[i]);
                i += 1;
            }
            spans.push(Span::styled(num, Style::new().fg(Color::Yellow)));
        } else if c.is_alphanumeric() || c == '_' || c == '.' {
            word.push(c);
            i += 1;
        } else if OPERATORS.contains(c) {
            flush_word(&mut word, &mut spans);
            let mut op = String::new();
            while i < chars.len() && OPERATORS.contains(chars[i]) {
                op.push(chars[i]);
                i += 1;
            }
            spans.push(Span::styled(op, Style::new().fg(Color::LightMagenta)));
        } else {
            flush_word(&mut word, &mut spans);
            spans.push(Span::styled(c.to_string(), Style::new()));
            i += 1;
        }
    }
    flush_word(&mut word, &mut spans);
    spans
}
