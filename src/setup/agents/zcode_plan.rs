//! The two entries setup plans for ZCode, their removal and the fallback
//! guard (zcode-native-setup, design.md "Plan for ZCode"; Requirements 1, 2,
//! 4 and 6). Whole-file bytes, chained per file, as for every agent.
//!
//! One [`Planner`] holds the agent's record and the [`FileChain`]. [`Planner::put`]
//! adds the change for a [`Draft`] unless the record already holds an
//! identical entry, and turns an identical but unrecorded entry into "keep
//! and track" (as OpenCode's planner does). [`Planner::remove`] takes one
//! recorded entry out and nothing else.

use std::io;
use std::path::Path;

use serde_json::{Value, json};

use super::{ENTRY, ID, MANAGED, SCOPE, Zcode, instructions_target, mcp_target};
use crate::setup::agents::{AgentProblem, AgentRecord, Env, FileChain, section_left};
use crate::setup::assets;
use crate::setup::edit::json as jedit;
use crate::setup::edit::markdown::{self, routing};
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

impl Zcode {
    /// The server entry in [`Zcode::config_file`]; the problem when ZCode
    /// reads servers from its fallback file today (Requirement 4.1).
    pub(super) fn mcp_change(
        &self,
        chain: &mut FileChain,
        env: &Env,
    ) -> Result<Draft, AgentProblem> {
        let file = Self::config_file(env);
        let before = chain.bytes(&file)?;
        let text = text_of(&before, &file, "{}\n")?;
        let bad = json_problem(&file);
        let fallback = Self::fallback_file(env);
        if let Some(servers) = hidden_fallback(&text, &fallback).map_err(&bad)? {
            return Err(AgentProblem::McpFallbackHidden {
                config: file,
                fallback,
                servers,
            });
        }
        // The parents of the first managed key: `mcp`, `servers`, `mmhmem`.
        let leaf = [ENTRY.as_slice(), &[MANAGED[0]]].concat();
        let parents = jedit::missing_parents(&text, &leaf).map_err(&bad)?;
        let values = [
            json!("stdio"),
            json!(self.binary.to_string_lossy()),
            json!(["stdio"]),
        ];
        let mut after = text;
        for (key, value) in MANAGED.iter().zip(&values) {
            let path = [ENTRY.as_slice(), &[*key]].concat();
            after = jedit::set(&after, &path, value).map_err(&bad)?;
        }
        Ok(Draft {
            target: mcp_target(&file),
            before,
            after: after.into_bytes(),
            missing_parents: Some(u32::try_from(parents).unwrap_or(u32::MAX)),
            what: What::Server,
        })
    }

    /// The `routing` section in [`Zcode::instructions_file`]; an ambiguous
    /// section is a problem that names the file (Requirement 2.5).
    pub(super) fn instructions_change(
        &self,
        chain: &mut FileChain,
        env: &Env,
    ) -> Result<Draft, AgentProblem> {
        let file = Self::instructions_file(env);
        let before = chain.bytes(&file)?;
        let text = text_of(&before, &file, "")?;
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

/// The file's text as the next change sees it: `absent` when it is missing.
fn text_of(before: &Option<Vec<u8>>, file: &Path, absent: &str) -> Result<String, AgentProblem> {
    match before {
        Some(bytes) => String::from_utf8(bytes.clone()).map_err(|_| bad_text(file)),
        None => Ok(absent.to_owned()),
    }
}

fn bad_text(file: &Path) -> AgentProblem {
    AgentProblem::Unreadable {
        file: file.to_path_buf(),
        kind: io::ErrorKind::InvalidData,
    }
}

fn json_problem(file: &Path) -> impl Fn(jedit::JsonEditError) -> AgentProblem + use<> {
    let file = file.to_path_buf();
    move |error| AgentProblem::Json {
        file: file.clone(),
        error,
    }
}

/// The servers ZCode would stop loading if mmhmem became the first one in
/// its settings file: how many `fallback` holds, when `config` lists no
/// server. A fallback file that is missing, unreadable or not valid JSON
/// holds nothing ZCode loads today (Requirement 4.3).
fn hidden_fallback(config: &str, fallback: &Path) -> Result<Option<usize>, jedit::JsonEditError> {
    let lists_servers = |text: &str, path: &[&str]| {
        jedit::get(text, path)
            .map(|servers| servers.is_some_and(|v| v.as_object().is_some_and(|o| !o.is_empty())))
    };
    if lists_servers(config, &["mcp", "servers"])? {
        return Ok(None);
    }
    let listed = std::fs::read_to_string(fallback)
        .ok()
        .and_then(|text| servers_in(&text));
    Ok(listed.filter(|servers| *servers > 0))
}

/// How many servers a fallback file's text holds; `None` when it is not
/// valid JSON or its `mcpServers` is not an object.
fn servers_in(text: &str) -> Option<usize> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some(value.get("mcpServers")?.as_object()?.len())
}

/// Hidden diff: the settings file can hold other servers' secrets.
fn hides_diff(file: &Path) -> bool {
    file.file_name().is_some_and(|name| name == "config.json")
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

    /// Adds the change for `draft`: nothing when the record already holds an
    /// identical entry, "keep and track" (before == after) when an identical
    /// entry exists but is not recorded yet.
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
            .expect("a ZCode entry has a file")
            .to_path_buf();
        let label = ID.label();
        // An existing file without mmhmem's entry gets the entry added
        // ("Let ZCode use mmhmem ..."), not "Update ...".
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

    /// Takes one recorded entry out, never anything else.
    pub(super) fn remove(&mut self, entry: &ManagedEntry) -> Result<(), AgentProblem> {
        let Some(file) = target_file(&entry.target) else {
            return Ok(());
        };
        let Some(before) = self.chain.bytes(file)? else {
            return Ok(());
        };
        let text = std::str::from_utf8(&before).map_err(|_| bad_text(file))?;
        let bad = json_problem(file);
        let after = match &entry.target {
            Target::JsonEntry {
                pointer,
                managed_keys,
                ..
            } => Some(
                remove_keys(
                    text,
                    pointer,
                    managed_keys.as_deref(),
                    entry.missing_parents,
                )
                .map_err(&bad)?
                .into_bytes(),
            ),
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

/// Takes mmhmem's managed keys out of its entry; an entry left empty goes
/// too, then up to `missing` parents. Without managed keys the whole entry
/// goes.
fn remove_keys(
    text: &str,
    pointer: &[KeySegment],
    managed: Option<&[KeySegment]>,
    missing: Option<u32>,
) -> Result<String, jedit::JsonEditError> {
    let base = segments(pointer);
    let missing = missing.unwrap_or(0) as usize;
    let Some(managed) = managed else {
        return jedit::remove_and_prune(text, &base, missing);
    };
    let mut out = text.to_owned();
    for key in managed {
        out = jedit::remove(&out, &[base.as_slice(), &[key.as_str()]].concat())?;
    }
    let empty = matches!(
        jedit::get(&out, &base)?,
        Some(Value::Object(map)) if map.is_empty()
    );
    if empty {
        jedit::remove_and_prune(&out, &base, missing)
    } else {
        Ok(out)
    }
}

fn segments(path: &[KeySegment]) -> Vec<&str> {
    path.iter().map(KeySegment::as_str).collect()
}
