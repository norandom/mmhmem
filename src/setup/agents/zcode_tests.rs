//! Tests of the ZCode integration (zcode-native-setup tasks 2 and 3): the
//! file paths, the defaults, detection, and the server entry in ZCode's
//! settings file. The shared home ([`fx`]) is also used by
//! `zcode_more_tests.rs` and `zcode_check_tests.rs`. Temporary homes only:
//! the real `~/.zcode` is never read and no program is started.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;
use crate::setup::agents::doubles::TestHome;
use crate::setup::plan::{self, Action, HIDDEN_DIFF, Outcome, Plan};
use crate::setup::record::{
    AgentRecord, Drift, InstallRecord, Os, Probe, RecordStore, UtcTimestamp, detect_drift,
};

/// A settings file with other servers and unrelated settings, in the shape
/// ZCode writes (golden, hand-written; see the fixtures' README).
pub(super) const OTHER_SERVERS: &str =
    include_str!("../../../tests/fixtures/setup/agents/zcode/config-other-servers.json");
/// The user's instruction file, without a final newline.
pub(super) const USER_NOTES: &str =
    include_str!("../../../tests/fixtures/setup/agents/zcode/agents-md-other-notes.md");

pub(super) const CONFIG: &str = ".zcode/cli/config.json";
pub(super) const NOTES: &str = ".zcode/AGENTS.md";
pub(super) const FALLBACK: &str = ".agents/mcp.json";

pub(super) struct Fx {
    pub(super) home: TestHome,
    store: RecordStore,
    record: InstallRecord,
    pub(super) agent: Zcode,
}

/// A Linux-rules home with no agent installed.
pub(super) fn fx() -> Fx {
    let home = TestHome::new(Os::Linux);
    let store = RecordStore::new(home.dir.path().join("state"));
    let agent = Zcode::new(home.bin().join("mmhmem"));
    Fx {
        home,
        store,
        record: InstallRecord::new(),
        agent,
    }
}

pub(super) fn want(features: &[Feature]) -> Selection {
    Selection::new().with(AgentId::Zcode, features)
}

pub(super) fn all() -> Selection {
    want(&[Feature::Mcp, Feature::Instructions])
}

pub(super) fn mcp() -> Selection {
    want(&[Feature::Mcp])
}

pub(super) fn notes_only() -> Selection {
    want(&[Feature::Instructions])
}

/// The user's own instruction file, line endings normalised.
pub(super) fn user_notes() -> String {
    USER_NOTES.replace("\r\n", "\n")
}

fn parts(rel: &str) -> Vec<&str> {
    rel.split('/').collect()
}

impl Fx {
    pub(super) fn path(&self, rel: &str) -> PathBuf {
        self.home.home().join(rel)
    }

    pub(super) fn seed(&self, rel: &str, text: &str) -> PathBuf {
        self.home.write(&parts(rel), text)
    }

    pub(super) fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).expect("read file")
    }

    pub(super) fn json(&self) -> Value {
        serde_json::from_str(&self.read(CONFIG)).expect("valid JSON")
    }

    pub(super) fn rec(&self) -> Option<AgentRecord> {
        self.record.agents.get(&AgentId::Zcode).cloned()
    }

    pub(super) fn plan(&self, want: &Selection) -> Result<Vec<Change>, AgentProblem> {
        self.agent.plan(&self.home.env, want, self.rec().as_ref())
    }

    pub(super) fn apply(&mut self, changes: Vec<Change>) {
        let run = UtcTimestamp::try_from("2026-12-08T10:00:00Z".to_owned()).unwrap();
        let report = plan::apply(&Plan { run, changes }, &self.store, &mut self.record);
        assert!(
            report.agents.iter().all(|a| a.outcome == Outcome::Applied),
            "{:?}",
            report.agents
        );
    }

    pub(super) fn install(&mut self, want: &Selection) -> Vec<Change> {
        let changes = self.plan(want).expect("plans");
        self.apply(changes.clone());
        changes
    }

    /// The same plan again gives no change, and nothing drifted.
    pub(super) fn replans_to_nothing(&self, want: &Selection) {
        let again = self.plan(want).expect("plans");
        assert!(again.is_empty(), "{again:?}");
        for report in detect_drift(&self.record, &Probe::default()) {
            assert_eq!(report.drift, Drift::Unchanged, "{:?}", report.target);
        }
    }

    pub(super) fn remove_all(&mut self) {
        let changes = self
            .agent
            .plan_remove(&self.home.env, &self.rec().expect("a record"));
        self.apply(changes);
    }
}

/// The entry mmhmem wants for `binary`.
pub(super) fn wanted_entry(binary: &std::path::Path) -> Value {
    json!({"type": "stdio", "command": binary.to_string_lossy(), "args": ["stdio"]})
}

#[test]
fn the_files_sit_under_the_zcode_home() {
    let fx = fx();
    let zcode = fx.home.home().join(".zcode");
    assert_eq!(
        Zcode::config_file(&fx.home.env),
        zcode.join("cli").join("config.json")
    );
    assert_eq!(
        Zcode::instructions_file(&fx.home.env),
        zcode.join("AGENTS.md")
    );
    assert_eq!(
        Zcode::fallback_file(&fx.home.env),
        fx.home.home().join(".agents").join("mcp.json")
    );
}

#[test]
fn zcodes_defaults_are_memory_and_instructions_and_the_others_keep_theirs() {
    let fx = fx();
    let registry = crate::setup::agents::Registry::builtin(&fx.agent.binary);
    assert_eq!(
        registry.get(AgentId::Zcode).unwrap().default_features(),
        vec![Feature::Mcp, Feature::Instructions]
    );
    // ZCode and Vibe say their own defaults; every other tool keeps the
    // menu's rule (memory, plus the read hook where there is one).
    for agent in registry
        .agents()
        .filter(|a| !matches!(a.id(), AgentId::Zcode | AgentId::Vibe))
    {
        let mut expected = vec![Feature::Mcp];
        if agent.features().contains(&Feature::ReadHook) {
            expected.push(Feature::ReadHook);
        }
        assert_eq!(agent.default_features(), expected, "{}", agent.id().label());
    }
}

#[test]
fn each_of_zcodes_own_folders_and_files_alone_is_found_and_nothing_is_started() {
    for (rel, folder, expected) in [
        (".zcode/cli", true, vec![".zcode/cli"]),
        (".zcode/v2", true, vec![".zcode/v2"]),
        // Writing the settings file creates its `cli` folder, which counts too.
        (CONFIG, false, vec![".zcode/cli", CONFIG]),
        (NOTES, false, vec![NOTES]),
    ] {
        let fx = fx();
        if folder {
            std::fs::create_dir_all(fx.path(rel)).unwrap();
        } else {
            fx.seed(rel, "");
        }
        let paths: Vec<PathBuf> = expected.iter().map(|r| fx.path(r)).collect();
        assert_eq!(
            fx.agent.detect(&fx.home.env),
            Detection::Found {
                version: None,
                paths
            },
            "{rel}"
        );
        assert!(
            fx.home.runner.calls().is_empty(),
            "{rel}: nothing is started"
        );
    }
}

#[test]
fn the_program_counts_but_is_never_started_and_comes_first() {
    let fx = fx();
    let program = fx.home.install_program("zcode");
    let cli = fx.path(".zcode/cli");
    std::fs::create_dir_all(&cli).unwrap();
    assert_eq!(
        fx.agent.detect(&fx.home.env),
        Detection::Found {
            version: None,
            paths: vec![program, cli]
        }
    );
    assert!(fx.home.runner.calls().is_empty(), "the program is not run");
}

#[test]
fn a_home_without_zcodes_own_folders_is_not_found() {
    let fx = fx();
    let not_found = Detection::NotFound {
        reason: "ZCode is not installed".to_owned(),
    };
    assert_eq!(fx.agent.detect(&fx.home.env), not_found);
    // The bare folder, and a file where a folder is expected, prove nothing.
    std::fs::create_dir_all(fx.path(".zcode")).unwrap();
    fx.seed(".zcode/cli", "");
    fx.seed(".zcode/setting.json", "{}");
    assert_eq!(fx.agent.detect(&fx.home.env), not_found);
}

#[test]
fn a_missing_settings_file_is_created_with_only_the_mmhmem_entry() {
    let mut fx = fx();
    let changes = fx.install(&mcp());
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    let file = fx.path(CONFIG);
    assert_eq!(change.file, file);
    assert_eq!(
        change.target,
        Target::JsonEntry {
            file: file.clone(),
            pointer: key_path(&["mcp", "servers", "mmhmem"]).unwrap(),
            managed_keys: Some(key_path(&["type", "command", "args"]).unwrap()),
        }
    );
    assert_eq!(change.action, Action::Add);
    assert!(change.before.is_none());
    assert_eq!(change.missing_parents, Some(3), "mcp, servers and mmhmem");
    assert!(!change.owner_only, "an existing file keeps its permissions");
    assert_eq!(
        change.diff(),
        HIDDEN_DIFF,
        "the file can hold other servers' secrets"
    );
    let summary = &change.summary;
    assert!(
        summary.starts_with("Let ZCode use mmhmem (adds mmhmem to ZCode's server list in ")
            && summary.contains("config.json"),
        "{summary}"
    );
    assert_eq!(
        fx.json(),
        json!({"mcp": {"servers": {"mmhmem": wanted_entry(&fx.agent.binary)}}})
    );
    let rec = fx.rec().unwrap();
    assert_eq!(rec.managed.len(), 1);
    assert!(rec.managed[0].created_file);
    assert_eq!(rec.managed[0].missing_parents, Some(3));
}

#[test]
fn both_features_are_recorded_and_an_unchanged_install_replans_to_nothing() {
    let mut fx = fx();
    let changes = fx.install(&all());
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[1].file, fx.path(NOTES));
    let targets: Vec<Target> = fx
        .rec()
        .unwrap()
        .managed
        .into_iter()
        .map(|e| e.target)
        .collect();
    assert!(matches!(
        &targets[1],
        Target::MarkdownSection { file, section }
            if *file == fx.path(NOTES) && section.as_str() == "routing"
    ));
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

/// The golden file with LF and with CRLF line endings.
fn golden_variants() -> [(&'static str, String); 2] {
    let lf = OTHER_SERVERS.replace("\r\n", "\n");
    [("lf", lf.clone()), ("crlf", lf.replace('\n', "\r\n"))]
}

#[test]
fn over_a_settings_file_with_other_servers_only_the_entry_is_added() {
    for (name, seeded) in golden_variants() {
        let mut fx = fx();
        let file = fx.seed(CONFIG, &seeded);
        let changes = fx.install(&mcp());
        assert_eq!(changes.len(), 1, "{name}");
        assert_eq!(changes[0].action, Action::Add, "{name}");
        assert_eq!(
            changes[0].missing_parents,
            Some(1),
            "{name}: only the `mmhmem` object is created"
        );
        let installed = fx.read(CONFIG);
        let entry = crate::setup::edit::json::get(&installed, &["mcp", "servers", "mmhmem"]);
        assert_eq!(
            entry.unwrap(),
            Some(wanted_entry(&fx.agent.binary)),
            "{name}"
        );
        for path in [
            vec!["mcp", "servers", "context7"],
            vec!["mcp", "servers", "filesystem"],
            vec!["features", "mcp"],
            vec!["plugins"],
            vec!["storage"],
        ] {
            let keep = |text: &str| crate::setup::edit::json::get(text, &path).unwrap();
            assert_eq!(keep(&installed), keep(&seeded), "{name}: {path:?}");
        }
        fx.replans_to_nothing(&mcp());
        fx.remove_all();
        assert_eq!(fx.read(CONFIG), seeded, "{name}: byte-identical");
        assert!(
            fx.rec().unwrap().managed.is_empty(),
            "{name}: the entry left the record"
        );
        assert!(file.is_file(), "{name}: the file stays");
    }
}

#[test]
fn user_keys_inside_the_entry_survive_the_install_and_the_removal() {
    let mut fx = fx();
    let key_line = "      \"env\": {\"MMHMEM_NOTE\": \"keep-me\"}";
    let seeded = format!(
        "{{\n  \"mcp\": {{\n    \"servers\": {{\n      \"mmhmem\": {{\n        \"command\": \
         \"/old/mmhmem\",\n        \"args\": [\"serve\"],\n{key_line}\n      }}\n    }}\n  }}\n}}\n"
    );
    let file = fx.seed(CONFIG, &seeded);
    let changes = fx.install(&mcp());
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, Action::Update);
    assert_eq!(changes[0].missing_parents, Some(0));
    let mut entry = wanted_entry(&fx.agent.binary);
    entry["env"] = json!({"MMHMEM_NOTE": "keep-me"});
    assert_eq!(fx.json()["mcp"]["servers"]["mmhmem"], entry);
    fx.replans_to_nothing(&mcp());
    fx.remove_all();
    let left = fx.read(CONFIG);
    assert_eq!(
        crate::setup::edit::json::get(&left, &["mcp", "servers", "mmhmem"]).unwrap(),
        Some(json!({"env": {"MMHMEM_NOTE": "keep-me"}})),
        "the entry stays while it holds a key of the user's"
    );
    assert!(left.contains(key_line), "byte-identical");
    assert!(file.is_file());
    assert!(fx.rec().unwrap().managed.is_empty());
}

#[test]
fn a_moved_program_updates_the_entry_and_a_matching_one_is_only_tracked() {
    let mut installed = fx();
    installed.install(&mcp());
    let moved = Zcode::new(installed.home.bin().join("new").join("mmhmem"));
    let update = moved
        .plan(&installed.home.env, &mcp(), installed.rec().as_ref())
        .unwrap();
    assert_eq!(update.len(), 1);
    assert_eq!(update[0].action, Action::Update);
    assert_eq!(update[0].missing_parents, Some(3), "kept from the record");
    assert!(
        update[0]
            .summary
            .starts_with("Update mmhmem in ZCode's server list")
    );
    // The exact entry exists but is not recorded: keep it and track it.
    let mut tracked = fx();
    let seeded = format!(
        "{{\n  \"mcp\": {{\n    \"servers\": {{\n      \"mmhmem\": {}\n    }}\n  }}\n}}\n",
        wanted_entry(&tracked.agent.binary)
    );
    tracked.seed(CONFIG, &seeded);
    let keep = tracked.install(&mcp());
    assert_eq!(keep.len(), 1);
    assert_eq!(keep[0].before, keep[0].after, "nothing is rewritten");
    assert!(
        keep[0]
            .summary
            .starts_with("Keep mmhmem in ZCode's server list")
    );
    assert_eq!(tracked.read(CONFIG), seeded);
    tracked.replans_to_nothing(&mcp());
}

#[test]
fn an_invalid_settings_file_is_a_problem_naming_the_file_and_nothing_is_written() {
    let fx = fx();
    let file = fx.seed(CONFIG, "{ \"secret-token-123\": ");
    let problem = fx.plan(&mcp()).unwrap_err();
    assert!(matches!(&problem, AgentProblem::Json { file: f, .. } if *f == file));
    let text = problem.to_string();
    assert!(text.contains("config.json"), "{text}");
    assert!(!text.contains("secret-token-123"), "{text}");
    assert_eq!(fx.read(CONFIG), "{ \"secret-token-123\": ");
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
            .starts_with("Tell ZCode how to use the shared memory (adds a short section to ")
            && changes[0].summary.contains("AGENTS.md"),
        "{}",
        changes[0].summary
    );
    assert!(changes[0].diff().contains("# mmhmem file reading"));
}
