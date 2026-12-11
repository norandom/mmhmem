//! Tests of Vibe's functional check and of the registration reader
//! (vibe-native-setup task 4; Requirements 4.1–4.3). Temporary homes and
//! the fake MCP check; no command is ever run.

use std::path::PathBuf;

use super::Vibe;
use super::tests::toml_path;
use crate::setup::agents::check_tests::{Fx, fx, outcome, want};
use crate::setup::agents::doubles::Reply;
use crate::setup::agents::{Agent, AgentId, Feature};
use crate::setup::check::{CheckFailure, Registration, RegistrationError};
use crate::setup::record::{CheckResult, CheckStep, StepOutcome};

const BOTH: [Feature; 2] = [Feature::Mcp, Feature::Instructions];

/// The note that follows a passing result line.
const NOTE: &str = "Vibe has no command that lists its servers, so only its settings file was \
                    checked";

fn installed(features: &[Feature]) -> (Fx, Vibe) {
    let mut fx = fx();
    let agent = Vibe::new(&fx.bin);
    fx.install(&agent, &want(AgentId::Vibe, features));
    (fx, agent)
}

/// The settings file, as text.
fn config(fx: &Fx) -> String {
    std::fs::read_to_string(fx.home.home().join(".vibe").join("config.toml")).unwrap()
}

/// Rewrites `~/.vibe/config.toml` wholesale.
fn write_config(fx: &Fx, text: &str) {
    std::fs::write(fx.home.home().join(".vibe").join("config.toml"), text).unwrap();
}

#[test]
fn vibe_passes_from_its_settings_file_with_a_note_and_no_command_step() {
    let (fx, agent) = installed(&BOTH);
    let report = fx.check(&agent, &want(AgentId::Vibe, &BOTH));
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    // Ten tools: shunt-content-tool Req 6.1 added shunt_content; the
    // 2026-11-10 restore removed the batch summary tool.
    assert_eq!(report.line, "✔ Vibe — mmhmem connected, 10 tools");
    assert_eq!(report.notes, [format!("● Vibe — {NOTE}")]);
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
        "no program is started by the check"
    );
}

#[test]
fn the_hook_sample_runs_when_the_read_hook_is_recorded() {
    let with_hook = [Feature::Mcp, Feature::ReadHook];
    let (fx, agent) = installed(&with_hook);
    // The installed hook answers a redirect of the sample read.
    let threshold = crate::config::DEFAULT_SHUNT_MIN_LINES;
    let redirect = crate::hook::adapters::render(
        crate::hook::adapters::Harness::Vibe,
        &crate::hook::Decision::Redirect {
            lines: u64::from(threshold),
        },
        &std::path::Path::new("/work").join("mmhmem-sample.txt"),
        "unknown",
        threshold,
    );
    fx.home
        .runner
        .on("mmhmem", &["hook", "vibe"], vec![Reply::ok(&redirect)]);
    let report = fx.check(&agent, &want(AgentId::Vibe, &with_hook));
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    assert_eq!(outcome(&report, CheckStep::HookSample), StepOutcome::Pass);
    let call = fx.home.runner.calls().pop().expect("the hook ran");
    assert_eq!(call.program, fx.bin);
    assert_eq!(call.args, ["hook", "vibe"]);
    assert!(report.notes.contains(&format!("● Vibe — {NOTE}")));
}

#[test]
fn without_a_worker_model_the_hook_sample_is_skipped_and_stays_inactive() {
    let with_hook = [Feature::Mcp, Feature::ReadHook];
    let (fx, agent) = installed(&with_hook);
    let env = fx.home.env.with_worker_configured(false);
    let selection = want(AgentId::Vibe, &with_hook);
    let mut rec = fx
        .record
        .agents
        .get(&AgentId::Vibe)
        .cloned()
        .unwrap_or_default();
    for f in agent.features() {
        rec.features.insert(*f, selection.wants(AgentId::Vibe, *f));
    }
    let report = agent.check(&env, &rec);
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    assert_eq!(
        outcome(&report, CheckStep::HookSample),
        StepOutcome::Skipped
    );
    let inactive = report
        .notes
        .iter()
        .find(|n| n.contains("stays inactive"))
        .expect("the inactive note");
    assert!(inactive.starts_with("● Vibe — "), "{inactive}");
}

#[test]
fn a_read_hook_that_was_left_out_is_named_instead_of_sampled() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let report = fx.check(
        &agent,
        &want(AgentId::Vibe, &[Feature::Mcp, Feature::ReadHook]),
    );
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    assert_eq!(
        outcome(&report, CheckStep::HookSample),
        StepOutcome::Skipped
    );
    assert!(
        report.notes.contains(
            &"● Vibe — the read-routing hook was left out, so it was not checked".to_owned()
        ),
        "{:?}",
        report.notes
    );
}

#[test]
fn the_command_started_is_the_one_in_vibes_file() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let other = fx.home.bin().join("another-program");
    write_config(
        &fx,
        &format!(
            "[[mcp_servers]]\nname = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"{other}\", \
             \"--flag\"]\nargs = [\"stdio\"]\nenv = {{ \"A\" = \"b\" }}\ncwd = \"{home}\"\n",
            other = toml_path(&other),
            home = toml_path(fx.home.home())
        ),
    );
    let report = fx.check(&agent, &want(AgentId::Vibe, &[Feature::Mcp]));
    assert_eq!(report.result, CheckResult::Pass, "{}", report.line);
    let seen = fx.home.probe.seen();
    assert_eq!(seen[0].program, PathBuf::from(&other));
    assert_eq!(seen[0].args, ["--flag", "stdio"]);
    assert_eq!(seen[0].env_keys().collect::<Vec<_>>(), ["A"]);
    assert_eq!(seen[0].cwd.as_deref(), Some(fx.home.home()));
}

#[test]
fn servers_switched_off_in_vibe_fail_the_check_as_switched_off() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let selection = want(AgentId::Vibe, &[Feature::Mcp]);
    let seeded = config(&fx);
    // `enable_mcp` is a top-level key: it must sit before the first
    // `[[mcp_servers]]` header to be one.
    write_config(&fx, &format!("enable_mcp = false\n\n{seeded}"));
    let report = fx.check(&agent, &selection);
    assert_eq!(report.result, CheckResult::Fail);
    assert_eq!(
        report.line,
        "✘ Vibe — mmhmem is switched off in Vibe. What you can do: switch mmhmem on in \
         Vibe's settings, or run the installer again."
    );
    assert_eq!(outcome(&report, CheckStep::ConfigLoad), StepOutcome::Fail);
    assert!(
        report.notes.is_empty(),
        "no note after a failure: {:?}",
        report.notes
    );
    // A global switch that is on, absent, or another key's value keeps the
    // check passing.
    for head in [
        "enable_mcp = true\n\n",
        "\n",
        "active_model = \"mistral\"\n\n",
    ] {
        write_config(&fx, &format!("{head}{seeded}"));
        let report = fx.check(&agent, &selection);
        assert_eq!(report.result, CheckResult::Pass, "{head}: {}", report.line);
    }
}

#[test]
fn a_disabled_element_fails_before_any_server_is_started() {
    let (fx, agent) = installed(&[Feature::Mcp]);
    let seeded = config(&fx);
    // `disabled` sits inside mmhmem's element: the key after the header
    // belongs to it.
    write_config(&fx, &format!("{seeded}disabled = true\n"));
    let report = fx.check(&agent, &want(AgentId::Vibe, &[Feature::Mcp]));
    assert_eq!(report.result, CheckResult::Fail);
    assert!(
        report.line.starts_with(
            "✘ Vibe — mmhmem did not start: mmhmem is switched off in the agent's \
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
    let report = fx.check(&agent, &want(AgentId::Vibe, &[Feature::Mcp]));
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
    let agent = Vibe::new(&fx.bin);
    let notes = want(AgentId::Vibe, &[Feature::Instructions]);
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
fn the_vibe_reader_takes_a_list_or_a_string_command_with_the_other_keys() {
    let toml = |element: &str| format!("[[mcp_servers]]\n{element}\n");
    let list = Registration::from_vibe_toml(
        toml("name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\", \"--flag\"]\nargs = [\"stdio\"]\nenv = { \"A\" = \"b\" }\ncwd = \"/tmp\"").as_bytes(),
        "mmhmem",
    );
    let list = list.expect("a list command names the program first");
    assert_eq!(
        (
            list.program.to_path_buf(),
            list.args.clone(),
            list.cwd.clone()
        ),
        (
            PathBuf::from("mmhmem"),
            vec!["--flag".to_owned(), "stdio".to_owned()],
            Some(PathBuf::from("/tmp"))
        )
    );
    assert_eq!(list.env_keys().collect::<Vec<_>>(), ["A"]);
    let string = Registration::from_vibe_toml(
        toml("name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = \"mmhmem\"").as_bytes(),
        "mmhmem",
    );
    let string = string.expect("a string command is taken as it stands");
    assert_eq!(
        (string.program.to_path_buf(), string.args.clone()),
        (PathBuf::from("mmhmem"), Vec::<String>::new())
    );
}

#[test]
fn the_vibe_reader_accepts_nothing_else() {
    let toml = |element: &str| format!("[[mcp_servers]]\n{element}\n");
    for (element, error) in [
        // Vibe cannot load an element without its transport.
        (
            "name = \"mmhmem\"\ncommand = [\"mmhmem\"]",
            RegistrationError::BadField("transport"),
        ),
        (
            "name = \"mmhmem\"\ntransport = \"streamable-http\"\nurl = \"https://e.com/mcp\"",
            RegistrationError::NotLocal,
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"",
            RegistrationError::NoCommand,
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = []",
            RegistrationError::NoCommand,
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = \"\"",
            RegistrationError::NoCommand,
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [1]",
            RegistrationError::BadField("command"),
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\"]\nargs = \"stdio\"",
            RegistrationError::BadField("args"),
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\"]\nenv = { \"A\" = 1 }",
            RegistrationError::BadField("env"),
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\"]\ndisabled = true",
            RegistrationError::Disabled,
        ),
        (
            "name = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\"]\ndisabled = \"yes\"",
            RegistrationError::BadField("disabled"),
        ),
    ] {
        assert_eq!(
            Registration::from_vibe_toml(toml(element).as_bytes(), "mmhmem"),
            Err(error),
            "{element}"
        );
    }
    // Another name, an absent array, invalid TOML and invalid text.
    assert_eq!(
        Registration::from_vibe_toml(
            toml("name = \"other\"\ntransport = \"stdio\"\ncommand = [\"mmhmem\"]").as_bytes(),
            "mmhmem"
        ),
        Err(RegistrationError::Missing)
    );
    assert_eq!(
        Registration::from_vibe_toml(b"active_model = \"mistral\"\n", "mmhmem"),
        Err(RegistrationError::Missing)
    );
    assert_eq!(
        Registration::from_vibe_toml(b"not = toml\n", "mmhmem"),
        Err(RegistrationError::Unreadable)
    );
    assert_eq!(
        Registration::from_vibe_toml(b"\xff\xfe", "mmhmem"),
        Err(RegistrationError::Unreadable)
    );
}
