//! Mistral Vibe — the Vibe CLI and Vibe Desktop, which share one home
//! (vibe-native-setup, design.md "Vibe agent"; vibe-read-hook for the
//! read hook and the skill).
//!
//! - **Detection** (vibe-native-setup Requirement 3): the `vibe`
//!   program on `PATH` (asked for its version with `--version`, the
//!   only invocation, because a bare `vibe` opens the terminal app) or
//!   Vibe's own marks in its home (`VIBE_HOME`, or `~/.vibe`): the
//!   `logs` folder and the `config.toml`, `vibehistory` and
//!   `trusted_folders.toml` files. The CLI and the Desktop share the
//!   home (research.md §1), so one set of marks covers both.
//! - **MCP** (vibe-native-setup Requirement 1): mmhmem's element of
//!   the `[[mcp_servers]]` array of tables in `~/.vibe/config.toml`,
//!   the settings file both apps load. The managed keys are `name`,
//!   `transport`, `command` and `args`; `command` is a list, which
//!   Vibe starts verbatim (a string would be split like a shell line,
//!   so a path with spaces could not be written; research.md §3). The
//!   file can hold other servers' secrets, so its diff is hidden; it
//!   keeps its permissions.
//! - **Read hook** (vibe-read-hook Requirement 2): mmhmem's
//!   `mmhmem-read-routing` element of the `[[hooks]]` array of
//!   `~/.vibe/hooks.toml` (`vibe_hook.rs`), a `pre_tool` hook Vibe
//!   fails open on.
//! - **Skill** (vibe-read-hook Requirement 4): the whole owned file
//!   `~/.vibe/skills/unified-memory/SKILL.md`.
//! - **Instructions** (vibe-native-setup Requirement 2): the `routing`
//!   section in `~/.vibe/AGENTS.md`, the instruction file Vibe loads
//!   for every workspace. All four features are on by default, as the
//!   first Vibe spec set its two (its Requirement 2.4).
//! - **Removal** (vibe-native-setup Requirement 5, vibe-read-hook
//!   Requirement 3.2): from the record's entries only, one feature at
//!   a time; each element goes whole, the way `vibe mcp remove` takes
//!   a server (Vibe refuses its whole settings file while any one
//!   element is invalid, and skips a hook element with a missing
//!   field; research.md §3). A file that no longer parses is left
//!   alone.
//! - **Check** (`vibe_check.rs`): from the settings file's bytes, plus
//!   the hook sample when the read hook is on. The planned entries are
//!   in `vibe_plan.rs`.

use std::path::{Path, PathBuf};

use super::{
    Agent, AgentId, AgentProblem, AgentRecord, CheckReport, Detection, Env, Feature, Invocation,
    Selection,
};
#[path = "vibe_check.rs"]
mod check;
#[path = "vibe_hook.rs"]
mod hook;
#[path = "vibe_plan.rs"]
mod plan;
use crate::setup::edit::markdown::routing;
use crate::setup::plan::Change;
use crate::setup::record::{ElementMatcher, Scope, Target, key_path};
use crate::setup::ui::text::changes::{self as say};

const ID: AgentId = AgentId::Vibe;
const SCOPE: Scope = Scope::Agent(ID);

/// The features in menu order, as the other agents list them.
const FEATURES: [Feature; 4] = [
    Feature::Mcp,
    Feature::Skill,
    Feature::Instructions,
    Feature::ReadHook,
];

/// The Vibe program (the CLI; asked for its version, never started bare).
const PROGRAM: &str = "vibe";

/// The version argument: prints `vibe <version>` and exits.
const VERSION_ARGS: [&str; 1] = ["--version"];

/// The prefix of what `vibe --version` prints.
const VERSION_PREFIX: &str = "vibe ";

/// Vibe's own folder under its home that shows it is installed.
const FOLDERS: [&str; 1] = ["logs"];

/// Vibe's own files under its home that show it is installed.
const MARK_FILES: [&str; 3] = ["config.toml", "vibehistory", "trusted_folders.toml"];

/// The array of tables Vibe loads its servers from.
const ARRAY: [&str; 1] = ["mcp_servers"];

/// The server name mmhmem registers.
const NAME: &str = "mmhmem";

/// The keys mmhmem writes inside its element.
const MANAGED: [&str; 4] = ["name", "transport", "command", "args"];

/// The Vibe integration.
#[derive(Debug, Clone)]
pub struct Vibe {
    /// The installed mmhmem binary Vibe starts.
    pub binary: PathBuf,
}

impl Vibe {
    /// The Vibe integration for the installed `binary`.
    pub fn new(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    /// Vibe's settings file, `<vibe home>/config.toml`.
    pub fn config_file(env: &Env) -> PathBuf {
        env.vibe_home().join("config.toml")
    }

    /// Vibe's instruction file for every workspace, `<vibe home>/AGENTS.md`.
    pub fn instructions_file(env: &Env) -> PathBuf {
        env.vibe_home().join("AGENTS.md")
    }

    /// Vibe's user hook file, `<vibe home>/hooks.toml` (vibe-read-hook).
    pub fn hooks_file(env: &Env) -> PathBuf {
        env.vibe_home().join("hooks.toml")
    }

    /// The skill file setup owns, `<vibe home>/skills/unified-memory/SKILL.md`
    /// (vibe-read-hook Requirement 4).
    pub fn skill_file(env: &Env) -> PathBuf {
        env.vibe_home()
            .join("skills")
            .join("unified-memory")
            .join("SKILL.md")
    }

    /// Vibe's folders and files that exist: the `logs` folder first, then
    /// the settings file, the history and trust files, and the
    /// instruction file.
    fn marks(env: &Env) -> impl Iterator<Item = PathBuf> {
        let folders = FOLDERS
            .iter()
            .map(|folder| env.vibe_home().join(folder))
            .filter(|dir| dir.is_dir());
        let files = MARK_FILES
            .iter()
            .map(|file| env.vibe_home().join(file))
            .chain(std::iter::once(Self::instructions_file(env)))
            .filter(|file| file.is_file());
        folders.chain(files)
    }
}

/// mmhmem's element in `file`; only [`MANAGED`] are its own keys.
fn mcp_target(file: &Path) -> Target {
    Target::TomlArrayElement {
        file: file.to_path_buf(),
        key: key_path(&ARRAY).expect("static keys"),
        matcher: ElementMatcher::MmhmemServer,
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

/// The feature a recorded entry belongs to: the two array elements are
/// told apart by their file (`hooks.toml` is the read hook,
/// `config.toml` the server), the skill by its file name.
fn feature_of(target: &Target) -> Option<Feature> {
    let file = target_file_name(target)?;
    match target {
        Target::TomlArrayElement { .. } if file == "hooks.toml" => Some(Feature::ReadHook),
        Target::TomlArrayElement { .. } => Some(Feature::Mcp),
        Target::MarkdownSection { .. } => Some(Feature::Instructions),
        Target::File { .. } if file == "SKILL.md" => Some(Feature::Skill),
        _ => None,
    }
}

/// The last component of a target's file name.
fn target_file_name(target: &Target) -> Option<&str> {
    let file = match target {
        Target::File { file }
        | Target::TomlTable { file, .. }
        | Target::TomlArrayElement { file, .. }
        | Target::MarkdownSection { file, .. } => file,
        _ => return None,
    };
    file.file_name().and_then(|n| n.to_str())
}

impl Agent for Vibe {
    fn id(&self) -> AgentId {
        ID
    }

    /// Found when a `vibe` program is on the `PATH` (asked for its
    /// version with `--version`, nothing else) or one of Vibe's own
    /// folders or files exists.
    fn detect(&self, env: &Env) -> Detection {
        let program = env.find_program(PROGRAM);
        let mut paths: Vec<PathBuf> = program.iter().cloned().collect();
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
        let version = program
            .and_then(|p| env.run(&Invocation::new(p, &VERSION_ARGS)).ok())
            .filter(|out| out.success())
            .and_then(|out| out.stdout.lines().next().map(str::trim).map(str::to_owned))
            .map(|line| {
                line.strip_prefix(VERSION_PREFIX)
                    .unwrap_or(&line)
                    .to_owned()
            })
            .filter(|v| !v.is_empty());
        Detection::Found { version, paths }
    }

    fn features(&self) -> &'static [Feature] {
        &FEATURES
    }

    /// What the user ticks Vibe for: all four features (as the first
    /// Vibe spec set its two, its Requirement 2.4; vibe-read-hook
    /// Requirement 6.1).
    fn default_features(&self) -> Vec<Feature> {
        FEATURES.to_vec()
    }

    /// The entry of each selected feature, then the recorded entries of
    /// the others taken out (Requirement 5.1).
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
                    Feature::ReadHook => self.hook_change(&mut planner.chain, env)?,
                    Feature::Skill => plan::skill_change(&mut planner.chain, env)?,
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

    /// The read hook when its command cannot be written
    /// (vibe-read-hook Requirement 2.4); its other features are still
    /// planned and the review lists the problem.
    fn feature_problems(&self, env: &Env, want: &Selection) -> Vec<AgentProblem> {
        if !want.wants(ID, Feature::ReadHook) {
            return Vec::new();
        }
        self.hook_entry(env).err().into_iter().collect()
    }

    fn check(&self, env: &Env, rec: &AgentRecord) -> CheckReport {
        check::check(self, env, rec)
    }

    /// Takes both entries out; everything else in Vibe's files stays as it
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
#[path = "vibe_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "vibe_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "vibe_check_tests.rs"]
mod check_tests;
