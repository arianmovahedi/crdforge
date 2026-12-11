//! The interactive kubectl command builder: a staged wizard that assembles a
//! kubectl command piece by piece — action, resource kind, name, flags and,
//! for `exec`, the command that runs after `--` — then shows the finished
//! command on screen, copies it to the clipboard, or runs it against the
//! user's current kubectl context (which is displayed alongside it).
//!
//! State lives on [`KubectlState`] (kept in `App::kubectl` while
//! `Screen::Kubectl` is active); every decision is a method on the state so
//! it stays testable without the terminal. Rendering lives in `render.rs`
//! (same split as `editors.rs` / `render.rs`).

use crossterm::event::KeyCode;
use crossterm::{
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use std::io::{Read, Write};

use super::app::Screen;

// ------------------------------------------------------------------
// actions

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KubectlAction {
    Get,
    Describe,
    Logs,
    Exec,
    Apply,
    Delete,
    Edit,
    Top,
    PortForward,
    Scale,
    RolloutStatus,
    RolloutRestart,
    RolloutHistory,
    Patch,
    /// type the whole command tail yourself
    Custom,
}

impl KubectlAction {
    /// The verb as it appears in the command (rollout actions are two words).
    pub fn word(self) -> &'static str {
        match self {
            KubectlAction::Get => "get",
            KubectlAction::Describe => "describe",
            KubectlAction::Logs => "logs",
            KubectlAction::Exec => "exec",
            KubectlAction::Apply => "apply",
            KubectlAction::Delete => "delete",
            KubectlAction::Edit => "edit",
            KubectlAction::Top => "top",
            KubectlAction::PortForward => "port-forward",
            KubectlAction::Scale => "scale",
            KubectlAction::RolloutStatus => "rollout status",
            KubectlAction::RolloutRestart => "rollout restart",
            KubectlAction::RolloutHistory => "rollout history",
            KubectlAction::Patch => "patch",
            KubectlAction::Custom => "",
        }
    }
}

/// One row of the action picker.
pub struct ActionDef {
    pub action: KubectlAction,
    pub label: &'static str,
    pub blurb: &'static str,
}

pub const ACTIONS: &[ActionDef] = &[
    ActionDef { action: KubectlAction::Get, label: "get", blurb: "list resources, one line each or in a chosen format" },
    ActionDef { action: KubectlAction::Describe, label: "describe", blurb: "detailed view of one resource" },
    ActionDef { action: KubectlAction::Logs, label: "logs", blurb: "print a pod's container logs" },
    ActionDef { action: KubectlAction::Exec, label: "exec", blurb: "run a command inside a pod's container (added after --)" },
    ActionDef { action: KubectlAction::Apply, label: "apply", blurb: "create or update resources from a manifest file" },
    ActionDef { action: KubectlAction::Delete, label: "delete", blurb: "delete resources (all matching, or one by name)" },
    ActionDef { action: KubectlAction::Edit, label: "edit", blurb: "edit a resource live in your $EDITOR" },
    ActionDef { action: KubectlAction::Top, label: "top", blurb: "live CPU / memory usage of pods or nodes" },
    ActionDef { action: KubectlAction::PortForward, label: "port-forward", blurb: "forward a local port to a pod or service" },
    ActionDef { action: KubectlAction::Scale, label: "scale", blurb: "set the replica count of a workload" },
    ActionDef { action: KubectlAction::RolloutStatus, label: "rollout status", blurb: "watch a rollout until it completes" },
    ActionDef { action: KubectlAction::RolloutRestart, label: "rollout restart", blurb: "rolling restart of a workload's pods" },
    ActionDef { action: KubectlAction::RolloutHistory, label: "rollout history", blurb: "revision history of a workload" },
    ActionDef { action: KubectlAction::Patch, label: "patch", blurb: "apply a strategic / merge / JSON patch" },
    ActionDef { action: KubectlAction::Custom, label: "custom", blurb: "type the full command tail yourself" },
];

/// Sentinel kind row: switches to free-text entry.
pub const KIND_OTHER: &str = "other…";

/// Resource kinds offered per action; every list ends with the `other…`
/// free-text sentinel (empty for actions that take no kind).
pub fn kinds_for(a: KubectlAction) -> &'static [&'static str] {
    match a {
        KubectlAction::Get
        | KubectlAction::Describe
        | KubectlAction::Delete
        | KubectlAction::Edit
        | KubectlAction::Patch => &[
            "pods", "deployments", "statefulsets", "daemonsets", "services",
            "configmaps", "secrets", "jobs", "cronjobs", "pvc", "nodes",
            "namespaces", KIND_OTHER,
        ],
        KubectlAction::Logs | KubectlAction::Exec => &["pods", KIND_OTHER],
        KubectlAction::Top => &["pods", "nodes"],
        KubectlAction::PortForward => &["pods", "services", KIND_OTHER],
        KubectlAction::Scale => &["deployments", "statefulsets", "replicasets", KIND_OTHER],
        KubectlAction::RolloutStatus
        | KubectlAction::RolloutRestart
        | KubectlAction::RolloutHistory => &["deployments", "statefulsets", "daemonsets", KIND_OTHER],
        KubectlAction::Apply | KubectlAction::Custom => &[],
    }
}

/// Actions where kubectl refuses to run without a resource name.
pub fn name_required(a: KubectlAction) -> bool {
    matches!(
        a,
        KubectlAction::Logs
            | KubectlAction::Exec
            | KubectlAction::Edit
            | KubectlAction::PortForward
            | KubectlAction::Scale
            | KubectlAction::RolloutStatus
            | KubectlAction::RolloutRestart
            | KubectlAction::RolloutHistory
            | KubectlAction::Patch
    )
}

// ------------------------------------------------------------------
// flags

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlagId {
    Namespace,
    AllNamespaces,
    Output,
    Selector,
    Watch,
    SortBy,
    Container,
    Follow,
    Tail,
    Since,
    Previous,
    Interactive,
    File,
    DryRun,
    DeleteAll,
    GracePeriod,
    ShowContainers,
    Ports,
    Replicas,
    Timeout,
    Revision,
    PatchBody,
    PatchType,
}

pub enum FlagKind {
    /// on/off, no value
    Toggle,
    /// typed value; `multiline: true` allows the `|` block editor
    Text { multiline: bool },
    /// pick from a fixed list (which may contain the helper sentinels)
    Choice { values: &'static [&'static str] },
}

/// Sentinel choice values: open the JSONPath helper / free-form input.
pub const JSONPATH_CHOICE: &str = "jsonpath…";
pub const CUSTOM_CHOICE: &str = "custom…";

const OUTPUT_FORMATS: &[&str] = &["yaml", "json", "wide", "name", JSONPATH_CHOICE, CUSTOM_CHOICE];
const DRY_RUN_MODES: &[&str] = &["server", "client"];
const PATCH_TYPES: &[&str] = &["strategic", "merge", "json"];

pub struct FlagDef {
    pub id: FlagId,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: FlagKind,
    /// emit `--flag=value` as one token instead of two
    pub equals: bool,
    /// emit only the value (no label) — port-forward's local:remote
    pub positional: bool,
    /// toggles that start enabled
    pub default_on: bool,
}

impl FlagDef {
    const fn text(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Text { multiline: false }, equals: false, positional: false, default_on: false }
    }
    const fn text_ml(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Text { multiline: true }, equals: false, positional: false, default_on: false }
    }
    const fn toggle(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Toggle, equals: false, positional: false, default_on: false }
    }
    const fn toggle_on(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Toggle, equals: false, positional: false, default_on: true }
    }
    const fn choice(id: FlagId, label: &'static str, help: &'static str, values: &'static [&'static str]) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Choice { values }, equals: false, positional: false, default_on: false }
    }
    const fn equals(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Text { multiline: false }, equals: true, positional: false, default_on: false }
    }
    const fn choice_equals(id: FlagId, label: &'static str, help: &'static str, values: &'static [&'static str]) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Choice { values }, equals: true, positional: false, default_on: false }
    }
    const fn positional(id: FlagId, label: &'static str, help: &'static str) -> Self {
        FlagDef { id, label, help, kind: FlagKind::Text { multiline: false }, equals: false, positional: true, default_on: false }
    }

    const NAMESPACE: FlagDef = FlagDef {
        id: FlagId::Namespace,
        label: "-n",
        help: "namespace (defaults to the current one)",
        kind: FlagKind::Text { multiline: false },
        equals: false,
        positional: false,
        default_on: false,
    };
}

static GET_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::toggle(FlagId::AllNamespaces, "-A", "all namespaces (overrides -n)"),
    FlagDef::choice(FlagId::Output, "-o", "output format", OUTPUT_FORMATS),
    FlagDef::text(FlagId::Selector, "-l", "label selector, e.g. app=nginx"),
    FlagDef::toggle(FlagId::Watch, "--watch", "keep watching for changes"),
    FlagDef::text(FlagId::SortBy, "--sort-by", "sort by a JSONPath field, e.g. .metadata.creationTimestamp"),
];
static DESCRIBE_FLAGS: &[FlagDef] = &[FlagDef::NAMESPACE];
static LOGS_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::text(FlagId::Container, "-c", "container (default: the first one)"),
    FlagDef::toggle(FlagId::Follow, "-f", "follow the log stream"),
    FlagDef::text(FlagId::Tail, "--tail", "only the last N lines, e.g. 100"),
    FlagDef::text(FlagId::Since, "--since", "only newer than this, e.g. 5m"),
    FlagDef::toggle(FlagId::Previous, "--previous", "the previous (crashed) instance"),
];
static EXEC_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::text(FlagId::Container, "-c", "container (default: the first one)"),
    FlagDef::toggle_on(FlagId::Interactive, "-it", "interactive TTY (recommended)"),
];
static APPLY_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::text(FlagId::File, "-f", "manifest file (prefilled with your editor output)"),
    FlagDef::choice_equals(FlagId::DryRun, "--dry-run", "try it without changing anything", DRY_RUN_MODES),
];
static DELETE_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::toggle(FlagId::DeleteAll, "--all", "delete every matching object in the namespace"),
    FlagDef::equals(FlagId::GracePeriod, "--grace-period", "seconds before force-deleting, 0 = immediate"),
];
static EDIT_FLAGS: &[FlagDef] = &[FlagDef::NAMESPACE];
static TOP_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::toggle(FlagId::ShowContainers, "--containers", "show per-container usage"),
];
static PORT_FORWARD_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::positional(FlagId::Ports, "ports", "local:remote, e.g. 8080:80"),
];
static SCALE_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::equals(FlagId::Replicas, "--replicas", "target replica count"),
];
static ROLLOUT_STATUS_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::equals(FlagId::Timeout, "--timeout", "give up after this long, e.g. 5m"),
];
static ROLLOUT_RESTART_FLAGS: &[FlagDef] = &[FlagDef::NAMESPACE];
static ROLLOUT_HISTORY_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::equals(FlagId::Revision, "--revision", "show the details of one revision"),
];
static PATCH_FLAGS: &[FlagDef] = &[
    FlagDef::NAMESPACE,
    FlagDef::text_ml(FlagId::PatchBody, "-p", "patch body (JSON or YAML; | starts a multi-line block)"),
    FlagDef::choice_equals(FlagId::PatchType, "--type", "patch strategy", PATCH_TYPES),
];

/// The flag rows for an action, in display and emission order.
pub fn flags_for(a: KubectlAction) -> &'static [FlagDef] {
    match a {
        KubectlAction::Get => GET_FLAGS,
        KubectlAction::Describe => DESCRIBE_FLAGS,
        KubectlAction::Logs => LOGS_FLAGS,
        KubectlAction::Exec => EXEC_FLAGS,
        KubectlAction::Apply => APPLY_FLAGS,
        KubectlAction::Delete => DELETE_FLAGS,
        KubectlAction::Edit => EDIT_FLAGS,
        KubectlAction::Top => TOP_FLAGS,
        KubectlAction::PortForward => PORT_FORWARD_FLAGS,
        KubectlAction::Scale => SCALE_FLAGS,
        KubectlAction::RolloutStatus => ROLLOUT_STATUS_FLAGS,
        KubectlAction::RolloutRestart => ROLLOUT_RESTART_FLAGS,
        KubectlAction::RolloutHistory => ROLLOUT_HISTORY_FLAGS,
        KubectlAction::Patch => PATCH_FLAGS,
        KubectlAction::Custom => &[],
    }
}

// ------------------------------------------------------------------
// state

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum KubectlStage {
    Action,
    Kind,
    /// free-text resource word (the `other…` sentinel)
    KindOther,
    Name,
    Flags,
    /// typing a value for flag row i
    FlagValue(usize),
    /// picking a value for flag row i
    FlagEnum(usize),
    /// JSONPath helper over the -o row i
    JsonPath(usize),
    /// exec: the command after `--`
    Exec,
    /// free-form extra arguments
    Extra,
    /// custom action: the whole tail after `kubectl`
    Custom,
    Review,
}

/// The linear stage sequence for an action (sub-stages excluded).
pub fn pipeline(a: KubectlAction) -> &'static [KubectlStage] {
    match a {
        KubectlAction::Custom => &[
            KubectlStage::Action,
            KubectlStage::Custom,
            KubectlStage::Review,
        ],
        KubectlAction::Apply => &[
            KubectlStage::Action,
            KubectlStage::Flags,
            KubectlStage::Extra,
            KubectlStage::Review,
        ],
        KubectlAction::Exec => &[
            KubectlStage::Action,
            KubectlStage::Kind,
            KubectlStage::Name,
            KubectlStage::Flags,
            KubectlStage::Exec,
            KubectlStage::Review,
        ],
        _ => &[
            KubectlStage::Action,
            KubectlStage::Kind,
            KubectlStage::Name,
            KubectlStage::Flags,
            KubectlStage::Extra,
            KubectlStage::Review,
        ],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FlagValue {
    Off,
    Bool(bool),
    Text(String),
    Choice(String),
    /// bare JSONPath expression; the `jsonpath='…'` quoting is added at
    /// assembly time
    JsonPath(String),
}

#[derive(Clone, Debug)]
pub struct KubectlState {
    pub stage: KubectlStage,
    pub action: Option<KubectlAction>,
    pub kind: String,
    pub name: String,
    /// exec: the command after `--`
    pub exec_cmd: String,
    /// extra arguments appended verbatim
    pub extra_args: String,
    /// custom: the whole tail after `kubectl`
    pub custom_tail: String,
    /// parallel to `flags_for(action)`, index-aligned
    pub flag_values: Vec<FlagValue>,
    pub flag_sel: usize,
    /// selection in the Action / Kind / FlagEnum / template lists
    pub sub_sel: usize,
    /// shared scratch input (the ListModal pattern)
    pub input: String,
    /// char cursor into `input`
    pub cursor: usize,
    pub multiline: bool,
    pub review_scroll: u16,
    /// default for apply's -f, seeded by the app from the manifest being
    /// edited when the wizard opens
    pub apply_file_hint: String,
    /// kubectl context shown on the review screen (fetched once)
    pub context: Option<String>,
    pub context_checked: bool,
    pub kubectl_missing: bool,
    pub error: Option<String>,
}

impl KubectlState {
    pub fn blank() -> Self {
        KubectlState {
            stage: KubectlStage::Action,
            action: None,
            kind: String::new(),
            name: String::new(),
            exec_cmd: String::new(),
            extra_args: String::new(),
            custom_tail: String::new(),
            flag_values: Vec::new(),
            flag_sel: 0,
            sub_sel: 0,
            input: String::new(),
            cursor: 0,
            multiline: false,
            review_scroll: 0,
            apply_file_hint: String::new(),
            context: None,
            context_checked: false,
            kubectl_missing: false,
            error: None,
        }
    }

    /// Test constructor: an action already chosen, flags at their defaults.
    pub fn with_action(a: KubectlAction) -> Self {
        let mut s = KubectlState::blank();
        s.pick_action(a);
        s
    }

    /// Chooses the action, initializes the flag rows (default-on toggles on,
    /// apply's -f prefilled from the hint) and moves to the next stage.
    fn pick_action(&mut self, a: KubectlAction) {
        self.action = Some(a);
        self.flag_values = flags_for(a)
            .iter()
            .map(|d| {
                if d.default_on {
                    FlagValue::Bool(true)
                } else {
                    FlagValue::Off
                }
            })
            .collect();
        if a == KubectlAction::Apply && !self.apply_file_hint.is_empty() {
            if let Some(ix) = flags_for(a).iter().position(|d| d.id == FlagId::File) {
                self.flag_values[ix] = FlagValue::Text(self.apply_file_hint.clone());
            }
        }
        self.flag_sel = 0;
        // preselect the current kind if it is in the new action's list
        let kinds = kinds_for(a);
        self.sub_sel = kinds
            .iter()
            .position(|k| *k == self.kind.as_str())
            .unwrap_or(0);
        self.stage = pipeline(a)[1];
    }

    pub fn set_flag(&mut self, id: FlagId, v: FlagValue) {
        let Some(a) = self.action else { return };
        if let Some(ix) = flags_for(a).iter().position(|d| d.id == id) {
            self.flag_values[ix] = v;
        }
    }

    /// Index of the current stage in the action's linear pipeline; sub-stages
    /// count as their parent.
    fn linear_ix(&self) -> usize {
        let a = self.action.unwrap_or(KubectlAction::Get);
        let target = match self.stage {
            KubectlStage::KindOther => KubectlStage::Kind,
            KubectlStage::FlagValue(_) | KubectlStage::FlagEnum(_) | KubectlStage::JsonPath(_) => {
                KubectlStage::Flags
            }
            other => other,
        };
        pipeline(a)
            .iter()
            .position(|s| *s == target)
            .unwrap_or(0)
    }

    /// Enters a stage, seeding the shared input from the field it edits so
    /// going back and forth keeps what was typed.
    fn enter_stage(&mut self, s: KubectlStage) {
        match s {
            KubectlStage::Kind => {
                if let Some(a) = self.action {
                    let kinds = kinds_for(a);
                    self.sub_sel = kinds
                        .iter()
                        .position(|k| *k == self.kind.as_str())
                        .unwrap_or(0);
                }
            }
            KubectlStage::KindOther => {
                self.input = self.kind.clone();
                self.cursor = self.input.chars().count();
                self.multiline = false;
            }
            KubectlStage::Name => {
                self.input = self.name.clone();
                self.cursor = self.input.chars().count();
                self.multiline = false;
            }
            KubectlStage::Exec => {
                self.input = self.exec_cmd.clone();
                self.cursor = self.input.chars().count();
                self.multiline = self.input.contains('\n');
            }
            KubectlStage::Extra => {
                self.input = self.extra_args.clone();
                self.cursor = self.input.chars().count();
                self.multiline = false;
            }
            KubectlStage::Custom => {
                self.input = self.custom_tail.clone();
                self.cursor = self.input.chars().count();
                self.multiline = false;
            }
            KubectlStage::Flags => {
                let n = self.flag_values.len();
                self.flag_sel = self.flag_sel.min(n.saturating_sub(1));
            }
            KubectlStage::Review => {
                self.review_scroll = 0;
                if !self.context_checked {
                    self.fetch_context();
                }
            }
            _ => {}
        }
        self.error = None;
        self.stage = s;
    }

    fn next_stage(&mut self) {
        let a = self.action.unwrap_or(KubectlAction::Get);
        let p = pipeline(a);
        let ix = self.linear_ix();
        if ix + 1 < p.len() {
            self.enter_stage(p[ix + 1]);
        }
    }

    fn prev_stage(&mut self) {
        let a = self.action.unwrap_or(KubectlAction::Get);
        let p = pipeline(a);
        let ix = self.linear_ix();
        if ix > 0 {
            self.enter_stage(p[ix - 1]);
        }
    }

    /// The current kubectl context, for the review screen. Local and fast:
    /// kubectl only reads the kubeconfig; no cluster is contacted.
    fn fetch_context(&mut self) {
        self.context_checked = true;
        match std::process::Command::new("kubectl")
            .args(["config", "current-context"])
            .output()
        {
            Ok(out) if out.status.success() => {
                self.context = Some(String::from_utf8_lossy(&out.stdout).trim().to_string());
            }
            Ok(_) => self.context = None,
            Err(_) => self.kubectl_missing = true,
        }
    }

    /// Opens the value editor for flag row `i` (shared scratch input).
    fn open_flag_value(&mut self, i: usize) {
        let Some(a) = self.action else { return };
        let Some(def) = flags_for(a).get(i) else { return };
        let current = self.flag_values.get(i).cloned().unwrap_or(FlagValue::Off);
        let input = match &current {
            FlagValue::Text(v) | FlagValue::Choice(v) | FlagValue::JsonPath(v) => v.clone(),
            _ => String::new(),
        };
        let multiline =
            matches!(def.kind, FlagKind::Text { multiline: true, .. }) || input.contains('\n');
        self.input = input;
        self.cursor = self.input.chars().count();
        self.multiline = multiline;
        self.stage = KubectlStage::FlagValue(i);
    }

    /// Opens the enum picker for flag row `i`, preselecting the current value.
    fn open_flag_enum(&mut self, i: usize) {
        let Some(a) = self.action else { return };
        let Some(def) = flags_for(a).get(i) else { return };
        let FlagKind::Choice { values } = def.kind else { return };
        let current = self.flag_values.get(i).cloned().unwrap_or(FlagValue::Off);
        let cur_word = match &current {
            FlagValue::Choice(v) => v.as_str(),
            FlagValue::JsonPath(_) => JSONPATH_CHOICE,
            FlagValue::Text(_) => CUSTOM_CHOICE,
            _ => "",
        };
        self.sub_sel = values
            .iter()
            .position(|v| *v == cur_word)
            .unwrap_or(0)
            .min(values.len().saturating_sub(1));
        self.stage = KubectlStage::FlagEnum(i);
    }

    /// Commits the scratch input as flag row `i`'s value (empty clears).
    fn commit_flag_value(&mut self, i: usize) {
        let v = if self.multiline {
            self.input.trim_end().to_string()
        } else {
            self.input.trim().to_string()
        };
        self.flag_values[i] = if v.is_empty() { FlagValue::Off } else { FlagValue::Text(v) };
        self.multiline = false;
        self.input.clear();
        self.cursor = 0;
        self.stage = KubectlStage::Flags;
    }

    /// Commits a field edited through the shared input (per stage).
    /// Returns false when the stage refused the input (error set).
    fn commit_input(&mut self) -> bool {
        let v = if self.multiline {
            self.input.trim_end().to_string()
        } else {
            self.input.trim().to_string()
        };
        match self.stage {
            KubectlStage::KindOther => {
                if v.is_empty() {
                    self.error = Some("type the resource kind, e.g. cronjobs or clusters.postgresql.cnpg.io".into());
                    return false;
                }
                self.kind = v;
            }
            KubectlStage::Name => {
                let Some(a) = self.action else { return false };
                if v.is_empty() && name_required(a) {
                    self.error = Some(format!(
                        "'{}' needs a resource name — e.g. pod web-0",
                        a.word()
                    ));
                    return false;
                }
                self.name = v;
            }
            KubectlStage::Exec => {
                if v.is_empty() {
                    // allowed, but warned about on the review screen
                    self.exec_cmd.clear();
                } else {
                    self.exec_cmd = v;
                }
            }
            KubectlStage::Extra => self.extra_args = v,
            KubectlStage::Custom => {
                if v.is_empty() {
                    self.error = Some("type the command tail after kubectl".into());
                    return false;
                }
                self.custom_tail = v;
            }
            _ => return false,
        }
        self.next_stage();
        true
    }

    // -------------------------------------------------------------- keys

    /// Handles one key press; returns the side effect the app should run
    /// (copy / run / back-to-menu).
    pub fn on_key(&mut self, code: KeyCode) -> KOutcome {
        match self.stage {
            KubectlStage::Action => match code {
                KeyCode::Esc | KeyCode::Char('q') => KOutcome::Menu,
                KeyCode::Up => {
                    self.sub_sel = (self.sub_sel + ACTIONS.len() - 1) % ACTIONS.len();
                    KOutcome::None
                }
                KeyCode::Down => {
                    self.sub_sel = (self.sub_sel + 1) % ACTIONS.len();
                    KOutcome::None
                }
                KeyCode::Enter => {
                    let a = ACTIONS[self.sub_sel.min(ACTIONS.len() - 1)].action;
                    self.pick_action(a);
                    KOutcome::None
                }
                _ => KOutcome::None,
            },
            KubectlStage::Kind => {
                let Some(a) = self.action else { return KOutcome::Menu };
                let n = kinds_for(a).len().max(1);
                match code {
                    KeyCode::Char('q') => KOutcome::Menu,
                    KeyCode::Esc => {
                        self.enter_stage(KubectlStage::Action);
                        KOutcome::None
                    }
                    KeyCode::Up => {
                        self.sub_sel = (self.sub_sel + n - 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Down => {
                        self.sub_sel = (self.sub_sel + 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Enter => {
                        let kinds = kinds_for(a);
                        let sel = kinds.get(self.sub_sel.min(n - 1)).copied();
                        match sel {
                            Some(KIND_OTHER) => {
                                self.enter_stage(KubectlStage::KindOther);
                                KOutcome::None
                            }
                            Some(word) => {
                                self.kind = word.to_string();
                                self.next_stage();
                                KOutcome::None
                            }
                            None => KOutcome::None,
                        }
                    }
                    _ => KOutcome::None,
                }
            }
            KubectlStage::KindOther | KubectlStage::Name | KubectlStage::Exec
            | KubectlStage::Extra | KubectlStage::Custom => match code {
                KeyCode::Esc => {
                    self.prev_stage();
                    KOutcome::None
                }
                KeyCode::Tab if self.multiline => {
                    self.commit_input();
                    KOutcome::None
                }
                KeyCode::Enter if !self.multiline => {
                    self.commit_input();
                    KOutcome::None
                }
                // every other key (including 'q') types into the input
                _ => {
                    self.edit_text(code);
                    KOutcome::None
                }
            },
            KubectlStage::Flags => self.flags_key(code),
            KubectlStage::FlagValue(i) => {
                let i = i.min(self.flag_values.len().saturating_sub(1));
                match code {
                    KeyCode::Esc => {
                        self.multiline = false;
                        self.input.clear();
                        self.cursor = 0;
                        self.stage = KubectlStage::Flags;
                        KOutcome::None
                    }
                    KeyCode::Tab if self.multiline => {
                        self.commit_flag_value(i);
                        KOutcome::None
                    }
                    KeyCode::Enter if !self.multiline => {
                        self.commit_flag_value(i);
                        KOutcome::None
                    }
                    _ => {
                        self.edit_text(code);
                        KOutcome::None
                    }
                }
            }
            KubectlStage::FlagEnum(i) => {
                let i = i.min(self.flag_values.len().saturating_sub(1));
                let Some(a) = self.action else { return KOutcome::Menu };
                let values = match flags_for(a).get(i).map(|d| &d.kind) {
                    Some(FlagKind::Choice { values }) => *values,
                    _ => return KOutcome::None,
                };
                let n = values.len().max(1);
                match code {
                    KeyCode::Char('q') => KOutcome::Menu,
                    KeyCode::Esc => {
                        self.stage = KubectlStage::Flags;
                        KOutcome::None
                    }
                    KeyCode::Up => {
                        self.sub_sel = (self.sub_sel + n - 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Down => {
                        self.sub_sel = (self.sub_sel + 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Enter => match values.get(self.sub_sel.min(n - 1)) {
                        Some(&JSONPATH_CHOICE) => {
                            let cur = self.flag_values.get(i).cloned().unwrap_or(FlagValue::Off);
                            self.input = match cur {
                                FlagValue::JsonPath(v) => v,
                                _ => String::new(),
                            };
                            self.cursor = self.input.chars().count();
                            self.multiline = false;
                            self.sub_sel = 0;
                            self.stage = KubectlStage::JsonPath(i);
                            KOutcome::None
                        }
                        Some(&CUSTOM_CHOICE) => {
                            self.input.clear();
                            self.cursor = 0;
                            self.multiline = false;
                            self.stage = KubectlStage::FlagValue(i);
                            KOutcome::None
                        }
                        Some(word) => {
                            self.flag_values[i] = FlagValue::Choice(word.to_string());
                            self.stage = KubectlStage::Flags;
                            KOutcome::None
                        }
                        None => KOutcome::None,
                    },
                    _ => KOutcome::None,
                }
            }
            KubectlStage::JsonPath(i) => {
                let i = i.min(self.flag_values.len().saturating_sub(1));
                let n = JSONPATH_TEMPLATES.len().max(1);
                match code {
                    KeyCode::Char('q') => KOutcome::Menu,
                    KeyCode::Esc => {
                        self.multiline = false;
                        self.input.clear();
                        self.cursor = 0;
                        self.stage = KubectlStage::Flags;
                        KOutcome::None
                    }
                    KeyCode::Up => {
                        self.sub_sel = (self.sub_sel + n - 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Down => {
                        self.sub_sel = (self.sub_sel + 1) % n;
                        KOutcome::None
                    }
                    KeyCode::Enter | KeyCode::Char('t') => {
                        // insert the selected template at the cursor
                        let expr = JSONPATH_TEMPLATES[self.sub_sel.min(n - 1)].2;
                        let b = char_to_byte(&self.input, self.cursor);
                        self.input.insert_str(b, expr);
                        self.cursor += expr.chars().count();
                        KOutcome::None
                    }
                    KeyCode::Tab => {
                        let v = self.input.trim().to_string();
                        self.flag_values[i] = if v.is_empty() {
                            FlagValue::Off
                        } else {
                            FlagValue::JsonPath(v)
                        };
                        self.input.clear();
                        self.cursor = 0;
                        self.stage = KubectlStage::Flags;
                        KOutcome::None
                    }
                    _ => {
                        self.edit_text(code);
                        KOutcome::None
                    }
                }
            }
            KubectlStage::Review => match code {
                KeyCode::Char('q') => KOutcome::Menu,
                KeyCode::Esc => {
                    self.prev_stage();
                    KOutcome::None
                }
                KeyCode::Up => {
                    self.review_scroll = self.review_scroll.saturating_sub(1);
                    KOutcome::None
                }
                KeyCode::Down => {
                    self.review_scroll = self.review_scroll.saturating_add(1);
                    KOutcome::None
                }
                KeyCode::PageUp => {
                    self.review_scroll = self.review_scroll.saturating_sub(10);
                    KOutcome::None
                }
                KeyCode::PageDown => {
                    self.review_scroll = self.review_scroll.saturating_add(10);
                    KOutcome::None
                }
                KeyCode::Char('e') => {
                    // jump back to the flags when there are any
                    if let Some(a) = self.action {
                        if !flags_for(a).is_empty() {
                            self.enter_stage(KubectlStage::Flags);
                            return KOutcome::None;
                        }
                    }
                    self.prev_stage();
                    KOutcome::None
                }
                KeyCode::Char('c') | KeyCode::Enter => match command_text(self) {
                    Some(cmd) => KOutcome::Copy(cmd),
                    None => KOutcome::None,
                },
                KeyCode::Char('r') => match command_text(self) {
                    Some(cmd) => KOutcome::Run(cmd),
                    None => KOutcome::None,
                },
                _ => KOutcome::None,
            },
        }
    }

    /// The Flags stage: a list of flag rows, edited ListModal-style.
    fn flags_key(&mut self, code: KeyCode) -> KOutcome {
        let Some(a) = self.action else { return KOutcome::Menu };
        let n = self.flag_values.len().max(1);
        match code {
            KeyCode::Char('q') => KOutcome::Menu,
            KeyCode::Esc => {
                self.prev_stage();
                KOutcome::None
            }
            KeyCode::Up => {
                self.flag_sel = (self.flag_sel + n - 1) % n;
                KOutcome::None
            }
            KeyCode::Down => {
                self.flag_sel = (self.flag_sel + 1) % n;
                KOutcome::None
            }
            KeyCode::Tab | KeyCode::Right => {
                self.next_stage();
                KOutcome::None
            }
            KeyCode::Char('d') | KeyCode::Char('x') => {
                if let Some(v) = self.flag_values.get_mut(self.flag_sel.min(n - 1)) {
                    *v = FlagValue::Off;
                }
                KOutcome::None
            }
            KeyCode::Enter | KeyCode::Char('e') => {
                let i = self.flag_sel.min(n - 1);
                match flags_for(a).get(i).map(|d| &d.kind) {
                    Some(FlagKind::Toggle) => {
                        if let Some(FlagValue::Bool(b)) = self.flag_values.get_mut(i) {
                            *b = !*b;
                        } else {
                            self.flag_values[i] = FlagValue::Bool(true);
                        }
                        KOutcome::None
                    }
                    Some(FlagKind::Choice { .. }) => {
                        self.open_flag_enum(i);
                        KOutcome::None
                    }
                    Some(FlagKind::Text { .. }) => {
                        self.open_flag_value(i);
                        KOutcome::None
                    }
                    None => KOutcome::None,
                }
            }
            _ => KOutcome::None,
        }
    }

    /// Shared single/multi-line text editing (the TextModal mechanics):
    /// Left/Right/Home/End/Backspace/Delete/Char on a char cursor; `|` on an
    /// empty input starts block mode where Enter adds a line.
    fn edit_text(&mut self, code: KeyCode) {
        let multiline_capable = matches!(
            self.stage,
            KubectlStage::Exec | KubectlStage::FlagValue(_)
        );
        match code {
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => {
                if self.cursor < self.input.chars().count() {
                    self.cursor += 1;
                }
            }
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.input.chars().count(),
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    let b = char_to_byte(&self.input, self.cursor - 1);
                    self.input.remove(b);
                    self.cursor -= 1;
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.input.chars().count() {
                    let b = char_to_byte(&self.input, self.cursor);
                    self.input.remove(b);
                }
            }
            KeyCode::Enter if self.multiline => {
                let b = char_to_byte(&self.input, self.cursor);
                self.input.insert(b, '\n');
                self.cursor += 1;
            }
            KeyCode::Up if self.multiline => {
                self.cursor = move_cursor_line(&self.input, self.cursor, true);
            }
            KeyCode::Down if self.multiline => {
                self.cursor = move_cursor_line(&self.input, self.cursor, false);
            }
            KeyCode::Char('|') if !self.multiline
                && multiline_capable
                && self.input.is_empty() =>
            {
                self.multiline = true;
            }
            KeyCode::Char(c) => {
                let b = char_to_byte(&self.input, self.cursor);
                self.input.insert(b, c);
                self.cursor += 1;
            }
            _ => {}
        }
    }

    /// One-line hint for the footer of each stage.
    pub fn stage_hint(&self) -> &'static str {
        match self.stage {
            KubectlStage::Action => "↑↓ pick the action · Enter: choose · q: back to menu",
            KubectlStage::Kind => "↑↓ pick the resource kind · Enter: choose · Esc: back · q: menu",
            KubectlStage::KindOther => "type the resource kind (e.g. cronjobs) · Enter: continue · Esc: back",
            KubectlStage::Name => "type the resource name (empty lists all, where kubectl allows it) · Esc: back",
            KubectlStage::Flags => "↑↓ select · Enter/e: set or toggle · d: clear · Tab: next · Esc: back · q: menu",
            KubectlStage::FlagValue(_) => "type the value · Enter: save (empty clears) · Esc: discard · |: multi-line",
            KubectlStage::FlagEnum(_) => "↑↓ pick · Enter: choose (jsonpath… opens the helper) · Esc: back",
            KubectlStage::JsonPath(_) => "↑↓/Enter/t: insert template · Tab: save · Esc: discard · type to edit",
            KubectlStage::Exec => "the command runs inside the pod, added after -- · Enter: continue · Esc: back · |: multi-line",
            KubectlStage::Extra => "extra arguments appended verbatim (empty skips) · Enter: review · Esc: back",
            KubectlStage::Custom => "type the full command after kubectl · Enter: review · Esc: back",
            KubectlStage::Review => "showing the command — c/Enter: copy · r: run on the current context · e: edit flags · Esc: back · q: menu",
        }
    }
}

/// Side effects a key press can request from the app around the wizard.
pub enum KOutcome {
    None,
    Run(String),
    Copy(String),
    Menu,
}

// ------------------------------------------------------------------
// command assembly

/// Assembles the kubectl command from the wizard state.
/// `None` until an action is chosen. Pure: no terminal, no app access.
pub fn command_text(s: &KubectlState) -> Option<String> {
    let a = s.action?;
    let mut parts: Vec<String> = vec!["kubectl".to_string()];
    if a == KubectlAction::Custom {
        let t = s.custom_tail.trim();
        if !t.is_empty() {
            parts.push(t.to_string());
        }
        return Some(parts.join(" "));
    }
    for w in a.word().split_whitespace() {
        parts.push(w.to_string());
    }
    if !s.kind.is_empty() {
        parts.push(s.kind.clone());
    }
    if !s.name.is_empty() {
        parts.push(quote(&s.name));
    }
    let defs = flags_for(a);
    // -A suppresses -n
    let all_ns = defs
        .iter()
        .position(|d| d.id == FlagId::AllNamespaces)
        .map(|i| matches!(s.flag_values.get(i), Some(FlagValue::Bool(true))))
        .unwrap_or(false);
    // positional values first (port-forward's local:remote)
    for (i, d) in defs.iter().enumerate() {
        if !d.positional {
            continue;
        }
        if let Some(v) = flag_plain_value(s.flag_values.get(i)) {
            parts.push(quote(&v));
        }
    }
    for (i, d) in defs.iter().enumerate() {
        if d.positional {
            continue;
        }
        if d.id == FlagId::Namespace && all_ns {
            continue;
        }
        let value = match s.flag_values.get(i) {
            Some(FlagValue::Off) | Some(FlagValue::Bool(false)) | None => continue,
            Some(FlagValue::Bool(true)) => {
                parts.push(d.label.to_string());
                continue;
            }
            Some(other) => other,
        };
        match value {
            FlagValue::JsonPath(expr) => {
                let expr = expr.trim();
                if expr.is_empty() {
                    continue;
                }
                parts.push(d.label.to_string());
                parts.push(format!("jsonpath='{}'", escape_single(expr)));
            }
            FlagValue::Choice(x) | FlagValue::Text(x) => {
                let x = x.trim();
                if x.is_empty() {
                    continue;
                }
                if d.equals {
                    parts.push(format!("{}={}", d.label, quote(x)));
                } else {
                    parts.push(d.label.to_string());
                    parts.push(quote(x));
                }
            }
            _ => {}
        }
    }
    let extra = s.extra_args.trim();
    if !extra.is_empty() {
        parts.push(extra.to_string());
    }
    if a == KubectlAction::Exec {
        let cmd = s.exec_cmd.trim();
        if !cmd.is_empty() {
            parts.push("--".to_string());
            // each word is its own argv element: `ls /data` must exec `ls`
            // with the argument `/data`, not a binary named "ls /data".
            // Quote-aware split keeps a quoted `sh -c '…'` payload intact.
            for w in split_words(cmd) {
                parts.push(quote(&w));
            }
        }
    }
    Some(parts.join(" "))
}

/// Splits a typed command into words, honouring single/double quotes and
/// stripping them (the assembly re-quotes with its own rules).
fn split_words(s: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => quote = Some(c),
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        words.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
            },
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// Like [`command_text`] but slots the scratch input into the field the
/// current stage is editing — the live preview above every input.
pub fn command_text_live(s: &KubectlState) -> String {
    let mut t = s.clone();
    let input = s.input.clone();
    match s.stage {
        KubectlStage::KindOther => t.kind = input,
        KubectlStage::Name => t.name = input.trim().to_string(),
        KubectlStage::Exec => t.exec_cmd = input,
        KubectlStage::Extra => t.extra_args = input,
        KubectlStage::Custom => t.custom_tail = input,
        KubectlStage::FlagValue(i) | KubectlStage::JsonPath(i) => {
            if let Some(v) = t.flag_values.get_mut(i) {
                *v = if input.trim().is_empty() {
                    FlagValue::Off
                } else if s.stage == KubectlStage::JsonPath(i) {
                    FlagValue::JsonPath(input.trim().to_string())
                } else {
                    FlagValue::Text(input.trim_end().to_string())
                };
            }
        }
        _ => {}
    }
    command_text(&t).unwrap_or_default()
}

/// True when the flag row carrying `id` holds a non-empty text value.
fn flag_text_set(s: &KubectlState, a: KubectlAction, id: FlagId) -> bool {
    flags_for(a)
        .iter()
        .position(|d| d.id == id)
        .and_then(|i| s.flag_values.get(i))
        .map(|v| matches!(v, FlagValue::Text(x) if !x.trim().is_empty()))
        .unwrap_or(false)
}

/// Review-stage warnings: things kubectl would error out or misbehave on.
pub fn warnings(s: &KubectlState) -> Vec<String> {
    let mut out = Vec::new();
    let Some(a) = s.action else { return out };
    match a {
        KubectlAction::Delete => {
            let all = flags_for(a)
                .iter()
                .position(|d| d.id == FlagId::DeleteAll)
                .map(|i| matches!(s.flag_values.get(i), Some(FlagValue::Bool(true))))
                .unwrap_or(false);
            if s.name.trim().is_empty() && !all {
                out.push("no name and no --all: kubectl will refuse to delete".into());
            }
        }
        KubectlAction::Exec => {
            if s.exec_cmd.trim().is_empty() {
                out.push("no command given after -- : kubectl will error out".into());
            }
        }
        KubectlAction::PortForward => {
            let has_ports = flags_for(a)
                .iter()
                .enumerate()
                .any(|(i, d)| d.positional && flag_plain_value(s.flag_values.get(i)).is_some());
            if !has_ports {
                out.push("no local:remote ports given (e.g. 8080:80)".into());
            }
        }
        KubectlAction::Scale => {
            if !flag_text_set(s, a, FlagId::Replicas) {
                out.push("--replicas is empty: kubectl will error out".into());
            }
        }
        KubectlAction::Patch => {
            if !flag_text_set(s, a, FlagId::PatchBody) {
                out.push("no patch body given (-p)".into());
            }
        }
        KubectlAction::Apply => {
            if !flag_text_set(s, a, FlagId::File) {
                out.push("no -f file given: kubectl will wait for a manifest on stdin".into());
            }
        }
        _ => {}
    }
    out
}

/// The text of a flag value, if set (for Text/Choice/JsonPath rows).
fn flag_plain_value(v: Option<&FlagValue>) -> Option<String> {
    match v {
        Some(FlagValue::Text(x)) | Some(FlagValue::Choice(x)) => {
            let x = x.trim();
            (!x.is_empty()).then(|| x.to_string())
        }
        Some(FlagValue::JsonPath(x)) => {
            let x = x.trim();
            (!x.is_empty()).then(|| format!("jsonpath='{}'", escape_single(x)))
        }
        _ => None,
    }
}

/// Verbatim if every char is shell-safe; otherwise single-quoted with any
/// embedded quote escaped the shell way.
pub fn quote(s: &str) -> String {
    let safe = !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/' | '=' | ',' | '+' | '@' | '%')
        });
    if safe {
        s.to_string()
    } else {
        format!("'{}'", escape_single(s))
    }
}

/// Escapes single quotes for embedding inside a single-quoted shell word.
fn escape_single(s: &str) -> String {
    s.replace('\'', "'\\''")
}

// ------------------------------------------------------------------
// JSONPath helper content

/// Cheat-sheet rows for the JSONPath helper overlay.
pub const JSONPATH_CHEATSHEET: &[(&str, &str)] = &[
    (".x.y", "one field; write {.x.y} inside templates"),
    ("..x", "recursive descent: x at any depth"),
    ("[0]  [-1]", "array index, negative counts from the end"),
    ("[0:2]", "array slice"),
    ("[*]", "all elements of an array"),
    ("[?(@.k==\"v\")]", "filter: elements whose field k equals \"v\""),
    ("{range .items[*]}…{end}", "loop: emit one line per element"),
    ("{\"\\t\"} / {\"\\n\"}", "literal tab / newline in the output"),
];

/// (tag, purpose, expression) — Enter/t inserts the expression at the cursor.
pub const JSONPATH_TEMPLATES: &[(&str, &str, &str)] = &[
    ("one", "this pod's IP", "{.status.podIP}"),
    ("one", "this pod's phase", "{.status.phase}"),
    ("list", "all names, one per line", "{range .items[*]}{.metadata.name}{\"\\n\"}{end}"),
    ("list", "name + IP table", "{range .items[*]}{.metadata.name}{\"\\t\"}{.status.podIP}{\"\\n\"}{end}"),
    ("list", "pods on one node (edit NODE)", ".items[?(@.spec.nodeName==\"NODE\")].metadata.name"),
    ("one", "container restart counts", "{range .status.containerStatuses[*]}{.name}{\"\\t\"}{.restartCount}{\"\\n\"}{end}"),
    ("one", "container images", ".spec.containers[*].image"),
    ("one", "node conditions", "{range .status.conditions[*]}{.type}{\"=\"}{.status}{\"\\n\"}{end}"),
    ("one", "per-container resource requests", "{range .spec.containers[*]}{.name}{\"\\t\"}{.resources.requests}{\"\\n\"}{end}"),
    ("one", "per-container resource limits", "{range .spec.containers[*]}{.name}{\"\\t\"}{.resources.limits}{\"\\n\"}{end}"),
];

// ------------------------------------------------------------------
// delivery: clipboard and running

/// Pipes `text` into the platform clipboard helper. Tries, in order: pbcopy
/// (macOS), `xclip -selection clipboard`, `xsel --clipboard --input`.
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let attempts: &[(&str, &[&str])] = &[
        ("pbcopy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    let mut last = String::new();
    for (prog, args) in attempts {
        match std::process::Command::new(prog)
            .args(*args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                match child.wait() {
                    Ok(st) if st.success() => return Ok(()),
                    Ok(_) => last = format!("{prog} exited with an error"),
                    Err(e) => last = format!("{prog}: {e}"),
                }
            }
            Err(_) => last = format!("{prog} not available"),
        }
    }
    Err(format!(
        "no clipboard tool found (tried pbcopy, xclip, xsel): {last} — copy the command from the screen instead"
    ))
}

/// Suspends the TUI (back to the main screen, cooked terminal), runs the
/// command through `sh -c` with inherited stdio so interactive commands
/// like `exec -it` work, waits for the user to press Enter, then restores.
///
/// The caller must re-clear the terminal afterwards (`App::needs_clear`).
pub fn run_in_shell(cmd: &str) {
    let mut out = std::io::stdout();
    let _ = disable_raw_mode();
    let _ = execute!(out, LeaveAlternateScreen);
    let _ = out.flush();
    match std::process::Command::new("sh").arg("-c").arg(cmd).status() {
        Ok(_) => {}
        Err(e) => println!("could not run the command: {e}"),
    }
    print!("\n[crdforge] press Enter to return… ");
    let _ = out.flush();
    let mut buf = [0u8; 64];
    let _ = std::io::stdin().read(&mut buf); // canonical mode: waits for Enter
    let _ = enable_raw_mode();
    let _ = execute!(out, EnterAlternateScreen);
}

// ------------------------------------------------------------------
// cursor helpers (char-index math, the editors.rs idiom)

/// Byte offset of the `ci`-th char (clamped to the string length).
fn char_to_byte(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

/// Moves a char-index cursor up/down one line inside a multi-line input,
/// keeping the column when the target line is shorter.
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
    input[..target].chars().count()
}

// ------------------------------------------------------------------
// app wiring

use super::app::App;

impl App {
    /// Opens the kubectl builder from the menu.
    pub fn open_kubectl(&mut self) {
        let mut k = KubectlState::blank();
        // prefill apply's -f with whatever manifest the user is editing
        k.apply_file_hint = self.default_manifest_path();
        self.kubectl = Some(k);
        self.screen = Screen::Kubectl;
        self.message = None;
    }

    /// Keys of the kubectl builder screen.
    pub fn kubectl_key(&mut self, code: KeyCode) {
        let Some(mut k) = self.kubectl.take() else { return };
        // `f` toggles the layout — except in stages where it must type into
        // the input (kind, name, exec command, flag values, JSONPath)
        let text_stage = matches!(
            k.stage,
            KubectlStage::KindOther
                | KubectlStage::Name
                | KubectlStage::Exec
                | KubectlStage::Extra
                | KubectlStage::Custom
                | KubectlStage::FlagValue(_)
                | KubectlStage::JsonPath(_)
        );
        if code == KeyCode::Char('f') && !text_stage {
            self.toggle_wide();
            self.kubectl = Some(k);
            return;
        }
        match k.on_key(code) {
            KOutcome::None => {
                self.kubectl = Some(k);
            }
            KOutcome::Copy(cmd) => {
                let msg = match copy_to_clipboard(&cmd) {
                    Ok(()) => "✓ copied — paste it into your terminal".to_string(),
                    Err(e) => format!("copy failed: {e}"),
                };
                self.say(msg);
                self.kubectl = Some(k);
            }
            KOutcome::Run(cmd) => {
                run_in_shell(&cmd);
                self.needs_clear = true; // redraw cleanly after the shell
                self.kubectl = Some(k);
            }
            KOutcome::Menu => {
                self.screen = Screen::Menu;
                self.menu_sel = 0;
                self.menu_section = None;
                self.menu_search = None;
            }
        }
    }
}
