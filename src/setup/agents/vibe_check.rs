//! Vibe's functional check (vibe-native-setup design.md "Check for Vibe";
//! Requirements 4.1-4.3; vibe-read-hook Requirement 5 for the hook).
//!
//! 1-2. The registration is read back from the bytes of Vibe's settings
//!    file ([`Vibe::config_file`], mmhmem's element of `[[mcp_servers]]`)
//!    and started with the standard steps, the primary proof.
//! 3. Vibe has no command that lists its servers (`vibe mcp` only adds and
//!    removes; research.md §2), so there is no command step. The result
//!    says that only the settings file was checked; the note follows the
//!    result line only when the check did not fail (as for ZCode).
//! 4. With the read hook selected and recorded, the hook sample runs
//!    with a worker model and is skipped without one — Vibe fails open,
//!    so a dead hook blocks nothing and the report says it stays
//!    inactive ([`Steps::hook`], never `hook_always`). A selected hook
//!    that setup left out is named in the notes instead of sampled.
//! 5. The config-load step reads Vibe's global switch: when the settings
//!    file says `enable_mcp` is `false`, Vibe loads no server at all and
//!    the check fails as for an element that is switched off.

use std::path::Path;

use super::{Vibe, hook};
use crate::setup::agents::{AgentId, AgentRecord, CheckReport, Env};
use crate::setup::check::Registration;
use crate::setup::check::agent::{
    AgentFailure, StepResult, Steps, hook_selected, read_registration,
};
use crate::setup::edit::toml as tedit;
use crate::setup::record::{CheckResult, CheckStep, HookHarness};

/// The server name mmhmem registers.
const NAME: &str = "mmhmem";

/// Where Vibe's global server switch lives.
const SWITCH: [&str; 1] = ["enable_mcp"];

/// Why there is no command step.
const NO_CLI: &str = "Vibe has no command that lists its servers, so only its settings file \
                      was checked";

/// Why the hook sample was skipped although the read hook is selected.
const HOOK_LEFT_OUT: &str = "the read-routing hook was left out, so it was not checked";

pub(super) fn check(agent: &Vibe, env: &Env, rec: &AgentRecord) -> CheckReport {
    let file = Vibe::config_file(env);
    let registration = read_registration(&file, |bytes| Registration::from_vibe_toml(bytes, NAME));
    let mut steps = Steps::start(env, AgentId::Vibe, registration);
    let mut notes = Vec::new();
    if steps.ok() {
        steps.set(CheckStep::ConfigLoad, mcp_switch(&file));
        notes.push(NO_CLI);
    }
    if hook_selected(rec) {
        if hook_recorded(env, rec) {
            steps.hook(env, &agent.binary, HookHarness::Vibe);
        } else {
            notes.push(HOOK_LEFT_OUT);
        }
    }
    let mut report = steps.finish(rec);
    if report.result != CheckResult::Fail {
        let label = AgentId::Vibe.label();
        let mut lines: Vec<String> = notes.iter().map(|n| format!("● {label} — {n}")).collect();
        lines.append(&mut report.notes);
        report.notes = lines;
    }
    report
}

/// Step 5: Vibe's settings file was read; it fails when Vibe's servers are
/// switched off altogether (`enable_mcp` is `false`).
fn mcp_switch(file: &Path) -> StepResult {
    let off = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| tedit::get_item_json(&text, &SWITCH).ok().flatten())
        .is_some_and(|value| value == serde_json::json!(false));
    if off {
        StepResult::Fail(AgentFailure::Disabled)
    } else {
        StepResult::Pass
    }
}

/// Whether the record lists mmhmem's hook element in Vibe's hook file.
fn hook_recorded(env: &Env, rec: &AgentRecord) -> bool {
    let hooks = Vibe::hooks_file(env);
    rec.managed
        .iter()
        .any(|entry| hook::is_hook_target(&entry.target, &hooks))
}
