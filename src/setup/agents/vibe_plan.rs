//! The four entries setup plans for Vibe, and their removal
//! (vibe-native-setup, design.md "Plan for Vibe"; vibe-read-hook for
//! the read hook and the skill; Requirements 1, 2, 4, 5 and 6).
//! Whole-file bytes, chained per file, as for every agent.
//!
//! One [`Planner`] holds the agent's record and the [`FileChain`], with
//! the same rules as ZCode's: [`Planner::put`] adds the change for a
//! [`Draft`] unless the record already holds an identical entry, and
//! turns an identical but unrecorded entry into "keep and track";
//! [`Planner::remove`] takes one recorded entry out and nothing else.

use std::io;
use std::path::Path;

use super::{ARRAY, ID, NAME, SCOPE, Vibe, hook, instructions_target, mcp_target};
use crate::setup::agents::{AgentProblem, AgentRecord, Env, FileChain, section_left};
use crate::setup::assets;
use crate::setup::edit::markdown::{self, routing};
use crate::setup::edit::toml::element::ElementEntry;
use crate::setup::edit::toml::{self as etoml, TomlEditError};
use crate::setup::plan::{Action, Change, target_file};
use crate::setup::record::{KeySegment, ManagedEntry, Observation, Target, observe_in};
use crate::setup::ui::text::changes::{self as say, What};

/// One entry to add, update or keep.
pub(super) struct Draft {
    target: Target,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
    missing_parents: Option<u32>,
    what: What,
}

pub(super) struct Planner<'a> {
    rec: Option<&'a AgentRecord>,
    pub(super) chain: FileChain,
}

impl Vibe {
    /// mmhmem's element in [`Vibe::config_file`].
    pub(super) fn mcp_change(
        &self,
        chain: &mut FileChain,
        env: &Env,
    ) -> Result<Draft, AgentProblem> {
        let file = Self::config_file(env);
        let before = chain.bytes(&file)?;
        let text = text_of(&before, &file)?;
        let entry = ElementEntry {
            name: NAME.to_owned(),
            transport: "stdio".to_owned(),
            // A list, which Vibe starts verbatim; a string command would
            // be split like a shell line (research.md §3).
            command: vec![self.binary.to_string_lossy().into_owned()],
            args: vec!["stdio".to_owned()],
        };
        let bad = toml_problem(&file);
        let parents = etoml::element::missing_parents(&text, &ARRAY, NAME).map_err(&bad)?;
        let after = etoml::element::set_element(&text, &ARRAY, &entry).map_err(&bad)?;
        Ok(Draft {
            target: mcp_target(&file),
            before,
            after: after.into_bytes(),
            missing_parents: Some(u32::try_from(parents).unwrap_or(u32::MAX)),
            what: What::Server,
        })
    }

    /// mmhmem's read-routing hook element in [`Vibe::hooks_file`]
    /// (vibe-read-hook Requirement 2.1); the problem when its command
    /// cannot be written (Requirement 2.4) comes from
    /// [`Vibe::hook_entry`], before anything is read.
    pub(super) fn hook_change(
        &self,
        chain: &mut FileChain,
        env: &Env,
    ) -> Result<Draft, AgentProblem> {
        let entry = self.hook_entry(env)?;
        let file = Vibe::hooks_file(env);
        let before = chain.bytes(&file)?;
        let text = text_of(&before, &file)?;
        let bad = toml_problem(&file);
        let parents =
            etoml::element::missing_parents(&text, &hook::ARRAY, hook::HOOK_NAME).map_err(&bad)?;
        let after = etoml::element::set_hook_element(&text, &hook::ARRAY, &entry).map_err(&bad)?;
        Ok(Draft {
            target: hook::hook_target(&file),
            before,
            after: after.into_bytes(),
            missing_parents: Some(u32::try_from(parents).unwrap_or(u32::MAX)),
            what: What::ReadHook,
        })
    }

    /// The `routing` section in [`Vibe::instructions_file`]; an ambiguous
    /// section is a problem that names the file (Requirement 2.5).
    pub(super) fn instructions_change(
        &self,
        chain: &mut FileChain,
        env: &Env,
    ) -> Result<Draft, AgentProblem> {
        let file = Self::instructions_file(env);
        let before = chain.bytes(&file)?;
        let text = text_of(&before, &file)?;
        let after = markdown::install_section(&text, &routing(), assets::ROUTING_INSTRUCTIONS.text)
            .map_err(AgentProblem::markdown(&file))?;
        Ok(Draft {
            target: instructions_target(&file),
            before,
            after: after.into_bytes(),
            missing_parents: None,
            what: What::Instructions,
        })
    }
}

/// The skill file [`Vibe::skill_file`]: the embedded `unified-memory`
/// guide verbatim, an owned whole file as for the other agents
/// (vibe-read-hook Requirement 4.1). The folder is created on write
/// and left behind on removal, matching Claude Code's skill entry.
pub(super) fn skill_change(chain: &mut FileChain, env: &Env) -> Result<Draft, AgentProblem> {
    let file = Vibe::skill_file(env);
    let before = chain.bytes(&file)?;
    Ok(Draft {
        target: Target::File { file: file.clone() },
        before,
        after: assets::UNIFIED_MEMORY_SKILL.bytes().to_vec(),
        missing_parents: None,
        what: What::Guide,
    })
}

/// The file's text as the next change sees it: empty when it is missing.
fn text_of(before: &Option<Vec<u8>>, file: &Path) -> Result<String, AgentProblem> {
    match before {
        Some(bytes) => String::from_utf8(bytes.clone()).map_err(|_| bad_text(file)),
        None => Ok(String::new()),
    }
}

fn bad_text(file: &Path) -> AgentProblem {
    AgentProblem::Unreadable {
        file: file.to_path_buf(),
        kind: io::ErrorKind::InvalidData,
    }
}

fn toml_problem(file: &Path) -> impl Fn(TomlEditError) -> AgentProblem + use<> {
    let file = file.to_path_buf();
    move |error| AgentProblem::Toml {
        file: file.clone(),
        error,
    }
}

/// Hidden diff: the settings file can hold other servers' secrets.
fn hides_diff(file: &Path) -> bool {
    file.file_name().is_some_and(|name| name == "config.toml")
}

impl<'a> Planner<'a> {
    pub(super) fn new(rec: Option<&'a AgentRecord>) -> Self {
        Self {
            rec,
            chain: FileChain::new(),
        }
    }

    fn recorded(&self, target: &Target) -> Option<&'a ManagedEntry> {
        self.rec?.managed.iter().find(|e| &e.target == target)
    }

    /// Adds the change for `draft`: nothing when the record already holds
    /// an identical entry, "keep and track" (before == after) when an
    /// identical entry exists but is not recorded yet.
    pub(super) fn put(&mut self, draft: Draft) {
        let Draft {
            target,
            before,
            after,
            missing_parents,
            what,
        } = draft;
        let seen = |bytes: &[u8]| observe_in(&target, bytes);
        let same = before.as_deref().is_some_and(|b| seen(b) == seen(&after));
        let recorded = self.recorded(&target);
        if same && recorded.is_some() {
            return;
        }
        let file = target_file(&target)
            .expect("a Vibe entry has a file")
            .to_path_buf();
        let label = ID.label();
        // An existing file without mmhmem's entry gets the entry added
        // ("Let Vibe use mmhmem ..."), not "Update ...".
        let present = before
            .as_deref()
            .is_some_and(|b| matches!(seen(b), Observation::Present(_)));
        let (action, after, summary) = match (same, present) {
            (true, _) => (
                Action::Update,
                before.clone(),
                say::keep(what, label, &file),
            ),
            (false, true) => (Action::Update, Some(after), say::update(what, label, &file)),
            (false, false) => (Action::Add, Some(after), say::add(what, label, &file)),
        };
        self.chain.push(Change {
            scope: SCOPE,
            target,
            hide_diff: hides_diff(&file),
            file,
            action,
            before,
            after,
            owner_only: false,
            missing_parents: recorded.and_then(|e| e.missing_parents).or(missing_parents),
            summary,
        });
    }

    /// Takes one recorded entry out, never anything else. Each element
    /// goes whole, the way `vibe mcp remove` takes a server: Vibe
    /// refuses its whole settings file while any one element is
    /// invalid, and skips a hook element with a missing field
    /// (Requirement 5.3); an owned file (the skill) is deleted.
    pub(super) fn remove(&mut self, entry: &ManagedEntry) -> Result<(), AgentProblem> {
        let Some(file) = target_file(&entry.target) else {
            return Ok(());
        };
        let Some(before) = self.chain.bytes(file)? else {
            return Ok(());
        };
        let text = std::str::from_utf8(&before).map_err(|_| bad_text(file))?;
        let after = match &entry.target {
            Target::TomlArrayElement { key, .. } => {
                let name = if key.iter().any(|k| k.as_str() == "hooks") {
                    hook::HOOK_NAME
                } else {
                    NAME
                };
                Some(
                    etoml::element::remove_element(text, &segments(key), name)
                        .map_err(&toml_problem(file))?
                        .into_bytes(),
                )
            }
            Target::File { .. } => None,
            Target::MarkdownSection { .. } => section_left(
                markdown::remove_section(text, &routing()).map_err(AgentProblem::markdown(file))?,
                entry,
            ),
            _ => return Ok(()),
        };
        if after.as_deref() == Some(before.as_slice()) {
            return Ok(());
        }
        self.chain.push(Change {
            scope: SCOPE,
            target: entry.target.clone(),
            file: file.to_path_buf(),
            action: Action::Remove,
            before: Some(before),
            after,
            owner_only: false,
            hide_diff: hides_diff(file),
            missing_parents: entry.missing_parents,
            summary: say::remove(ID.label(), file),
        });
        Ok(())
    }
}

fn segments(path: &[KeySegment]) -> Vec<&str> {
    path.iter().map(KeySegment::as_str).collect()
}
