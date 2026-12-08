//! ZCode, the Z.ai coding agent (zcode-native-setup, design.md "ZCode
//! agent").
//!
//! - **Detection** (Requirement 3): ZCode's own folders (`~/.zcode/cli`,
//!   `~/.zcode/v2`), the two files setup writes, or the `zcode` program on
//!   `PATH`. That program is the desktop application: starting it opens a
//!   window, so it is never run and there is no version.
//! - **MCP** (Requirement 1): the leaf keys `type`, `command` and `args` of
//!   `mcp.servers.mmhmem` in `~/.zcode/cli/config.json`, the settings file
//!   ZCode loads. ZCode checks an entry against a strict list of keys and
//!   skips the server on any other key (research.md "The server entry schema
//!   is strict"); these three are on the list. The file can hold other
//!   servers' secrets, so its diff is hidden; it keeps its permissions.
//! - **Fallback guard** (Requirement 4): ZCode reads `~/.agents/mcp.json`
//!   only while its settings file lists no server. When that file holds
//!   servers today, nothing is written for ZCode and
//!   [`AgentProblem::McpFallbackHidden`] says why.
//! - **Instructions** (Requirement 2): the `routing` section in
//!   `~/.zcode/AGENTS.md`, the instruction file ZCode loads for every
//!   workspace. Both features are on by default.
//! - **Removal** (Requirement 6): from the record's entries only, one
//!   feature at a time; a file that no longer parses is left alone.
//! - **Check** (`zcode_check.rs`): from the settings file's bytes. The
//!   planned entries are in `zcode_plan.rs`.

use std::path::{Path, PathBuf};

use super::{
    Agent, AgentId, AgentProblem, AgentRecord, CheckReport, Detection, Env, Feature, Selection,
};
use crate::setup::plan::Change;

#[path = "zcode_check.rs"]
mod check;
#[path = "zcode_plan.rs"]
mod plan;
use crate::setup::edit::markdown::routing;
use crate::setup::record::{Scope, Target, key_path};
use crate::setup::ui::text::changes::{self as say};

const ID: AgentId = AgentId::Zcode;
const SCOPE: Scope = Scope::Agent(ID);

/// The features in menu order.
const FEATURES: [Feature; 2] = [Feature::Mcp, Feature::Instructions];

/// The ZCode program (the desktop application; looked up, never started).
const PROGRAM: &str = "zcode";

/// ZCode's own folders under `~/.zcode` that show it is installed.
const FOLDERS: [&str; 2] = ["cli", "v2"];

const ENTRY: [&str; 3] = ["mcp", "servers", "mmhmem"];
/// The keys mmhmem writes inside its entry.
const MANAGED: [&str; 3] = ["type", "command", "args"];

/// The ZCode integration.
#[derive(Debug, Clone)]
pub struct Zcode {
    /// The installed mmhmem binary ZCode starts.
    pub binary: PathBuf,
}

impl Zcode {
    /// The ZCode integration for the installed `binary`.
    pub fn new(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    fn zcode_dir(env: &Env) -> PathBuf {
        env.home().join(".zcode")
    }

    /// ZCode's settings file, `~/.zcode/cli/config.json`.
    pub fn config_file(env: &Env) -> PathBuf {
        Self::zcode_dir(env).join("cli").join("config.json")
    }

    /// ZCode's instruction file for every workspace, `~/.zcode/AGENTS.md`.
    pub fn instructions_file(env: &Env) -> PathBuf {
        Self::zcode_dir(env).join("AGENTS.md")
    }

    /// The shared server file ZCode reads while its settings file lists no
    /// server, `~/.agents/mcp.json`.
    pub fn fallback_file(env: &Env) -> PathBuf {
        env.home().join(".agents").join("mcp.json")
    }

    /// ZCode's folders and files that exist: `cli` and `v2` first, then the
    /// settings file and the instruction file.
    fn marks(env: &Env) -> impl Iterator<Item = PathBuf> {
        let folders = FOLDERS
            .iter()
            .map(|folder| Self::zcode_dir(env).join(folder))
            .filter(|dir| dir.is_dir());
        let files = [Self::config_file(env), Self::instructions_file(env)]
            .into_iter()
            .filter(|file| file.is_file());
        folders.chain(files)
    }
}

/// mmhmem's server entry in `file`; only [`MANAGED`] are its own keys.
fn mcp_target(file: &Path) -> Target {
    Target::JsonEntry {
        file: file.to_path_buf(),
        pointer: key_path(&ENTRY).expect("static keys"),
        managed_keys: Some(key_path(&MANAGED).expect("static keys")),
    }
}

/// mmhmem's `routing` section in `file`.
fn instructions_target(file: &Path) -> Target {
    Target::MarkdownSection {
        file: file.to_path_buf(),
        section: routing(),
    }
}

/// The feature a recorded entry belongs to.
fn feature_of(target: &Target) -> Option<Feature> {
    match target {
        Target::JsonEntry { .. } => Some(Feature::Mcp),
        Target::MarkdownSection { .. } => Some(Feature::Instructions),
        _ => None,
    }
}

impl Agent for Zcode {
    fn id(&self) -> AgentId {
        ID
    }

    /// Found when a `zcode` program is on `PATH` (never started) or one of
    /// ZCode's own folders or files exists; there is no version.
    fn detect(&self, env: &Env) -> Detection {
        let mut paths: Vec<PathBuf> = env.find_program(PROGRAM).into_iter().collect();
        paths.extend(Self::marks(env));
        if paths.is_empty() {
            tracing::debug!(
                "{PROGRAM} is not on PATH and none of {}, {} or {} exists",
                FOLDERS.join(", "),
                Self::config_file(env).display(),
                Self::instructions_file(env).display()
            );
            return Detection::NotFound {
                reason: say::not_installed(ID.label()),
            };
        }
        Detection::Found {
            version: None,
            paths,
        }
    }

    fn features(&self) -> &'static [Feature] {
        &FEATURES
    }

    /// Shared memory and agent instructions: ZCode has no read-routing
    /// hook, so the instructions are what tells it to use mmhmem
    /// (Requirement 2.4).
    fn default_features(&self) -> Vec<Feature> {
        FEATURES.to_vec()
    }

    /// The entry of each selected feature, then the recorded entries of the
    /// others taken out (Requirement 6.1).
    fn plan(
        &self,
        env: &Env,
        want: &Selection,
        rec: Option<&AgentRecord>,
    ) -> Result<Vec<Change>, AgentProblem> {
        let mut planner = plan::Planner::new(rec);
        for feature in FEATURES {
            if want.wants(ID, feature) {
                let draft = match feature {
                    Feature::Mcp => self.mcp_change(&mut planner.chain, env)?,
                    _ => self.instructions_change(&mut planner.chain, env)?,
                };
                planner.put(draft);
                continue;
            }
            let entries = rec.map_or(&[][..], |r| r.managed.as_slice());
            for entry in entries
                .iter()
                .filter(|e| feature_of(&e.target) == Some(feature))
            {
                planner.remove(entry)?;
            }
        }
        Ok(planner.chain.into_changes())
    }

    fn check(&self, env: &Env, rec: &AgentRecord) -> CheckReport {
        check::check(env, rec)
    }

    /// Takes both entries out; everything else in ZCode's files stays as it
    /// was. A file that no longer parses is left alone.
    fn plan_remove(&self, _env: &Env, rec: &AgentRecord) -> Vec<Change> {
        let mut planner = plan::Planner::new(Some(rec));
        for entry in &rec.managed {
            let _ = planner.remove(entry);
        }
        planner.chain.into_changes()
    }
}

#[cfg(test)]
#[path = "zcode_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "zcode_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "zcode_check_tests.rs"]
mod check_tests;
