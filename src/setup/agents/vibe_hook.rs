//! Vibe's read-routing hook element (vibe-read-hook, design.md "The hook
//! element" and "The command"; Requirements 2.1-2.5, 3.1 and 3.4).
//!
//! mmhmem owns one whole named element, [`HOOK_NAME`], of the top-level
//! `[[hooks]]` array of `~/.vibe/hooks.toml`: a `pre_tool` hook with a
//! matcher over Vibe's own read and shell tools — short or qualified,
//! and never an MCP tool, so `smart_read` itself never reaches it — a
//! command that runs the installed binary as `hook vibe`, and a 10
//! second timeout. `strict` is never written: a strict hook would
//! deny reads on failure, and Vibe must fail open like the other
//! harnesses. Other hooks are never touched; a missing file is created
//! with only mmhmem's element.
//!
//! **The command** (research.md §2) is one shell line: the POSIX form
//! on macOS and Linux and in Windows Git Bash, PowerShell's
//! call-operator form on Windows without a `bash.exe` Vibe could
//! resolve. A path with a control character, or not Unicode text, has
//! no safe form in either shell: the read hook is left out with the
//! problem [`AgentProblem::UnsafeBinaryPath`] and a recorded hook
//! element comes out of the plan (Requirement 3.4).

use std::path::Path;

use super::Vibe;
use crate::setup::agents::{AgentProblem, Env};
use crate::setup::edit::toml::element::HookEntry;
use crate::setup::record::{ElementMatcher, Os, Target, key_path, vibe_command};

/// mmhmem's hook name in Vibe's `hooks.toml`.
pub const HOOK_NAME: &str = "mmhmem-read-routing";

/// The top-level array Vibe loads its hooks from.
pub(super) const ARRAY: [&str; 1] = ["hooks"];

/// The keys mmhmem writes inside its hook element; a key the user adds
/// inside the element is not drift (Requirement 3.3).
pub const HOOK_KEYS: [&str; 5] = ["name", "type", "match", "command", "timeout"];

/// The tool-name matcher: Vibe's read and shell tools, short or
/// qualified, and no MCP tool (`mcp_<server>.<tool>`; research.md §1).
pub const HOOK_MATCHER: &str =
    r"re:^(file_system\.)?(read_file|bash|git_bash|powershell|process_start)$";

/// Seconds Vibe waits for the hook (the agents allow it 10 s).
pub const HOOK_TIMEOUT: f64 = 10.0;

/// Where Vibe looks for Git Bash's `bash.exe` on Windows after `PATH`
/// (research.md §2): the Git for Windows install folders.
const GIT_BASH: [&str; 2] = [
    r"C:\Program Files\Git\bin\bash.exe",
    r"C:\Program Files (x86)\Git\bin\bash.exe",
];

/// mmhmem's hook element in `file`; only [`HOOK_KEYS`] are its own keys.
pub fn hook_target(file: &Path) -> Target {
    Target::TomlArrayElement {
        file: file.to_path_buf(),
        key: key_path(&ARRAY).expect("static keys"),
        matcher: ElementMatcher::MmhmemReadHook,
        managed_keys: Some(key_path(&HOOK_KEYS).expect("static keys")),
    }
}

/// Whether a target is mmhmem's hook element in `hooks_file`.
pub fn is_hook_target(target: &Target, hooks_file: &Path) -> bool {
    matches!(&target, Target::TomlArrayElement { file, key, .. }
        if file == hooks_file && key.iter().any(|k| k.as_str() == "hooks"))
}

impl Vibe {
    /// The command of mmhmem's hook element (design.md "The command"):
    /// the binary as `hook vibe`, quoted for the shell Vibe runs hooks
    /// with on this host.
    fn hook_command(&self, env: &Env) -> Result<String, AgentProblem> {
        vibe_command(&self.binary, env.os(), git_bash(env)).map_err(|why| {
            AgentProblem::UnsafeBinaryPath {
                binary: self.binary.clone(),
                reason: why.reason(),
            }
        })
    }

    /// The element of mmhmem's hook (Requirement 2.1); the problem when
    /// its command cannot be written (Requirement 2.4).
    pub(super) fn hook_entry(&self, env: &Env) -> Result<HookEntry, AgentProblem> {
        Ok(HookEntry {
            name: HOOK_NAME.to_owned(),
            hook_type: "pre_tool".to_owned(),
            matcher: HOOK_MATCHER.to_owned(),
            command: self.hook_command(env)?,
            timeout: HOOK_TIMEOUT,
        })
    }
}

/// Whether Vibe can resolve a Git Bash `bash.exe` on this Windows host
/// (research.md §2): `bash` on `PATH`, then the Git for Windows
/// folders. Never probed on the other systems.
fn git_bash(env: &Env) -> bool {
    if env.os() != Os::Windows {
        return false;
    }
    env.find_program("bash").is_some() || GIT_BASH.iter().any(|p| std::path::Path::new(p).is_file())
}

#[cfg(test)]
#[path = "vibe_hook_tests.rs"]
mod tests;
