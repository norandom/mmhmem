//! Tests of Vibe's read-routing hook entry (vibe-read-hook task 4):
//! the element's fields, the command forms of the shells Vibe runs
//! hooks with, the unquotable path that leaves only the hook out, and
//! the record target the entry gets.

use std::path::Path;

use super::*;
use crate::setup::agents::doubles::TestHome;
use crate::setup::agents::{Agent, Feature, Selection};
use crate::setup::record::{Os, UnquotablePath, vibe_command};

#[test]
fn the_element_is_one_pre_tool_hook_over_vibes_own_tools() {
    let home = TestHome::new(Os::Linux);
    let agent = Vibe::new(home.bin().join("mmhmem"));
    let entry = agent.hook_entry(&home.env).expect("the entry");
    assert_eq!(entry.name, HOOK_NAME);
    assert_eq!(entry.hook_type, "pre_tool");
    assert_eq!(entry.matcher, HOOK_MATCHER);
    assert_eq!(entry.timeout, HOOK_TIMEOUT);
    // The matcher is one regex over the read and shell tools, short or
    // qualified, and no MCP tool (`mcp_<server>.<tool>`).
    assert_eq!(
        entry.matcher,
        r"re:^(file_system\.)?(read_file|bash|git_bash|powershell|process_start)$"
    );
    assert!(!entry.matcher.contains("mcp"));
    // `strict` is not one of the managed keys (Vibe must fail open).
    assert_eq!(HOOK_KEYS, ["name", "type", "match", "command", "timeout"]);
}

#[test]
fn the_command_is_bare_when_plain_and_quoted_otherwise() {
    let bare = Path::new("/usr/local/bin/mmhmem");
    let spaced = Path::new("/opt/my mmhmem/bin/mmhmem");
    let quoted = "'/opt/my mmhmem/bin/mmhmem' hook vibe";
    for os in [Os::Linux, Os::MacOs] {
        assert_eq!(
            vibe_command(bare, os, false).unwrap(),
            "/usr/local/bin/mmhmem hook vibe",
            "{os:?}"
        );
        assert_eq!(vibe_command(spaced, os, true).unwrap(), quoted, "{os:?}");
    }
}

#[test]
fn windows_takes_the_form_of_the_shell_it_runs() {
    let bin = Path::new(r"C:\Programs\my mmhmem\mmhmem.exe");
    // Git Bash (or any bash.exe Vibe could resolve) reads the POSIX form.
    assert_eq!(
        vibe_command(bin, Os::Windows, true).unwrap(),
        r#"'C:\Programs\my mmhmem\mmhmem.exe' hook vibe"#
    );
    // Without one, Vibe runs PowerShell: the call-operator form, with
    // PowerShell's single quotes doubled inside.
    assert_eq!(
        vibe_command(Path::new(r"C:\it's\mmhmem.exe"), Os::Windows, false).unwrap(),
        r#"& 'C:\it''s\mmhmem.exe' hook vibe"#
    );
    let plain = Path::new(r"C:\mmhmem\mmhmem.exe");
    assert_eq!(
        vibe_command(plain, Os::Windows, false).unwrap(),
        r#"& 'C:\mmhmem\mmhmem.exe' hook vibe"#
    );
}

#[test]
fn an_unquotable_path_is_refused() {
    let control = Path::new("/opt/mm\nhmem/bin/mmhmem");
    for os in [Os::Linux, Os::Windows] {
        assert_eq!(
            vibe_command(control, os, true).unwrap_err(),
            UnquotablePath::ControlCharacter
        );
    }
    // A path that is not Unicode text cannot even be named here; the
    // reason text is the one the problem shows.
    assert_eq!(
        UnquotablePath::NotUnicode.reason(),
        "the path is not valid Unicode text"
    );
}

#[test]
fn the_entry_of_an_unquotable_path_is_a_feature_problem() {
    let home = TestHome::new(Os::Linux);
    let agent = Vibe::new(Path::new("/opt/mm\nhmem/bin/mmhmem"));
    let err = agent.hook_entry(&home.env).unwrap_err();
    assert!(
        matches!(err, AgentProblem::UnsafeBinaryPath { .. }),
        "{err}"
    );
    let want = Selection::new().with(crate::setup::agents::AgentId::Vibe, &[Feature::ReadHook]);
    assert_eq!(agent.feature_problems(&home.env, &want), vec![err]);
    let none = Selection::new();
    assert!(agent.feature_problems(&home.env, &none).is_empty());
}

#[test]
fn the_target_is_the_named_element_of_the_hooks_array() {
    let file = Path::new("/home/me/.vibe/hooks.toml");
    let Target::TomlArrayElement {
        file: target_file,
        key,
        matcher,
        managed_keys,
    } = hook_target(file)
    else {
        panic!("not a TOML array element");
    };
    assert_eq!(target_file, file);
    assert_eq!(
        key.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
        ["hooks"]
    );
    assert_eq!(matcher, ElementMatcher::MmhmemReadHook);
    assert_eq!(
        managed_keys
            .unwrap()
            .iter()
            .map(|k| k.as_str())
            .collect::<Vec<_>>(),
        HOOK_KEYS
    );
    assert!(is_hook_target(&hook_target(file), file));
    let other = Target::TomlArrayElement {
        file: Path::new("/home/me/.vibe/config.toml").to_path_buf(),
        key: key.clone(),
        matcher: ElementMatcher::MmhmemReadHook,
        managed_keys: None,
    };
    assert!(!is_hook_target(&other, file));
}
