//! Tests of the Vibe integration (vibe-native-setup tasks 1–3): the file
//! paths, the defaults, detection, the server element in Vibe's settings
//! file, the instructions section, switching one feature off and
//! removal. Temporary homes only: the real `~/.vibe` is never read and no
//! program is started (the version double answers `--version`).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::setup::agents::doubles::{Reply, TestHome};
use crate::setup::plan::{self, Action, HIDDEN_DIFF, Outcome, Plan};
use crate::setup::record::{
    AgentRecord, Drift, InstallRecord, Os, Probe, RecordStore, UtcTimestamp, detect_drift,
};

/// A settings file with other servers and unrelated settings, in the shape
/// Vibe writes (golden, hand-written; see the fixtures' README).
pub(super) const OTHER_SERVERS: &str =
    include_str!("../../../tests/fixtures/setup/agents/vibe/config-other-servers.toml");
/// The user's instruction file, without a final newline.
pub(super) const USER_NOTES: &str =
    include_str!("../../../tests/fixtures/setup/agents/vibe/agents-md-other-notes.md");

pub(super) const CONFIG: &str = ".vibe/config.toml";
pub(super) const NOTES: &str = ".vibe/AGENTS.md";

pub(super) struct Fx {
    pub(super) home: TestHome,
    store: RecordStore,
    record: InstallRecord,
    pub(super) agent: Vibe,
}

/// A Linux-rules home with no agent installed.
pub(super) fn fx() -> Fx {
    let home = TestHome::new(Os::Linux);
    let store = RecordStore::new(home.dir.path().join("state"));
    let agent = Vibe::new(home.bin().join("mmhmem"));
    Fx {
        home,
        store,
        record: InstallRecord::new(),
        agent,
    }
}

pub(super) fn want(features: &[Feature]) -> Selection {
    Selection::new().with(AgentId::Vibe, features)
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

    /// `~/.vibe/config.toml` as JSON, by the module rule of `edit::toml`.
    pub(super) fn config(&self) -> Value {
        let text = self.read(CONFIG);
        let servers = crate::setup::edit::toml::element::elements_json(&text, &["mcp_servers"])
            .expect("valid TOML");
        Value::Array(servers)
    }

    pub(super) fn rec(&self) -> Option<AgentRecord> {
        self.record.agents.get(&AgentId::Vibe).cloned()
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

/// mmhmem's element as setup writes it.
fn wanted_element(binary: &std::path::Path) -> Value {
    json!({
        "name": "mmhmem",
        "transport": "stdio",
        "command": [binary.to_string_lossy()],
        "args": ["stdio"],
    })
}

/// A path as the inside of a TOML basic string: Windows paths carry
/// backslashes, which a basic string escapes.
pub(super) fn toml_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "\\\\")
}

#[test]
fn the_files_sit_under_the_vibe_home_and_follow_vibe_home() {
    let one = fx();
    let home = one.home.home().join(".vibe");
    assert_eq!(Vibe::config_file(&one.home.env), home.join("config.toml"));
    assert_eq!(
        Vibe::instructions_file(&one.home.env),
        home.join("AGENTS.md")
    );
    // `VIBE_HOME` moves both files, as it moves Vibe's whole home.
    let mut moved = fx();
    let elsewhere = moved.home.dir.path().join("vibe-elsewhere");
    moved.home.env.dirs.vibe_home = Some(elsewhere.clone());
    assert_eq!(
        Vibe::config_file(&moved.home.env),
        elsewhere.join("config.toml")
    );
    assert_eq!(
        Vibe::instructions_file(&moved.home.env),
        elsewhere.join("AGENTS.md")
    );
}

#[test]
fn vibes_defaults_are_memory_and_instructions_and_the_others_keep_theirs() {
    let fx = fx();
    let registry = crate::setup::agents::Registry::builtin(&fx.agent.binary);
    // Vibe and ZCode say their own defaults; every other tool keeps the
    // menu's rule (memory, plus the read hook where there is one).
    for agent in registry
        .agents()
        .filter(|a| !matches!(a.id(), AgentId::Vibe | AgentId::Zcode))
    {
        let mut expected = vec![Feature::Mcp];
        if agent.features().contains(&Feature::ReadHook) {
            expected.push(Feature::ReadHook);
        }
        assert_eq!(agent.default_features(), expected, "{}", agent.id().label());
    }
    assert_eq!(
        registry.get(AgentId::Vibe).unwrap().default_features(),
        vec![Feature::Mcp, Feature::Instructions]
    );
    assert_eq!(
        registry.get(AgentId::Zcode).unwrap().default_features(),
        vec![Feature::Mcp, Feature::Instructions]
    );
}

#[test]
fn each_of_vibes_own_folders_and_files_alone_is_found_and_nothing_is_started() {
    for (rel, folder, expected) in [
        (".vibe/logs", true, vec![".vibe/logs"]),
        (CONFIG, false, vec![CONFIG]),
        (".vibe/vibehistory", false, vec![".vibe/vibehistory"]),
        (
            ".vibe/trusted_folders.toml",
            false,
            vec![".vibe/trusted_folders.toml"],
        ),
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
fn the_program_comes_first_and_only_its_version_is_asked() {
    let fx = fx();
    let program = fx.home.install_program("vibe");
    std::fs::create_dir_all(fx.path(".vibe/logs")).unwrap();
    fx.home.runner.on(
        "vibe",
        &["--version"],
        vec![Reply::exit(0, "vibe 3.2.3\n", "")],
    );
    assert_eq!(
        fx.agent.detect(&fx.home.env),
        Detection::Found {
            version: Some("3.2.3".to_owned()),
            paths: vec![program.clone(), fx.path(".vibe/logs")]
        }
    );
    assert_eq!(
        fx.home.runner.args_of("vibe"),
        [vec!["--version".to_owned()]],
        "detection asks for the version and nothing else"
    );
    // A program that answers nothing leaves no version.
    fx.home
        .runner
        .on("vibe", &["--version"], vec![Reply::exit(1, "", "nope")]);
    assert_eq!(
        fx.agent.detect(&fx.home.env),
        Detection::Found {
            version: None,
            paths: vec![program, fx.path(".vibe/logs")]
        }
    );
}

#[test]
fn a_home_without_vibes_own_folders_is_not_found() {
    let fx = fx();
    let not_found = Detection::NotFound {
        reason: "Vibe is not installed".to_owned(),
    };
    assert_eq!(fx.agent.detect(&fx.home.env), not_found);
    // The bare folder, and a file where a folder is expected, prove nothing.
    std::fs::create_dir_all(fx.path(".vibe")).unwrap();
    fx.seed(".vibe/logs", "");
    fx.seed(".vibe/settings.toml", "");
    assert_eq!(fx.agent.detect(&fx.home.env), not_found);
}

#[test]
fn a_missing_settings_file_is_created_with_only_the_mmhmem_element() {
    let mut fx = fx();
    let changes = fx.install(&mcp());
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    let file = fx.path(CONFIG);
    assert_eq!(change.file, file);
    assert_eq!(
        change.target,
        Target::TomlArrayElement {
            file: file.clone(),
            key: key_path(&["mcp_servers"]).unwrap(),
            matcher: ElementMatcher::MmhmemServer,
            managed_keys: Some(key_path(&["name", "transport", "command", "args"]).unwrap()),
        }
    );
    assert_eq!(change.action, Action::Add);
    assert!(change.before.is_none());
    assert_eq!(
        change.missing_parents,
        Some(2),
        "the array and the element are created"
    );
    assert!(!change.owner_only, "an existing file keeps its permissions");
    assert_eq!(
        change.diff(),
        HIDDEN_DIFF,
        "the file can hold other servers' secrets"
    );
    let summary = &change.summary;
    assert!(
        summary.starts_with("Let Vibe use mmhmem (adds mmhmem to Vibe's server list in ")
            && summary.contains("config.toml"),
        "{summary}"
    );
    assert_eq!(
        fx.config(),
        json!([wanted_element(&fx.agent.binary)]),
        "only the mmhmem element is in the file"
    );
    let rec = fx.rec().unwrap();
    assert_eq!(rec.managed.len(), 1);
    assert!(rec.managed[0].created_file);
    assert_eq!(rec.managed[0].missing_parents, Some(2));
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
fn over_a_settings_file_with_other_servers_only_the_element_is_added() {
    for (name, seeded) in golden_variants() {
        let mut fx = fx();
        let file = fx.seed(CONFIG, &seeded);
        let changes = fx.install(&mcp());
        assert_eq!(changes.len(), 1, "{name}");
        assert_eq!(changes[0].action, Action::Add, "{name}");
        assert_eq!(
            changes[0].missing_parents,
            Some(1),
            "{name}: the array exists, the element does not"
        );
        let installed = fx.read(CONFIG);
        let element = crate::setup::edit::toml::element::get_element_json(
            &installed,
            &["mcp_servers"],
            "mmhmem",
        )
        .unwrap()
        .expect("mmhmem's element");
        assert_eq!(element, wanted_element(&fx.agent.binary), "{name}");
        // Every other server and every unrelated setting is still there.
        assert!(
            installed.contains("active_model"),
            "{name}: unrelated settings stay"
        );
        let servers =
            crate::setup::edit::toml::element::elements_json(&installed, &["mcp_servers"])
                .unwrap()
                .len();
        assert_eq!(servers, 3, "{name}: two other servers stay");
        fx.replans_to_nothing(&mcp());
        fx.remove_all();
        assert_eq!(fx.read(CONFIG), seeded, "{name}: byte-identical");
        assert!(
            fx.rec().unwrap().managed.is_empty(),
            "{name}: the element left the record"
        );
        assert!(file.is_file(), "{name}: the file stays");
    }
}

#[test]
fn user_keys_inside_the_element_survive_the_install_and_are_not_drift() {
    let mut fx = fx();
    let seeded = "\
active_model = \"mistral-large-4-0\"\n\
\n\
[[mcp_servers]]\n\
name = \"other\"\n\
transport = \"stdio\"\n\
command = \"npx\"\n\
\n\
[[mcp_servers]]\n\
name = \"mmhmem\"\n\
transport = \"stdio\"\n\
command = [\"/old/mmhmem\"]\n\
args = [\"serve\"]\n\
prompt = \"the user's own hint\" # kept\n\
";
    let file = fx.seed(CONFIG, seeded);
    let changes = fx.install(&mcp());
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, Action::Update);
    assert_eq!(changes[0].missing_parents, Some(0));
    let installed = fx.read(CONFIG);
    let element =
        crate::setup::edit::toml::element::get_element_json(&installed, &["mcp_servers"], "mmhmem")
            .unwrap()
            .expect("mmhmem's element");
    assert_eq!(
        element["prompt"], "the user's own hint",
        "the user's key stays"
    );
    assert!(installed.contains("# kept"), "the user's comment stays");
    assert!(
        installed.contains("name = \"other\""),
        "the other server stays"
    );
    fx.replans_to_nothing(&mcp());
    // The element goes whole, as `vibe mcp remove` takes it: Vibe refuses
    // its whole settings file while an element is invalid (Requirement 5.3).
    fx.remove_all();
    let left = fx.read(CONFIG);
    assert!(
        !left.contains("mmhmem") && !left.contains("prompt"),
        "mmhmem's element is gone with the user keys inside it: {left}"
    );
    assert!(left.contains("name = \"other\""), "the other server stays");
    assert!(file.is_file());
    assert!(fx.rec().unwrap().managed.is_empty());
}
