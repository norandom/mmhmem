//! More tests of the Vibe integration (vibe-native-setup task 3): a moved
//! program, refused layouts, the instructions section, switching one
//! feature off and removal. The shared home is in `vibe_tests.rs`.
//! Temporary homes only.

use super::tests::{CONFIG, NOTES, all, fx, mcp, notes_only, toml_path, user_notes};
use super::*;
use crate::setup::plan::Action;
use serde_json::json;

#[test]
fn a_moved_program_updates_the_element_and_a_matching_one_is_only_tracked() {
    let mut installed = fx();
    installed.install(&mcp());
    let moved = Vibe::new(installed.home.bin().join("new").join("mmhmem"));
    let update = moved
        .plan(&installed.home.env, &mcp(), installed.rec().as_ref())
        .unwrap();
    assert_eq!(update.len(), 1);
    assert_eq!(update[0].action, Action::Update);
    assert_eq!(
        update[0].missing_parents,
        Some(2),
        "kept from the record, as the array and the element were created once"
    );
    assert!(
        update[0]
            .summary
            .starts_with("Update mmhmem in Vibe's server list")
    );
    // The exact element exists but is not recorded: keep it and track it.
    let mut tracked = fx();
    let element = format!(
        "[[mcp_servers]]\nname = \"mmhmem\"\ntransport = \"stdio\"\ncommand = [\"{}\"]\nargs = [\"stdio\"]\n",
        toml_path(&tracked.agent.binary)
    );
    tracked.seed(CONFIG, &element);
    let keep = tracked.install(&mcp());
    assert_eq!(keep.len(), 1);
    assert_eq!(keep[0].before, keep[0].after, "nothing is rewritten");
    assert!(
        keep[0]
            .summary
            .starts_with("Keep mmhmem in Vibe's server list")
    );
    assert_eq!(tracked.read(CONFIG), element);
    tracked.replans_to_nothing(&mcp());
}

#[test]
fn an_inline_servers_array_is_refused_and_names_the_file() {
    let fx = fx();
    let file = fx.seed(CONFIG, "mcp_servers = [{ name = \"other\" }]\n");
    let problem = fx.plan(&mcp()).unwrap_err();
    assert!(
        matches!(&problem, AgentProblem::Toml { file: f, .. } if *f == file),
        "{problem}"
    );
    let text = problem.to_string();
    assert!(text.contains("config.toml"), "{text}");
    assert!(text.contains("unsupported table layout"), "{text}");
    assert_eq!(
        fx.read(CONFIG),
        "mcp_servers = [{ name = \"other\" }]\n",
        "nothing was written"
    );
}

#[test]
fn an_invalid_settings_file_is_a_problem_naming_the_file_and_nothing_is_written() {
    let fx = fx();
    let file = fx.seed(CONFIG, "active_model = \"secret-token-123\n");
    let problem = fx.plan(&mcp()).unwrap_err();
    assert!(
        matches!(&problem, AgentProblem::Toml { file: f, .. } if *f == file),
        "{problem}"
    );
    let text = problem.to_string();
    assert!(text.contains("config.toml"), "{text}");
    assert!(!text.contains("secret-token-123"), "{text}");
    assert_eq!(fx.read(CONFIG), "active_model = \"secret-token-123\n");
    assert!(fx.rec().is_none(), "nothing was recorded");
}

#[test]
fn the_summary_of_an_instruction_change_names_the_file_and_shows_its_diff() {
    let mut fx = fx();
    let changes = fx.install(&notes_only());
    assert_eq!(changes.len(), 1);
    assert!(
        changes[0]
            .summary
            .starts_with("Tell Vibe how to use the shared memory (adds a short section to ")
            && changes[0].summary.contains("AGENTS.md"),
        "{}",
        changes[0].summary
    );
    assert!(changes[0].diff().contains("# mmhmem file reading"));
}

#[test]
fn instructions_over_the_users_own_notes_keep_them_first_and_the_ambiguous_case_skips() {
    let mut seeded = fx();
    seeded.seed(NOTES, &user_notes());
    let changes = seeded.install(&notes_only());
    assert_eq!(changes.len(), 1);
    let installed = seeded.read(NOTES);
    assert!(
        installed.starts_with(user_notes().as_str()),
        "the notes stay first"
    );
    assert!(installed.ends_with("<!-- mmhmem:routing:end -->\n"));
    seeded.replans_to_nothing(&notes_only());
    seeded.remove_all();
    assert_eq!(seeded.read(NOTES), user_notes(), "the notes are back");
    // Repeated markers are refused rather than guessed at.
    let fresh = fx();
    fresh.seed(
        NOTES,
        "<!-- mmhmem:routing:start -->\n<!-- mmhmem:routing:start -->\n\
         <!-- mmhmem:routing:end -->\n",
    );
    let problem = fresh.plan(&notes_only()).unwrap_err();
    assert!(
        matches!(&problem, AgentProblem::Markdown { file, .. } if *file == fresh.path(NOTES)),
        "{problem}"
    );
}

/// The four recorded targets, in feature order: the server element, the
/// skill file, the instructions section and the hook element.
fn assert_targets(fx: &super::tests::Fx, targets: &[Target]) {
    assert_eq!(targets.len(), 4, "{targets:?}");
    assert!(matches!(
        &targets[0],
        Target::TomlArrayElement { file, key, matcher, .. }
            if *file == fx.path(CONFIG)
                && key.iter().any(|k| k.as_str() == "mcp_servers")
                && *matcher == ElementMatcher::MmhmemServer
    ));
    assert!(matches!(
        &targets[1],
        Target::File { file } if *file == fx.path(".vibe/skills/unified-memory/SKILL.md")
    ));
    assert!(matches!(
        &targets[2],
        Target::MarkdownSection { file, section }
            if *file == fx.path(NOTES) && section.as_str() == "routing"
    ));
    assert!(matches!(
        &targets[3],
        Target::TomlArrayElement { file, key, matcher, .. }
            if *file == fx.path(".vibe/hooks.toml")
                && key.iter().any(|k| k.as_str() == "hooks")
                && *matcher == ElementMatcher::MmhmemReadHook
    ));
}

#[test]
fn all_four_features_are_recorded_and_an_unchanged_install_replans_to_nothing() {
    let mut fx = fx();
    let changes = fx.install(&all());
    assert_eq!(changes.len(), 4);
    let expected = [
        (CONFIG, "Let Vibe use mmhmem"),
        (
            ".vibe/skills/unified-memory/SKILL.md",
            "Give Vibe the memory guide",
        ),
        (NOTES, "Tell Vibe how to use the shared memory"),
        (
            ".vibe/hooks.toml",
            "Send Vibe's large file reads through mmhmem",
        ),
    ];
    for (change, (rel, head)) in changes.iter().zip(&expected) {
        assert_eq!(change.file, fx.path(rel), "{}", change.summary);
        assert!(change.summary.starts_with(head), "{}", change.summary);
    }
    let targets: Vec<Target> = fx
        .rec()
        .unwrap()
        .managed
        .into_iter()
        .map(|e| e.target)
        .collect();
    assert_targets(&fx, &targets);
    fx.replans_to_nothing(&all());
    // The section every agent gets: start marker, the newline mmhmem added
    // before it, the body, the end marker.
    let body = crate::setup::assets::ROUTING_INSTRUCTIONS.text;
    assert_eq!(
        fx.read(NOTES),
        format!(
            "<!-- mmhmem:routing:start -->\n<!-- mmhmem:routing:prefix=none -->\n\
             {body}<!-- mmhmem:routing:end -->\n"
        )
    );
}

#[test]
fn the_hook_element_vibe_loads_is_one_fail_open_pre_tool_hook() {
    let mut fx = fx();
    fx.agent = Vibe::new("/opt/my tools/mmhmem");
    fx.install(&all());
    // The skill is the embedded guide verbatim.
    assert_eq!(
        fx.read(".vibe/skills/unified-memory/SKILL.md"),
        crate::setup::assets::UNIFIED_MEMORY_SKILL.text
    );
    let hooks = fx.read(".vibe/hooks.toml");
    let element = crate::setup::edit::toml::element::get_element_json(
        &hooks,
        &["hooks"],
        "mmhmem-read-routing",
    )
    .unwrap()
    .expect("the hook element");
    assert_eq!(element["name"], json!("mmhmem-read-routing"));
    assert_eq!(element["type"], json!("pre_tool"));
    assert_eq!(
        element["match"],
        json!("re:^(file_system\\.)?(read_file|bash|git_bash|powershell|process_start)$")
    );
    assert_eq!(element["timeout"], json!({"$float": "10.0"}));
    assert_eq!(element["strict"], json!(null), "Vibe must fail open");
    assert_eq!(
        element["command"],
        json!("'/opt/my tools/mmhmem' hook vibe")
    );
    // The whole file loads as TOML with exactly one hook element.
    assert_eq!(hooks.matches("[[hooks]]").count(), 1);
}

#[test]
fn switching_one_feature_off_takes_out_only_that_entry() {
    let mut fx = fx();
    fx.install(&all());
    let changes = fx.plan(&notes_only()).expect("plans");
    // Mcp, the skill and the read hook go; the instructions stay.
    assert_eq!(changes.len(), 3, "{changes:?}");
    for change in &changes {
        assert_eq!(change.action, Action::Remove);
        assert!(
            change
                .summary
                .starts_with("Remove mmhmem from Vibe (changes ")
        );
    }
    let files: Vec<_> = changes.iter().map(|c| c.file.clone()).collect();
    assert_eq!(
        files,
        vec![
            fx.path(CONFIG),
            fx.path(".vibe/skills/unified-memory/SKILL.md"),
            fx.path(".vibe/hooks.toml"),
        ]
    );
    fx.apply(changes);
    assert!(
        !fx.read(CONFIG).contains("mmhmem"),
        "the element is gone, the file stays"
    );
    assert!(
        !fx.path(".vibe/skills/unified-memory/SKILL.md").exists(),
        "the skill file is deleted"
    );
    assert!(
        !fx.read(".vibe/hooks.toml").contains("mmhmem-read-routing"),
        "the hook element is gone, the file stays"
    );
    assert!(fx.path(NOTES).is_file(), "the instructions stay");
    let rec = fx.rec().unwrap();
    assert_eq!(rec.managed.len(), 1);
    assert!(!rec.features.contains_key(&Feature::Mcp));
}

#[test]
fn a_settings_file_setup_created_is_left_empty_by_a_removal_not_deleted() {
    let mut fx = fx();
    fx.install(&all());
    let changes = fx.plan(&Selection::new()).expect("plans all four out");
    assert_eq!(changes.len(), 4, "{changes:?}");
    fx.apply(changes);
    assert!(fx.path(CONFIG).is_file(), "Vibe's own file stays");
    assert_eq!(fx.read(CONFIG), "", "only mmhmem's element was in it");
    assert!(fx.path(".vibe/hooks.toml").is_file(), "the hook file stays");
    assert_eq!(fx.read(".vibe/hooks.toml"), "");
    assert!(
        !fx.path(NOTES).exists(),
        "mmhmem created it and it is empty"
    );
    assert!(
        !fx.path(".vibe/skills/unified-memory/SKILL.md").exists(),
        "mmhmem's own skill file is deleted"
    );
}

#[test]
fn a_recorded_file_that_no_longer_parses_is_left_alone() {
    let mut fx = fx();
    fx.install(&all());
    fx.seed(CONFIG, "not = toml at all\n");
    let changes = fx.agent.plan_remove(&fx.home.env, &fx.rec().unwrap());
    // The broken settings file is left alone; the skill, the
    // instructions and the hook element still go.
    assert_eq!(changes.len(), 3, "{changes:?}");
    let files: Vec<_> = changes.iter().map(|c| c.file.clone()).collect();
    assert_eq!(
        files,
        vec![
            fx.path(".vibe/skills/unified-memory/SKILL.md"),
            fx.path(NOTES),
            fx.path(".vibe/hooks.toml"),
        ]
    );
    assert_eq!(fx.read(CONFIG), "not = toml at all\n");
}
