//! More tests of the ZCode integration (zcode-native-setup tasks 4 and 5):
//! the fallback guard, the instructions section, switching one feature off
//! and removal. The shared home is in `zcode_tests.rs`. Temporary homes only.

use serde_json::json;

use super::tests::{
    CONFIG, FALLBACK, NOTES, all, fx, mcp, notes_only, user_notes, want, wanted_entry,
};
// Used by the file-mode test only, which is Unix-only.
#[cfg(unix)]
use super::tests::Fx;
use super::*;
use crate::setup::plan::Action;
use crate::setup::record::EntryState;

#[test]
fn a_fallback_file_with_servers_keeps_setup_from_adding_the_first_server() {
    let fx = fx();
    fx.seed(
        FALLBACK,
        r#"{"mcpServers": {"files": {"command": "npx"}, "git": {"command": "docker"}}}"#,
    );
    let problem = fx.plan(&all()).unwrap_err();
    assert_eq!(
        problem,
        AgentProblem::McpFallbackHidden {
            config: fx.path(CONFIG),
            fallback: fx.path(FALLBACK),
            servers: 2,
        }
    );
    let text = problem.to_string();
    for part in [
        "only while",
        "2 servers",
        "add them in ZCode's settings first, then run setup again",
    ] {
        assert!(text.contains(part), "{text}");
    }
    assert!(
        !text.contains("docker"),
        "names files and a count, never contents"
    );
    assert!(!fx.path(CONFIG).exists(), "no change was planned");
    fx.seed(FALLBACK, r#"{"mcpServers": {"files": {"command": "npx"}}}"#);
    let text = fx.plan(&mcp()).unwrap_err().to_string();
    assert!(
        text.contains("1 server") && text.contains("add it in ZCode's settings"),
        "{text}"
    );
}

#[test]
fn zcodes_own_servers_or_an_unusable_fallback_file_are_no_problem() {
    let own = fx();
    own.seed(FALLBACK, r#"{"mcpServers": {"files": {"command": "npx"}}}"#);
    own.seed(
        CONFIG,
        r#"{"mcp": {"servers": {"files": {"command": "npx"}}}}"#,
    );
    assert_eq!(own.plan(&mcp()).unwrap().len(), 1);
    assert_eq!(own.plan(&all()).unwrap().len(), 2);
    // ZCode treats a `servers` value that is not an object as "no server".
    own.seed(CONFIG, r#"{"mcp": {"servers": []}}"#);
    assert!(
        matches!(
            own.plan(&mcp()),
            Err(AgentProblem::McpFallbackHidden { servers: 1, .. })
        ),
        "the fallback file is read in that case too"
    );
    for unused in [
        "",
        "{ not json",
        "{}",
        r#"{"mcpServers": {}}"#,
        r#"{"mcpServers": []}"#,
    ] {
        let fresh = fx();
        fresh.seed(FALLBACK, unused);
        assert_eq!(fresh.plan(&mcp()).unwrap().len(), 1, "{unused:?}");
    }
}

#[test]
fn the_instruction_file_gets_the_section_after_the_users_notes() {
    let mut fx = fx();
    let file = fx.seed(NOTES, &user_notes());
    let changes = fx.install(&notes_only());
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, Action::Add, "the section is new");
    assert!(!changes[0].diff().contains(crate::setup::plan::HIDDEN_DIFF));
    // The notes stay byte-identical; mmhmem adds the one newline it owns
    // before its section (the `prefix=lf` line says so, so removal gives the
    // user's bytes back).
    let body = crate::setup::assets::ROUTING_INSTRUCTIONS.text;
    assert_eq!(
        fx.read(NOTES),
        format!(
            "{}\n<!-- mmhmem:routing:start -->\n<!-- mmhmem:routing:prefix=lf -->\n\
             {body}<!-- mmhmem:routing:end -->\n",
            user_notes()
        )
    );
    assert!(!fx.path(CONFIG).exists(), "shared memory was not selected");
    fx.replans_to_nothing(&notes_only());
    fx.remove_all();
    assert_eq!(fx.read(NOTES), user_notes(), "the user's bytes come back");
    assert!(file.is_file());
}

#[test]
fn switching_one_feature_off_takes_out_only_its_entry() {
    let mut fx = fx();
    fx.install(&all());
    let changes = fx.plan(&mcp()).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].file, fx.path(NOTES));
    assert_eq!(changes[0].action, Action::Remove);
    fx.apply(changes);
    assert!(
        !fx.path(NOTES).exists(),
        "setup created it and nothing is left"
    );
    assert_eq!(
        fx.json()["mcp"]["servers"]["mmhmem"],
        wanted_entry(&fx.agent.binary)
    );
    fx.replans_to_nothing(&mcp());
    // Shared memory off as well. The settings file stays with an empty
    // object, as for the other agents (it is ZCode's own file); the record
    // is empty.
    let nothing = want(&[]);
    let changes = fx.plan(&nothing).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].file, fx.path(CONFIG));
    assert!(changes[0].summary.starts_with("Remove mmhmem from ZCode"));
    fx.apply(changes);
    assert_eq!(
        fx.json(),
        json!({}),
        "only the parents mmhmem created are gone"
    );
    assert!(fx.rec().is_none_or(|r| r.managed.is_empty()));
    assert!(fx.plan(&nothing).unwrap().is_empty());
}

#[test]
fn ambiguous_markers_are_a_problem_that_names_the_file() {
    let fx = fx();
    let seeded = "<!-- mmhmem:routing:start -->\n# notes\n<!-- mmhmem:routing:start -->\n";
    let file = fx.seed(NOTES, seeded);
    let problem = fx.plan(&notes_only()).unwrap_err();
    assert!(matches!(&problem, AgentProblem::Markdown { file: f, .. } if *f == file));
    assert_eq!(fx.read(NOTES), seeded, "nothing is written");
}

#[cfg(unix)]
#[test]
fn an_existing_settings_file_keeps_its_mode_and_a_new_one_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |fx: &Fx, rel: &str| {
        std::fs::metadata(fx.path(rel))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    let mut kept = fx();
    kept.seed(CONFIG, "{}\n");
    std::fs::set_permissions(kept.path(CONFIG), std::fs::Permissions::from_mode(0o640)).unwrap();
    kept.install(&mcp());
    assert_eq!(mode(&kept, CONFIG), 0o640, "the mode is kept");
    let mut fresh = fx();
    fresh.install(&all());
    assert_eq!(mode(&fresh, CONFIG), 0o600, "new files are owner-only");
    assert_eq!(mode(&fresh, NOTES), 0o600);
}

#[test]
fn every_managed_entry_after_an_install_is_done_with_a_hash() {
    let mut fx = fx();
    fx.install(&all());
    let managed = fx.rec().unwrap().managed;
    assert_eq!(managed.len(), 2);
    assert!(
        managed
            .iter()
            .all(|e| { e.state == EntryState::Done && e.sha256.is_some() && e.created_file })
    );
}
