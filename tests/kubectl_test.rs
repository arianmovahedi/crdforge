//! Command assembly for the kubectl builder: pure functions, no terminal.
//! Every case asserts the exact string the review screen shows (and copies
//! or runs), so quoting and flag order regressions surface immediately.

use crdforge::tui::{
    command_text, command_text_live, kinds_for, quote, warnings, FlagId, FlagValue, KubectlAction,
    KubectlStage, KubectlState, ACTIONS, JSONPATH_TEMPLATES,
};

fn cmd(s: &KubectlState) -> String {
    command_text(s).expect("action chosen")
}

#[test]
fn exec_full_command_with_dash_dash() {
    let mut s = KubectlState::with_action(KubectlAction::Exec);
    s.kind = "pods".into();
    s.name = "web-0".into();
    s.set_flag(FlagId::Namespace, FlagValue::Text("prod".into()));
    s.set_flag(FlagId::Container, FlagValue::Text("sidecar".into()));
    // -it is default-on; keep it on
    s.exec_cmd = "ls /data".into();
    assert_eq!(cmd(&s), "kubectl exec pods web-0 -n prod -c sidecar -it -- ls /data");
}

#[test]
fn exec_without_command_omits_dash_dash() {
    let mut s = KubectlState::with_action(KubectlAction::Exec);
    s.kind = "pods".into();
    s.name = "web-0".into();
    // -it still defaults on
    assert_eq!(cmd(&s), "kubectl exec pods web-0 -it");
}

#[test]
fn exec_command_words_stay_separate_argv() {
    let mut s = KubectlState::with_action(KubectlAction::Exec);
    s.kind = "pods".into();
    s.name = "web-0".into();
    // `ls /data` must reach kubectl as two argv elements, not one quoted blob
    // (kubectl would otherwise look for a binary literally named "ls /data")
    s.exec_cmd = "ls /data".into();
    assert_eq!(cmd(&s), "kubectl exec pods web-0 -it -- ls /data");
}

#[test]
fn exec_quoted_payload_keeps_its_quotes() {
    let mut s = KubectlState::with_action(KubectlAction::Exec);
    s.kind = "pods".into();
    s.name = "web-0".into();
    // a user quoting an `sh -c` payload keeps it as one argument
    s.exec_cmd = "sh -c 'ls /data | head -3'".into();
    assert_eq!(
        cmd(&s),
        "kubectl exec pods web-0 -it -- sh -c 'ls /data | head -3'"
    );
}

#[test]
fn get_list_all_is_bare() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    assert_eq!(cmd(&s), "kubectl get pods");
}

#[test]
fn get_with_jsonpath_output() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    s.name = "web-0".into();
    s.set_flag(
        FlagId::Output,
        FlagValue::JsonPath("{.status.podIP}".into()),
    );
    assert_eq!(cmd(&s), "kubectl get pods web-0 -o jsonpath='{.status.podIP}'");
}

#[test]
fn jsonpath_with_embedded_single_quote_survives() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    // a filter expression containing a single-quoted string
    s.set_flag(
        FlagId::Output,
        FlagValue::JsonPath(r#"{.items[?(@.kind=='Pod')].name}"#.into()),
    );
    assert_eq!(
        cmd(&s),
        "kubectl get pods -o jsonpath='{.items[?(@.kind=='\\''Pod'\\'')].name}'"
    );
}

#[test]
fn label_selector_with_spaces_is_quoted() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    s.set_flag(FlagId::Selector, FlagValue::Text("app in (web, api)".into()));
    assert_eq!(cmd(&s), "kubectl get pods -l 'app in (web, api)'");
}

#[test]
fn all_namespaces_suppresses_namespace() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    s.set_flag(FlagId::Namespace, FlagValue::Text("prod".into()));
    s.set_flag(FlagId::AllNamespaces, FlagValue::Bool(true));
    assert_eq!(cmd(&s), "kubectl get pods -A");
}

#[test]
fn apply_prefilled_file_with_dry_run_choice() {
    let mut s = KubectlState::with_action(KubectlAction::Apply);
    s.set_flag(FlagId::File, FlagValue::Text("manifest.yaml".into()));
    s.set_flag(FlagId::Namespace, FlagValue::Text("prod".into()));
    s.set_flag(FlagId::DryRun, FlagValue::Choice("server".into()));
    assert_eq!(cmd(&s), "kubectl apply -n prod -f manifest.yaml --dry-run=server");
}

#[test]
fn port_forward_ports_are_positional() {
    let mut s = KubectlState::with_action(KubectlAction::PortForward);
    s.kind = "pods".into();
    s.name = "web-0".into();
    s.set_flag(FlagId::Ports, FlagValue::Text("8080:80".into()));
    assert_eq!(cmd(&s), "kubectl port-forward pods web-0 8080:80");
}

#[test]
fn scale_emits_equals_flag() {
    let mut s = KubectlState::with_action(KubectlAction::Scale);
    s.kind = "deployments".into();
    s.name = "api".into();
    s.set_flag(FlagId::Replicas, FlagValue::Text("5".into()));
    assert_eq!(cmd(&s), "kubectl scale deployments api --replicas=5");
}

#[test]
fn rollout_actions_are_two_words() {
    let mut s = KubectlState::with_action(KubectlAction::RolloutStatus);
    s.kind = "deployments".into();
    s.name = "api".into();
    s.set_flag(FlagId::Timeout, FlagValue::Text("5m".into()));
    assert_eq!(cmd(&s), "kubectl rollout status deployments api --timeout=5m");

    let mut s = KubectlState::with_action(KubectlAction::RolloutRestart);
    s.kind = "statefulsets".into();
    s.name = "web".into();
    assert_eq!(cmd(&s), "kubectl rollout restart statefulsets web");
}

#[test]
fn custom_tail_is_verbatim() {
    let mut s = KubectlState::with_action(KubectlAction::Custom);
    s.custom_tail = "auth can-i --list --as=system:serviceaccount:kube-system:foo".into();
    assert_eq!(
        cmd(&s),
        "kubectl auth can-i --list --as=system:serviceaccount:kube-system:foo"
    );
}

#[test]
fn patch_body_and_type() {
    let mut s = KubectlState::with_action(KubectlAction::Patch);
    s.kind = "deployments".into();
    s.name = "api".into();
    s.set_flag(FlagId::PatchBody, FlagValue::Text(r#"{"spec":{"replicas":3}}"#.into()));
    s.set_flag(FlagId::PatchType, FlagValue::Choice("merge".into()));
    assert_eq!(
        cmd(&s),
        r#"kubectl patch deployments api -p '{"spec":{"replicas":3}}' --type=merge"#
    );
}

#[test]
fn logs_follow_with_tail_and_previous() {
    let mut s = KubectlState::with_action(KubectlAction::Logs);
    s.kind = "pods".into();
    s.name = "web-0".into();
    s.set_flag(FlagId::Follow, FlagValue::Bool(true));
    s.set_flag(FlagId::Tail, FlagValue::Text("100".into()));
    s.set_flag(FlagId::Previous, FlagValue::Bool(true));
    assert_eq!(cmd(&s), "kubectl logs pods web-0 -f --tail 100 --previous");
}

#[test]
fn extra_args_land_after_flags() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    s.set_flag(FlagId::Watch, FlagValue::Bool(true));
    s.extra_args = "--field-selector spec.nodeName=node1".into();
    assert_eq!(cmd(&s), "kubectl get pods --watch --field-selector spec.nodeName=node1");
}

#[test]
fn command_text_live_reflects_typed_input() {
    let mut s = KubectlState::with_action(KubectlAction::Get);
    s.kind = "pods".into();
    // scratch input in the Name stage, not yet committed
    s.stage = KubectlStage::Name;
    s.input = "web-0".into();
    s.cursor = s.input.chars().count();
    assert_eq!(command_text_live(&s), "kubectl get pods web-0");
    // the committed field is what command_text assembles from
    assert_eq!(cmd(&s), "kubectl get pods");
}

#[test]
fn quote_only_escapes_when_needed() {
    assert_eq!(quote("web-0"), "web-0");
    assert_eq!(quote("a.b/c=d"), "a.b/c=d");
    assert_eq!(quote("two words"), "'two words'");
    assert_eq!(quote("it's"), "'it'\\''s'");
    assert_eq!(quote(""), "''");
}

#[test]
fn action_table_and_kinds_stay_sane() {
    // one row per action verb, each with a nonempty blurb
    assert_eq!(ACTIONS.len(), 15);
    for a in ACTIONS {
        assert!(!a.label.is_empty(), "{:?}", a.action);
        assert!(!a.blurb.is_empty(), "{}", a.label);
    }
    // get offers the shared kind list and ends with the free-text sentinel;
    // apply/custom take no kind; top offers only pods and nodes
    let get_kinds = kinds_for(KubectlAction::Get);
    assert!(get_kinds.contains(&"pods"));
    assert_eq!(get_kinds.last().copied(), Some("other…"));
    assert!(kinds_for(KubectlAction::Apply).is_empty());
    assert_eq!(kinds_for(KubectlAction::Top), &["pods", "nodes"]);
    // the JSONPath helper ships a usable set of templates
    assert!(JSONPATH_TEMPLATES.len() >= 8);
    for (_, _, expr) in JSONPATH_TEMPLATES {
        assert!(!expr.is_empty());
    }
}

#[test]
fn warnings_flag_the_rejected_commands() {
    // delete with neither a name nor --all
    let mut s = KubectlState::with_action(KubectlAction::Delete);
    s.kind = "pods".into();
    assert!(warnings(&s).iter().any(|w| w.contains("refuse")));
    s.name = "web-0".into();
    assert!(warnings(&s).is_empty());

    // exec without a command
    let mut s = KubectlState::with_action(KubectlAction::Exec);
    s.kind = "pods".into();
    s.name = "web-0".into();
    assert!(warnings(&s).iter().any(|w| w.contains("--")));
    s.exec_cmd = "ls".into();
    assert!(warnings(&s).is_empty());

    // port-forward without ports
    let mut s = KubectlState::with_action(KubectlAction::PortForward);
    s.kind = "pods".into();
    s.name = "web-0".into();
    assert!(!warnings(&s).is_empty());
    s.set_flag(FlagId::Ports, FlagValue::Text("8080:80".into()));
    assert!(warnings(&s).is_empty());

    // apply without -f would hang on stdin
    let mut s = KubectlState::with_action(KubectlAction::Apply);
    assert!(warnings(&s).iter().any(|w| w.contains("stdin")));
    s.set_flag(FlagId::File, FlagValue::Text("m.yaml".into()));
    assert!(warnings(&s).is_empty());
}

#[test]
fn blank_state_has_no_command() {
    let s = KubectlState::blank();
    assert!(command_text(&s).is_none());
}
