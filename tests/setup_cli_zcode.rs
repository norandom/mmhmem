//! `mmhmem setup` for ZCode, from a first install to the removal
//! (zcode-native-setup task 8; Requirements 1, 2, 4, 5, 6 and 7).
//!
//! These tests drive the setup flow that `mmhmem setup` runs, on a temporary
//! home: the install, the re-run and the guarded cases go through the run
//! without a terminal (`fallback::run_default`, which the install script
//! starts with `--bootstrap`), the removal through the menu's own calls
//! (`Flow::begin(Remove)`, the review, `Flow::confirm`). The binary's own
//! `setup` is not started: it would find the real user's home.
//!
//! ZCode is found by its `cli` folder. There is no double for its program:
//! setup must never start it, and the runner panics if it tries. Every other
//! program really runs (the installed program is a copy of the real
//! `mmhmem` binary, on a private store), so the check starts the command
//! ZCode's settings file names and completes a real handshake. Nothing
//! outside the temporary folder is read or written.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mmhmem::setup::agents::{
    CommandOutput, CommandRunner, Env, Invocation, RunError, ScanEnv, SystemRunner,
};
use mmhmem::setup::check::agent::{McpProbe, ServerProbe};
use mmhmem::setup::check::{McpCheck, Registration};
use mmhmem::setup::record::{Os, RecordStore, ReleaseTag, UtcTimestamp};
use mmhmem::setup::ui::fallback::run_default;
use mmhmem::setup::ui::flow::{
    Confirmed, Deps, Flow, HomeAction, Newest, Next, Progress, Releases, Restart, Resumed,
};
use mmhmem::setup::user_path::NoUserPath;
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_mmhmem");
/// A settings file with other servers and unrelated settings (golden).
const OTHER_SERVERS: &str = include_str!("fixtures/setup/agents/zcode/config-other-servers.json");
/// The user's instruction file, without a final newline.
const USER_NOTES: &str = include_str!("fixtures/setup/agents/zcode/agents-md-other-notes.md");

const CONFIG: &str = ".zcode/cli/config.json";
const NOTES: &str = ".zcode/AGENTS.md";
const FALLBACK: &str = ".agents/mcp.json";

/// What the results must say about the ZCode check (Requirement 5.3).
const NOTE: &str = "● ZCode — ZCode has no command that lists its servers, so only its \
                    settings file was checked";

/// The variables that keep a started `mmhmem` on the private store and off
/// any worker model (a removed variable would fall back to the machine's
/// `.mmhmem.json`; see `tests/local_stdio.rs`).
fn private_env(data: &Path) -> [(&'static str, String); 5] {
    [
        ("AGENT_MEM_DATA_DIR", data.to_string_lossy().into_owned()),
        ("MMHMEM_NO_UPDATE_CHECK", "1".to_owned()),
        ("WORKER_API_URL", String::new()),
        ("WORKER_MODEL", String::new()),
        ("WORKER_API_KEY", String::new()),
    ]
}

/// Every program really runs, on the private store, except ZCode's own:
/// starting it would open the desktop app (Requirement 3.3).
struct Runner {
    data: PathBuf,
}

impl CommandRunner for Runner {
    fn run(&self, invocation: &Invocation) -> Result<CommandOutput, RunError> {
        assert_ne!(
            invocation.program_name(),
            "zcode",
            "setup tried to start ZCode's program: {:?}",
            invocation.program
        );
        let mut real = invocation.clone();
        for (key, value) in private_env(&self.data) {
            real = real.env(key, value);
        }
        SystemRunner.run(&real)
    }
}

/// The real MCP check of the registration read from ZCode's settings file,
/// with the private store added to its environment.
struct PrivateStore(PathBuf);

impl McpProbe for PrivateStore {
    fn probe(&self, registration: &Registration) -> McpCheck {
        let mut registration = registration.clone();
        for (key, value) in private_env(&self.0) {
            registration = registration.with_env(key, value);
        }
        ServerProbe.probe(&registration)
    }
}

fn rel_path(root: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s))
}

/// A temporary folder with the home (where ZCode is installed), the `PATH`
/// folder, the private store, the install record folder and the program.
struct Home {
    dir: tempfile::TempDir,
    runs: Arc<AtomicU32>,
}

impl Home {
    /// A home where ZCode is installed (its `cli` folder) and nothing else is.
    fn new() -> Self {
        let home = Self::bare();
        std::fs::create_dir_all(home.path(".zcode/cli")).unwrap();
        home
    }

    /// An empty home: no tool is installed.
    fn bare() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = Self {
            dir,
            runs: Arc::new(AtomicU32::new(0)),
        };
        for folder in [home.home(), home.bin(), home.data()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        home
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn path(&self, rel: &str) -> PathBuf {
        rel_path(&self.home(), rel)
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let file = self.path(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }

    /// The installed program the agents launch (setup copies `BIN` there).
    fn binary(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "mmhmem.exe"
        } else {
            "mmhmem"
        };
        self.dir.path().join("programs").join(name)
    }

    fn program(&self) -> String {
        self.binary().to_string_lossy().into_owned()
    }

    fn store(&self) -> RecordStore {
        RecordStore::new(self.dir.path().join("state"))
    }

    fn deps(&self) -> Deps {
        let mut dirs = ScanEnv::new(Os::current(), self.home());
        dirs.appdata = Some(self.path("AppData/Roaming"));
        dirs.local_app_data = Some(self.path("AppData/Local"));
        dirs.user_path = Some(vec![self.bin()]);
        let env = Env::new(dirs, Arc::new(Runner { data: self.data() }))
            .with_worker_configured(false)
            .with_mcp_probe(Arc::new(PrivateStore(self.data())));
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        let runs = self.runs.clone();
        Deps {
            install_from: Some(PathBuf::from(BIN)),
            paths: Arc::new(NoUserPath),
            releases: Releases {
                keys: Vec::new(),
                ..Releases::github()
            },
            // One second per run, so every run has its own backup folder.
            now: Arc::new(move || {
                let n = runs.fetch_add(1, Ordering::SeqCst);
                let at = format!("2026-12-08T10:{:02}:{:02}Z", n / 60, n % 60);
                UtcTimestamp::try_from(at).unwrap()
            }),
            memories: None,
            restart: Restart::default(),
            in_use: Arc::new(|_| false),
            models: Arc::new(|_, _| None),
            ..Deps::new(
                env,
                self.store(),
                self.binary(),
                ReleaseTag::try_from(version).unwrap(),
            )
        }
    }

    /// `mmhmem setup` without a terminal: its exit code and what it printed.
    fn setup(&self) -> (i32, String) {
        let mut flow = Flow::load(self.deps());
        flow.set_newest(Newest::Unknown);
        let mut out = Vec::new();
        let code = run_default(&mut flow, &mut out);
        (code, String::from_utf8(out).unwrap())
    }

    /// `install.json`, parsed.
    fn record(&self) -> Value {
        let text = std::fs::read_to_string(self.store().record_path()).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// mmhmem's server entry as setup writes it (Requirement 1.4).
fn server_entry(home: &Home) -> Value {
    json!({"type": "stdio", "command": home.program(), "args": ["stdio"]})
}

fn zcode(record: &Value) -> &Value {
    &record["agents"]["zcode"]
}

/// The record lists both entries and both features, with no step to do.
fn assert_recorded(home: &Home, created_files: bool) {
    let record = home.record();
    assert_eq!(
        zcode(&record)["features"],
        json!({"mcp": true, "instructions": true})
    );
    let managed = zcode(&record)["managed"].as_array().unwrap();
    assert_eq!(managed.len(), 2, "{managed:?}");
    assert_eq!(managed[0]["kind"], "json_entry", "{}", managed[0]);
    assert_eq!(managed[0]["file"], json!(home.path(CONFIG)));
    assert_eq!(managed[0]["pointer"], json!(["mcp", "servers", "mmhmem"]));
    assert_eq!(
        managed[0]["managed_keys"],
        json!(["type", "command", "args"])
    );
    assert_eq!(managed[1]["kind"], "markdown_section", "{}", managed[1]);
    assert_eq!(managed[1]["file"], json!(home.path(NOTES)));
    assert_eq!(managed[1]["section"], "routing");
    // `created_file` is left out of the record when it is false.
    assert!(
        managed.iter().all(|e| {
            e["state"] == "done" && e["created_file"].as_bool().unwrap_or(false) == created_files
        }),
        "{managed:?}"
    );
    assert_eq!(zcode(&record)["pending_user_steps"], json!([]));
}

/// The check passed its five steps and skipped the two ZCode has no
/// counterpart for.
fn assert_checked(home: &Home) {
    let last = zcode(&home.record())["last_check"].clone();
    assert_eq!(last["result"], "pass", "{last}");
    let outcome = |step: &str| {
        last["details"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["step"] == step)
            .map(|d| d["outcome"].clone())
            .unwrap_or(Value::Null)
    };
    for step in [
        "registration",
        "handshake",
        "tools_list",
        "status_tool",
        "config_load",
    ] {
        assert_eq!(outcome(step), "pass", "{step}: {last}");
    }
    for step in ["agent_command", "hook_sample"] {
        assert_eq!(outcome(step), "skipped", "{step}: {last}");
    }
}

/// The record lists both entries, both features and no step to do; the check
/// passed its five steps and skipped the two ZCode has no counterpart for.
fn assert_installed(home: &Home, created_files: bool) {
    assert_recorded(home, created_files);
    assert_checked(home);
}

#[test]
fn a_clean_install_writes_both_files_passes_the_check_and_records_both() {
    let home = Home::new();
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    // ZCode loads servers and instructions from these two files (Req 1.1, 2.1).
    assert_eq!(
        serde_json::from_str::<Value>(&home.read(CONFIG)).unwrap(),
        json!({"mcp": {"servers": {"mmhmem": server_entry(&home)}}})
    );
    let notes = home.read(NOTES);
    assert!(
        notes.starts_with(
            "<!-- mmhmem:routing:start -->\n<!-- mmhmem:routing:prefix=none -->\n\
             # mmhmem file reading\n"
        ) && notes.ends_with("<!-- mmhmem:routing:end -->\n"),
        "{notes}"
    );
    // The review never showed the settings file's contents (Requirement 1.5).
    assert!(
        !output.contains("\"servers\"") && !output.contains("\"type\": \"stdio\""),
        "{output}"
    );
    assert!(
        output.contains("Let ZCode use mmhmem (adds mmhmem to ZCode's server list in "),
        "{output}"
    );
    assert!(
        output.contains("Tell ZCode how to use the shared memory"),
        "{output}"
    );
    // The check started the entry's command and says what it could not ask
    // (Requirements 5.1 and 5.3); only a new session is left (7.2).
    assert!(
        output.contains("✔ ZCode — mmhmem connected, 10 tools"),
        "{output}"
    );
    assert!(output.contains(NOTE), "{output}");
    assert!(output.contains("ZCode: start a new session."), "{output}");
    assert!(!output.contains("restart ZCode"), "{output}");
    let record = home.record();
    let agents: Vec<&String> = record["agents"].as_object().unwrap().keys().collect();
    assert_eq!(agents, ["zcode"], "only ZCode is installed");
    assert_installed(&home, true);
    // A second run has nothing to change (Requirement 6.5).
    let (code, again) = home.setup();
    assert_eq!(code, 0, "{again}");
    assert!(again.contains("Everything is current"), "{again}");
}

#[cfg(unix)]
#[test]
fn a_settings_file_setup_creates_is_private_like_the_one_zcode_writes() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    assert_eq!(home.setup().0, 0);
    let mode = |rel: &str| {
        std::fs::metadata(home.path(rel))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(mode(CONFIG), 0o600);
    assert_eq!(mode(NOTES), 0o600);
}

#[test]
fn a_fallback_file_with_servers_skips_zcode_and_writes_nothing() {
    let home = Home::new();
    home.write(FALLBACK, r#"{"mcpServers": {"files": {"command": "npx"}}}"#);
    let (code, output) = home.setup();
    // Requirement 4.1: both files and the number of servers are named, and
    // the user is told what to do.
    for part in [
        "ZCode was skipped",
        "only while",
        "lists no server",
        "1 server",
        "add it in ZCode's settings first, then run setup again",
    ] {
        assert!(output.contains(part), "{part}: {output}");
    }
    // Both files are named, with the home folder shown as `~` (like every
    // other path in the results).
    let shown = |rel: &str| {
        home.path(rel)
            .display()
            .to_string()
            .replace(&home.home().display().to_string(), "~")
    };
    assert!(
        output.contains(&shown(FALLBACK)) && output.contains(&shown(CONFIG)),
        "{output}"
    );
    assert_ne!(
        code, 0,
        "an install without any tool is not a success: {output}"
    );
    assert!(!home.path(CONFIG).exists(), "nothing was written for ZCode");
    assert!(!home.path(NOTES).exists(), "nothing was written for ZCode");
    // The record claims nothing for ZCode: no feature, nothing managed. As
    // for every tool skipped at planning, it only remembers the choice, so
    // the next run offers both features again.
    let record = home.record();
    let agent = &zcode(&record);
    assert_eq!(agent["features"], json!({}), "{agent}");
    assert_eq!(agent["managed"], json!([]), "{agent}");
    assert_eq!(agent["skipped"], json!(["mcp", "instructions"]), "{agent}");
}

#[test]
fn servers_switched_off_in_zcode_fail_the_check_and_the_files_are_restored() {
    let home = Home::new();
    // ZCode is found by this file; it switches every server off.
    let seeded = "{\n  \"features\": {\n    \"mcp\": false\n  }\n}\n";
    home.write(CONFIG, seeded);
    let (code, output) = home.setup();
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains(
            "✘ ZCode — mmhmem is switched off in ZCode. What you can do: switch mmhmem on \
             in ZCode's settings, or run the installer again."
        ),
        "{output}"
    );
    assert!(
        output.contains("Restored your original ZCode settings."),
        "{output}"
    );
    assert!(!output.contains(NOTE), "no note after a failure: {output}");
    assert_eq!(home.read(CONFIG), seeded, "the user's file is back");
    assert!(
        !home.path(NOTES).exists(),
        "the instruction file is gone again"
    );
    // The rollback took the tool out of the record as well, so the next run
    // offers both features again: once the servers are switched back on,
    // ZCode is set up over the user's settings file.
    let record = home.record();
    assert_eq!(record["agents"], json!({}), "{record}");
    home.write(CONFIG, "{\n  \"features\": {\n    \"mcp\": true\n  }\n}\n");
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    assert!(
        output.contains("✔ ZCode — mmhmem connected, 10 tools"),
        "{output}"
    );
    let record = home.record();
    let managed = zcode(&record)["managed"].as_array().unwrap();
    assert_eq!(managed.len(), 2, "{managed:?}");
}

/// Seeds the user's own settings file and instruction file, installs over
/// them and returns the two files.
fn install_over_user_files(home: &Home) -> (PathBuf, PathBuf) {
    let config = home.write(CONFIG, OTHER_SERVERS);
    let notes = home.write(NOTES, USER_NOTES);
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    let installed: Value = serde_json::from_str(&home.read(CONFIG)).unwrap();
    assert_eq!(installed["mcp"]["servers"]["mmhmem"], server_entry(home));
    assert!(
        home.read(NOTES).starts_with(USER_NOTES),
        "the notes stay first"
    );
    assert_installed(home, false);
    (config, notes)
}

/// "Remove mmhmem" from the menu: the review lists the removal from both
/// files, then it is confirmed. The results.
fn remove(home: &Home, files: [&Path; 2]) -> Progress {
    let mut flow = Flow::load(home.deps());
    flow.set_newest(Newest::Unknown);
    assert_eq!(flow.begin(&HomeAction::Remove), Next::Review);
    let review: Vec<String> = flow
        .review()
        .groups
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.summary.clone()))
        .collect();
    for file in files {
        let shown = format!("Remove mmhmem from ZCode (changes {})", file.display())
            .replace(&home.home().display().to_string(), "~");
        assert!(review.contains(&shown), "{shown}: {review:#?}");
    }
    assert_eq!(flow.confirm(), Confirmed::Done);
    flow.progress().unwrap().clone()
}

#[test]
fn removing_mmhmem_takes_out_both_entries_and_leaves_the_rest_byte_identical() {
    let home = Home::new();
    let (config, notes) = install_over_user_files(&home);
    let progress = remove(&home, [&config, &notes]);
    assert_eq!(progress.code, 0, "{progress:#?}");
    let lines = progress.all_lines();
    assert!(
        lines.contains(&"ZCode: 2 change(s) made.".to_owned()),
        "{lines:?}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("mmhmem was removed.")
    );
    assert!(progress.next_steps.is_empty(), "{progress:#?}");
    // Everything else in both files is byte for byte as the user had it
    // (Requirement 6.2); nothing of ZCode is left in the record.
    assert_eq!(home.read(CONFIG), OTHER_SERVERS);
    assert_eq!(home.read(NOTES), USER_NOTES);
    assert_eq!(home.store().load().unwrap(), None);
    assert!(!home.binary().exists());
}

/// An install made before a release supported ZCode, ZCode installed
/// afterwards, then the update to that release: the run the update starts
/// offers ZCode with its default features, as a reviewed change, and only
/// ZCode's files change (Requirement 8).
#[test]
fn an_install_made_before_zcode_is_offered_zcode_by_the_update() {
    // Before: Antigravity only (found by its CLI data folder); no ZCode.
    let home = Home::bare();
    std::fs::create_dir_all(home.path(".gemini/antigravity-cli")).unwrap();
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    let before = home.record();
    assert!(before["agents"].get("zcode").is_none(), "{before}");
    let kept = before["agents"]["antigravity"]["features"].clone();
    // ZCode is installed later; the update to v1.2.2 starts its run.
    std::fs::create_dir_all(home.path(".zcode/cli")).unwrap();
    let offered = ReleaseTag::try_from("v1.2.2".to_owned()).unwrap();
    let mut deps = home.deps();
    deps.restart.resumed = Some(offered.clone());
    deps.restart.updated_from = Some(ReleaseTag::try_from("v1.2.0".to_owned()).unwrap());
    let mut flow = Flow::load(deps);
    assert_eq!(flow.resume(), Some(Resumed::Review(offered)));
    let review: Vec<String> = flow
        .update_review()
        .groups
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.summary.clone()))
        .collect();
    assert_eq!(review.len(), 2, "{review:?}");
    assert!(review[0].starts_with("Let ZCode use mmhmem"), "{review:?}");
    assert!(review[1].starts_with("Tell ZCode how to use"), "{review:?}");
    assert_eq!(flow.confirm(), Confirmed::Done);
    let progress = flow.progress().unwrap();
    assert_eq!(progress.code, 0, "{progress:#?}");
    let lines = progress.all_lines();
    assert!(
        lines.contains(&"ZCode: 2 change(s) made.".to_owned()),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.starts_with("✔ ZCode")), "{lines:?}");
    assert_installed(&home, true);
    // Antigravity's recorded choices are kept as they were.
    let after = home.record();
    assert_eq!(after["agents"]["antigravity"]["features"], kept);
    assert_eq!(
        after["agents"]["antigravity"]["managed"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

/// The install command run again on an install made before ZCode was
/// supported, with ZCode installed since: the path the install script
/// takes on an installed system (it asks to update and plans in the same
/// process). ZCode is offered in the review, and only ZCode's files change
/// (Requirement 8).
#[test]
fn the_install_command_run_again_offers_zcode_to_an_install_made_before_it() {
    // An earlier release installed Antigravity only.
    let home = Home::bare();
    std::fs::create_dir_all(home.path(".gemini/antigravity-cli")).unwrap();
    let mut deps = home.deps();
    deps.version = ReleaseTag::try_from("v1.2.0".to_owned()).unwrap();
    let mut flow = Flow::load(deps);
    flow.set_newest(Newest::Unknown);
    let mut out = Vec::new();
    let code = run_default(&mut flow, &mut out);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    let before = home.record();
    assert!(before["agents"].get("zcode").is_none(), "{before}");
    assert_eq!(before["release"], "v1.2.0");

    // ZCode is installed later; the installer of v1.2.2 runs again and is
    // answered yes twice (update, apply).
    std::fs::create_dir_all(home.path(".zcode/cli")).unwrap();
    let mut deps = home.deps();
    deps.version = ReleaseTag::try_from("v1.2.2".to_owned()).unwrap();
    let mut flow = Flow::load(deps);
    flow.set_newest(Newest::Unknown);
    let mut input = b"y\ny\n".as_slice();
    let mut out = Vec::new();
    let code = mmhmem::setup::ui::update::bootstrap(&mut flow, &mut input, &mut out);
    let said = String::from_utf8(out).unwrap();
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("mmhmem v1.2.0 is set up. This installer has v1.2.2."),
        "{said}"
    );
    assert!(said.contains("+ Let ZCode use mmhmem"), "{said}");
    assert!(
        said.contains("+ Tell ZCode how to use the shared memory"),
        "{said}"
    );
    assert!(said.contains("ZCode: 2 change(s) made."), "{said}");
    assert!(said.lines().any(|l| l.starts_with("✔ ZCode")), "{said}");
    assert_installed(&home, true);
    let after = home.record();
    assert_eq!(after["release"], "v1.2.2");
    assert_eq!(
        after["agents"]["antigravity"]["features"],
        before["agents"]["antigravity"]["features"]
    );
}
