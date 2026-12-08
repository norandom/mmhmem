//! Tests of ZCode's functional check and of the registration reader
//! (zcode-native-setup task 6; Requirements 5.1–5.3). Temporary homes and the
//! fake MCP check; no command is ever run.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::Zcode;
use crate::setup::agents::check_tests::{Fx, fx, outcome, want};
use crate::setup::agents::{AgentId, Feature};
use crate::setup::check::{CheckFailure, Registration, RegistrationError};
use crate::setup::record::{CheckResult, CheckStep, StepOutcome};

const BOTH: [Feature; 2] = [Feature::Mcp, Feature::Instructions];

/// The note that follows a passing result line.
const NOTE: &str = "ZCode has no command that lists its servers, so only its settings file was \
                    checked";

fn installed(features: &[Feature]) -> (Fx, Zcode) {
    let mut fx = fx();
    let agent = Zcode::new(&fx.bin);
    fx.install(&agent, &want(AgentId::Zcode, features));
    (fx, agent)
}

/// Rewrites `~/.zcode/cli/config.json` from `edit` on its current value.
fn edit_config(fx: &Fx, edit: impl FnOnce(&mut Value)) {
    let file = fx
        .home
        .home()
        .join(".zcode")
        .join("cli")
        .join("config.json");
    let mut value: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    edit(&mut value);
    let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
    std::fs::write(file, text).unwrap();
}

#[test]
fn zcode_passes_from_its_settings_file_with_a_note_and_no_command_step() {
    let (fx, agent) = installed(&BOTH);
    let report = fx.check(&agent, &want(AgentId::Zcode, &BOTH));
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    // Ten tools: shunt-content-tool Req 6.1 added shunt_content; the
    // 2026-11-10 restore removed the batch summary tool.
    assert_eq!(report.line, "✔ ZCode — mmhmem connected, 10 tools");
    assert_eq!(report.notes, [format!("● ZCode — {NOTE}")]);
    assert!(report.pending.is_empty(), "only a new session is left");
    assert_eq!(
        outcome(&report, CheckStep::AgentCommand),
        StepOutcome::Skipped
    );
    assert_eq!(
        outcome(&report, CheckStep::HookSample),
        StepOutcome::Skipped
    );
    assert_eq!(outcome(&report, CheckStep::ConfigLoad), StepOutcome::Pass);
    assert_eq!(
        fx.home.probe.seen(),
        [Registration::new(&fx.bin, &["stdio"])]
    );
    assert!(
        fx.home.runner.calls().is_empty(),
        "ZCode's program is never started"
    );
}

#[test]
fn the_command_started_is_the_one_in_zcodes_file() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let other = fx.home.bin().join("another-program");
    edit_config(&fx, |value| {
        value["mcp"]["servers"]["mmhmem"] = json!({
            "command": other.to_string_lossy(),
            "args": ["stdio", "--flag"],
            "env": {"A": "b"},
            "cwd": fx.home.home().to_string_lossy(),
        });
    });
    let report = fx.check(&agent, &want(AgentId::Zcode, &[Feature::Mcp]));
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    let seen = fx.home.probe.seen();
    assert_eq!(seen[0].program, PathBuf::from(&other));
    assert_eq!(seen[0].args, ["stdio", "--flag"]);
    assert_eq!(seen[0].env_keys().collect::<Vec<_>>(), ["A"]);
    assert_eq!(seen[0].cwd.as_deref(), Some(fx.home.home()));
}

#[test]
fn servers_switched_off_in_zcode_fail_the_check_as_switched_off() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let selection = want(AgentId::Zcode, &[Feature::Mcp]);
    edit_config(&fx, |value| value["features"] = json!({"mcp": false}));
    let report = fx.check(&agent, &selection);
    assert_eq!(report.result, CheckResult::Fail);
    assert_eq!(
        report.line,
        "✘ ZCode — mmhmem is switched off in ZCode. What you can do: switch mmhmem on in \
         ZCode's settings, or run the installer again."
    );
    assert_eq!(outcome(&report, CheckStep::ConfigLoad), StepOutcome::Fail);
    assert!(
        report.notes.is_empty(),
        "no note after a failure: {:?}",
        report.notes
    );
    for features in [json!({"mcp": true}), json!({}), json!({"skill": false})] {
        edit_config(&fx, |value| value["features"] = features.clone());
        let report = fx.check(&agent, &selection);
        assert_eq!(
            report.result,
            CheckResult::Pass,
            "{features}: {}",
            report.line
        );
    }
}

#[test]
fn a_disabled_entry_fails_before_any_server_is_started() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    edit_config(&fx, |value| {
        value["mcp"]["servers"]["mmhmem"]["enabled"] = json!(false)
    });
    let report = fx.check(&agent, &want(AgentId::Zcode, &[Feature::Mcp]));
    assert_eq!(report.result, CheckResult::Fail);
    assert!(
        report.line.starts_with(
            "✘ ZCode — mmhmem did not start: mmhmem is switched off in the agent's \
                          settings."
        ),
        "{}",
        report.line
    );
    assert_eq!(outcome(&report, CheckStep::Registration), StepOutcome::Fail);
    assert!(fx.home.probe.seen().is_empty());
    assert!(report.notes.is_empty(), "{:?}", report.notes);
}

#[test]
fn a_server_that_does_not_answer_carries_no_note() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    fx.home.probe.fail_with(Some(CheckFailure::NoAnswer {
        step: CheckStep::Handshake,
        seconds: 20,
    }));
    let report = fx.check(&agent, &want(AgentId::Zcode, &[Feature::Mcp]));
    assert_eq!(report.result, CheckResult::Fail);
    assert_eq!(
        outcome(&report, CheckStep::AgentCommand),
        StepOutcome::Skipped
    );
    assert!(report.notes.is_empty(), "{:?}", report.notes);
}

#[test]
fn an_instruction_file_alone_is_not_checked_as_a_registration() {
    let mut fx = fx();
    let agent = Zcode::new(&fx.bin);
    let notes = want(AgentId::Zcode, &[Feature::Instructions]);
    fx.install(&agent, &notes);
    let report = fx.check(&agent, &notes);
    assert_eq!(report.result, CheckResult::Fail);
    assert!(
        report
            .line
            .contains("the agent's settings have no entry for mmhmem")
    );
    assert!(fx.home.probe.seen().is_empty());
}

#[test]
fn the_zcode_reader_accepts_what_zcode_loads_and_nothing_else() {
    let bytes =
        |value: Value| serde_json::to_vec(&json!({"mcp": {"servers": {"mmhmem": value}}})).unwrap();
    let bare = Registration::from_zcode_json(&bytes(json!({"command": "mmhmem"})), "mmhmem");
    let bare = bare.expect("the type is inferred from the command");
    assert_eq!(
        (bare.program.to_path_buf(), bare.args.clone()),
        (PathBuf::from("mmhmem"), vec![])
    );
    for (value, error) in [
        (
            json!({"url": "https://example.com/mcp"}),
            RegistrationError::NoCommand,
        ),
        (
            json!({"type": "http", "url": "https://example.com/mcp"}),
            RegistrationError::NotLocal,
        ),
        (
            json!({"type": "sse", "url": "https://example.com/mcp"}),
            RegistrationError::NotLocal,
        ),
        (
            json!({"type": "stdio", "command": ["mmhmem", "stdio"]}),
            RegistrationError::BadField("command"),
        ),
        (json!({"command": ""}), RegistrationError::NoCommand),
        (
            json!({"command": "mmhmem", "args": "stdio"}),
            RegistrationError::BadField("args"),
        ),
        (
            json!({"command": "mmhmem", "env": {"A": 1}}),
            RegistrationError::BadField("env"),
        ),
        (
            json!({"command": "mmhmem", "enabled": false}),
            RegistrationError::Disabled,
        ),
        (
            json!({"command": "mmhmem", "enabled": "yes"}),
            RegistrationError::BadField("enabled"),
        ),
    ] {
        assert_eq!(
            Registration::from_zcode_json(&bytes(value.clone()), "mmhmem"),
            Err(error),
            "{value}"
        );
    }
    assert_eq!(
        Registration::from_zcode_json(br#"{"mcp": {"servers": {}}}"#, "mmhmem"),
        Err(RegistrationError::Missing)
    );
    assert_eq!(
        Registration::from_zcode_json(b"\xff\xfe", "mmhmem"),
        Err(RegistrationError::Unreadable)
    );
}
