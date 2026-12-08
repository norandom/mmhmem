//! ZCode's functional check (zcode-native-setup design.md "Check for ZCode";
//! Requirements 5.1–5.3).
//!
//! 1–2. The registration is read back from the bytes of ZCode's settings file
//!    ([`Zcode::config_file`], `mcp.servers.mmhmem`) and started with the
//!    standard steps, the primary proof.
//! 3. ZCode's program is the desktop application, which setup must never
//!    start, so there is no command step. The result says that only the
//!    settings file was checked; the note follows the result line only when
//!    the check did not fail (as for Antigravity without `agy`).
//! 5. The config-load step reads ZCode's global switch: when the settings
//!    file says `features.mcp` is `false`, ZCode uses no server at all and
//!    the check fails as for an entry that is switched off.
//! 4. ZCode has no read-routing hook, so no sample runs.

use std::path::Path;

use serde_json::json;

use super::Zcode;
use crate::setup::agents::{AgentId, AgentRecord, CheckReport, Env};
use crate::setup::check::Registration;
use crate::setup::check::agent::{AgentFailure, StepResult, Steps, read_registration};
use crate::setup::edit::json as jedit;
use crate::setup::record::{CheckResult, CheckStep};

/// The server name mmhmem registers.
const NAME: &str = "mmhmem";

/// Where ZCode's global server switch lives.
const SWITCH: [&str; 2] = ["features", "mcp"];

/// Why there is no command step.
const NO_CLI: &str = "ZCode has no command that lists its servers, so only its settings file \
                     was checked";

pub(super) fn check(env: &Env, rec: &AgentRecord) -> CheckReport {
    let file = Zcode::config_file(env);
    let registration = read_registration(&file, |bytes| Registration::from_zcode_json(bytes, NAME));
    let mut steps = Steps::start(env, AgentId::Zcode, registration);
    let mut notes = Vec::new();
    if steps.ok() {
        steps.set(CheckStep::ConfigLoad, mcp_switch(&file));
        notes.push(NO_CLI);
    }
    let mut report = steps.finish(rec);
    if report.result != CheckResult::Fail {
        let label = AgentId::Zcode.label();
        let mut lines: Vec<String> = notes.iter().map(|n| format!("● {label} — {n}")).collect();
        lines.append(&mut report.notes);
        report.notes = lines;
    }
    report
}

/// Step 5: ZCode's settings file was read; it fails when ZCode's servers are
/// switched off altogether (`features.mcp` is `false`).
fn mcp_switch(file: &Path) -> StepResult {
    let off = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| jedit::get(&text, &SWITCH).ok().flatten())
        .is_some_and(|value| value == json!(false));
    if off {
        StepResult::Fail(AgentFailure::Disabled)
    } else {
        StepResult::Pass
    }
}
