//! `mmhmem setup` for Vibe, from a first install to the removal
//! (vibe-native-setup task 6; Requirements 1, 2, 4, 5, 6 and 7).
//!
//! These tests drive the setup flow that `mmhmem setup` runs, on a
//! temporary home: the install, the re-run and the guarded cases go
//! through the run without a terminal (`fallback::run_default`, which the
//! install script starts with `--bootstrap`), the removal through the
//! menu's own calls (`Flow::begin(Remove)`, the review, `Flow::confirm`).
//! The binary's own `setup` is not started: it would find the real user's
//! home.
//!
//! Vibe is found by its `logs` folder. There is no double for its program:
//! detection only asks it for `--version`, and the runner panics if it
//! tries anything else. Every other program really runs (the installed
//! program is a copy of the real `mmhmem` binary, on a private store), so
//! the check starts the command Vibe's settings file names and completes
//! a real handshake. Nothing outside the temporary folder is read or
//! written.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mmhmem::setup::agents::{
    CommandOutput, CommandRunner, Env, Invocation, RunError, ScanEnv, SystemRunner,
};
use mmhmem::setup::check::agent::{McpProbe, ServerProbe};
use mmhmem::setup::check::{McpCheck, Registration};
use mmhmem::setup::record::{Os, RecordStore, ReleaseTag, UtcTimestamp, vibe_command};
use mmhmem::setup::ui::fallback::run_default;
use mmhmem::setup::ui::flow::{
    Confirmed, Deps, Flow, HomeAction, Newest, Next, Progress, Releases, Restart, Resumed,
};
use mmhmem::setup::user_path::NoUserPath;
use serde_json::json;

const BIN: &str = env!("CARGO_BIN_EXE_mmhmem");
/// A settings file with other servers and unrelated settings (golden).
const OTHER_SERVERS: &str = include_str!("fixtures/setup/agents/vibe/config-other-servers.toml");
/// The user's instruction file, without a final newline.
const USER_NOTES: &str = include_str!("fixtures/setup/agents/vibe/agents-md-other-notes.md");

const CONFIG: &str = ".vibe/config.toml";
const NOTES: &str = ".vibe/AGENTS.md";
const SKILL: &str = ".vibe/skills/unified-memory/SKILL.md";
const HOOKS: &str = ".vibe/hooks.toml";

/// What the results must say about the Vibe check (Requirement 4.3).
const NOTE: &str = "● Vibe — Vibe has no command that lists its servers, so only its \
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

/// Every program really runs, on the private store, except Vibe's own:
/// detection may ask for `--version` and nothing else (Requirement 3.3).
struct Runner {
    data: PathBuf,
}

impl CommandRunner for Runner {
    fn run(&self, invocation: &Invocation) -> Result<CommandOutput, RunError> {
        assert!(
            invocation.program_name() != "vibe" || invocation.args.iter().all(|a| a == "--version"),
            "setup tried to start Vibe's program: {:?} {:?}",
            invocation.program,
            invocation.args
        );
        let mut real = invocation.clone();
        for (key, value) in private_env(&self.data) {
            real = real.env(key, value);
        }
        SystemRunner.run(&real)
    }
}

/// The real MCP check of the registration read from Vibe's settings file,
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

/// A temporary folder with the home (where Vibe is installed), the `PATH`
/// folder, the private store, the install record folder and the program.
struct Home {
    dir: tempfile::TempDir,
    runs: Arc<AtomicU32>,
}

impl Home {
    /// A home where Vibe is installed (its `logs` folder) and nothing
    /// else is.
    fn new() -> Self {
        let home = Self::bare();
        std::fs::create_dir_all(home.path(".vibe/logs")).unwrap();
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
    fn record(&self) -> serde_json::Value {
        let text = std::fs::read_to_string(self.store().record_path()).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// mmhmem's element as setup writes it (Requirement 1.4).
fn server_element(home: &Home) -> serde_json::Value {
    json!({
        "name": "mmhmem",
        "transport": "stdio",
        "command": [home.program()],
        "args": ["stdio"],
    })
}

/// mmhmem's element of `~/.vibe/config.toml`, as JSON.
fn element(home: &Home) -> serde_json::Value {
    mmhmem::setup::edit::toml::element::get_element_json(
        &home.read(CONFIG),
        &["mcp_servers"],
        "mmhmem",
    )
    .unwrap()
    .expect("mmhmem's element")
}

fn vibe(record: &serde_json::Value) -> &serde_json::Value {
    &record["agents"]["vibe"]
}

/// The record lists all four features, with no step to do.
fn assert_features(home: &Home) {
    let record = home.record();
    assert_eq!(
        vibe(&record)["features"],
        json!({"mcp": true, "skill": true, "instructions": true, "read_hook": true})
    );
    assert_eq!(vibe(&record)["pending_user_steps"], json!([]));
}

/// The record lists all four managed entries in feature order: the
/// identifying fields of each, and `created_file` — left out of the
/// record when it is false — following the install for the shared
/// files, always true for the skill and the hook file mmhmem owns.
fn assert_managed(home: &Home, created_files: bool) {
    let record = home.record();
    let managed = vibe(&record)["managed"].as_array().unwrap().clone();
    // The record's own `created_file`, against what it must be: true for
    // the skill and the hook file mmhmem owns, the install's answer for
    // the two shared files (a false is omitted from the record).
    let created = |n: usize| {
        json!(if n == 1 || n == 3 {
            true
        } else {
            created_files
        })
    };
    let seen: Vec<serde_json::Value> = managed
        .iter()
        .map(|e| {
            json!({
                "kind": e["kind"], "file": e["file"], "key": e["key"],
                "matcher": e["matcher"], "managed_keys": e["managed_keys"],
                "section": e["section"], "state": e["state"],
                "created_file": e.get("created_file").cloned().unwrap_or(json!(false)),
            })
        })
        .collect();
    let want = json!([
        {"kind": "toml_array_element", "file": home.path(CONFIG),
         "key": ["mcp_servers"], "matcher": "mmhmem_server",
         "managed_keys": ["name", "transport", "command", "args"],
         "section": null, "state": "done", "created_file": created(0)},
        {"kind": "file", "file": home.path(SKILL),
         "key": null, "matcher": null, "managed_keys": null,
         "section": null, "state": "done", "created_file": created(1)},
        {"kind": "markdown_section", "file": home.path(NOTES),
         "key": null, "matcher": null, "managed_keys": null,
         "section": "routing", "state": "done", "created_file": created(2)},
        {"kind": "toml_array_element", "file": home.path(HOOKS),
         "key": ["hooks"], "matcher": "mmhmem_read_hook",
         "managed_keys": ["name", "type", "match", "command", "timeout"],
         "section": null, "state": "done", "created_file": created(3)},
    ]);
    assert_eq!(json!(seen), want, "{managed:?}");
}

/// The record lists all four entries and features, with no step to do.
fn assert_recorded(home: &Home, created_files: bool) {
    assert_features(home);
    assert_managed(home, created_files);
}

/// The check passed its five steps and skipped the two Vibe has no
/// counterpart for: no listing command, and a hook sample that stays
/// inactive without a worker model.
fn assert_checked(home: &Home) {
    let last = vibe(&home.record())["last_check"].clone();
    assert_eq!(last["result"], "pass", "{last}");
    let outcome = |step: &str| {
        last["details"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["step"] == step)
            .map(|d| d["outcome"].clone())
            .unwrap_or(serde_json::Value::Null)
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

/// The record lists all four entries, features and no step to do; the
/// check passed its five steps and skipped the two Vibe has no
/// counterpart for.
fn assert_installed(home: &Home, created_files: bool) {
    assert_recorded(home, created_files);
    assert_checked(home);
}

/// The hook element Vibe loads: one fail-open pre_tool hook (vibe-read-hook
/// Requirement 2.1).
fn assert_hook_element(home: &Home) {
    let hooks = mmhmem::setup::edit::toml::element::get_element_json(
        &home.read(HOOKS),
        &["hooks"],
        "mmhmem-read-routing",
    )
    .unwrap()
    .expect("the hook element");
    assert_eq!(hooks["type"], json!("pre_tool"));
    assert_eq!(
        hooks["match"],
        json!("re:^(file_system\\.)?(read_file|bash|git_bash|powershell|process_start)$")
    );
    assert_eq!(hooks["timeout"], json!({"$float": "10.0"}));
    assert_eq!(hooks["strict"], json!(null), "Vibe must fail open");
    // Windows uses Git Bash when installed and PowerShell otherwise.
    let command = hooks["command"].as_str().expect("a hook command");
    assert!(
        [true, false].into_iter().any(|bash| {
            vibe_command(&home.binary(), Os::current(), bash).as_deref() == Ok(command)
        }),
        "unexpected Vibe hook command {command:?}"
    );
}

/// The review never showed the settings file's contents (Requirement 1.5);
/// the four change summaries, the check's result — which says what it
/// could not ask, and that the hook stays inactive without a worker
/// model — and only a new session left (vibe-read-hook Req 5.2, 6.3).
fn assert_install_output(output: &str) {
    assert!(
        !output.contains("[[mcp_servers]]") && !output.contains("transport ="),
        "{output}"
    );
    assert!(
        output.contains("Let Vibe use mmhmem (adds mmhmem to Vibe's server list in "),
        "{output}"
    );
    assert!(
        output.contains("Tell Vibe how to use the shared memory"),
        "{output}"
    );
    assert!(output.contains("Give Vibe the memory guide"), "{output}");
    assert!(
        output.contains("Send Vibe's large file reads through mmhmem"),
        "{output}"
    );
    assert!(
        output.contains("✔ Vibe — mmhmem connected, 10 tools"),
        "{output}"
    );
    assert!(output.contains(NOTE), "{output}");
    assert!(
        output.contains("stays inactive until a worker model is set up"),
        "{output}"
    );
    assert!(output.contains("Vibe: start a new session."), "{output}");
}

#[test]
fn a_clean_install_writes_both_files_passes_the_check_and_records_both() {
    let home = Home::new();
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    // Vibe loads servers and instructions from these two files (Req 1.1, 2.1).
    assert_eq!(element(&home), server_element(&home));
    let notes = home.read(NOTES);
    assert!(
        notes.starts_with(
            "<!-- mmhmem:routing:start -->\n<!-- mmhmem:routing:prefix=none -->\n\
             # mmhmem file reading\n"
        ) && notes.ends_with("<!-- mmhmem:routing:end -->\n"),
        "{notes}"
    );
    // The skill is the embedded guide verbatim (vibe-read-hook Req 4.1).
    assert_eq!(
        home.read(SKILL),
        include_str!("../deploy/skills/unified-memory/SKILL.md")
    );
    // The hook element Vibe loads: one fail-open pre_tool hook.
    assert_hook_element(&home);
    // The review, the check's result and the next steps (Requirements
    // 1.5, 4.1, 4.3 and 6.2; vibe-read-hook Requirements 5.2 and 6.3).
    assert_install_output(&output);
    let record = home.record();
    let agents: Vec<&String> = record["agents"].as_object().unwrap().keys().collect();
    assert_eq!(agents, ["vibe"], "only Vibe is installed");
    assert_installed(&home, true);
    // A second run has nothing to change (Requirement 5.5).
    let (code, again) = home.setup();
    assert_eq!(code, 0, "{again}");
    assert!(again.contains("Everything is current"), "{again}");
}

#[cfg(unix)]
#[test]
fn a_settings_file_setup_creates_is_private_like_the_one_vibe_writes() {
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
fn an_inline_servers_array_skips_vibe_and_writes_nothing() {
    let home = Home::new();
    home.write(
        CONFIG,
        "mcp_servers = [{ name = \"other\", transport = \"stdio\", command = \"npx\" }]\n",
    );
    let (code, output) = home.setup();
    // The shared array cannot take an element without being rewritten, so
    // Vibe is skipped and the file named.
    for part in [
        "Vibe was skipped",
        "config.toml",
        "unsupported table layout",
    ] {
        assert!(output.contains(part), "{part}: {output}");
    }
    assert_ne!(
        code, 0,
        "an install without any tool is not a success: {output}"
    );
    assert!(!home.path(NOTES).exists(), "nothing was written for Vibe");
    // The record claims nothing for Vibe: no feature, nothing managed. As
    // for every tool skipped at planning, it only remembers the choice, so
    // the next run offers both features again.
    let record = home.record();
    let agent = &vibe(&record);
    assert_eq!(agent["features"], json!({}), "{agent}");
    assert_eq!(agent["managed"], json!([]), "{agent}");
    assert_eq!(
        agent["skipped"],
        json!(["mcp", "skill", "instructions", "read_hook"]),
        "{agent}"
    );
}

#[test]
fn servers_switched_off_in_vibe_fail_the_check_and_the_files_are_restored() {
    let home = Home::new();
    // Vibe is found by this file; it switches every server off.
    let seeded = "enable_mcp = false\n";
    home.write(CONFIG, seeded);
    let (code, output) = home.setup();
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains(
            "✘ Vibe — mmhmem is switched off in Vibe. What you can do: switch mmhmem on in \
             Vibe's settings, or run the installer again."
        ),
        "{output}"
    );
    assert!(
        output.contains("Restored your original Vibe settings."),
        "{output}"
    );
    assert!(!output.contains(NOTE), "no note after a failure: {output}");
    assert_eq!(home.read(CONFIG), seeded, "the user's file is back");
    assert!(
        !home.path(NOTES).exists(),
        "the instruction file is gone again"
    );
    assert!(!home.path(SKILL).exists(), "the skill file is gone again");
    assert!(!home.path(HOOKS).exists(), "the hook file is gone again");
    // The rollback took the tool out of the record as well, so the next run
    // offers all four features again: once the servers are switched back
    // on, Vibe is set up over the user's settings file.
    let record = home.record();
    assert_eq!(record["agents"], json!({}), "{record}");
    home.write(CONFIG, "enable_mcp = true\n");
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    assert!(
        output.contains("✔ Vibe — mmhmem connected, 10 tools"),
        "{output}"
    );
    let record = home.record();
    let managed = vibe(&record)["managed"].as_array().unwrap();
    assert_eq!(managed.len(), 4, "{managed:?}");
}

/// Seeds the user's own settings file and instruction file, installs over
/// them and returns the two files.
fn install_over_user_files(home: &Home) -> (PathBuf, PathBuf) {
    let config = home.write(CONFIG, OTHER_SERVERS);
    let notes = home.write(NOTES, USER_NOTES);
    let (code, output) = home.setup();
    assert_eq!(code, 0, "{output}");
    assert_eq!(element(home), server_element(home));
    assert!(
        home.read(NOTES).starts_with(USER_NOTES),
        "the notes stay first"
    );
    assert_installed(home, false);
    (config, notes)
}

/// "Remove mmhmem" from the menu: the review lists the removal from the
/// four files, then it is confirmed. The results.
fn remove(home: &Home, files: [&Path; 4]) -> Progress {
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
        let shown = format!("Remove mmhmem from Vibe (changes {})", file.display())
            .replace(&home.home().display().to_string(), "~");
        assert!(review.contains(&shown), "{shown}: {review:#?}");
    }
    assert_eq!(flow.confirm(), Confirmed::Done);
    flow.progress().unwrap().clone()
}

#[test]
fn removing_mmhmem_takes_out_the_element_and_leaves_the_rest_byte_identical() {
    let home = Home::new();
    let (config, notes) = install_over_user_files(&home);
    let skill = home.path(SKILL);
    let hooks = home.path(HOOKS);
    let progress = remove(&home, [&config, &skill, &notes, &hooks]);
    assert_eq!(progress.code, 0, "{progress:#?}");
    let lines = progress.all_lines();
    assert!(
        lines.contains(&"Vibe: 4 change(s) made.".to_owned()),
        "{lines:?}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("mmhmem was removed.")
    );
    assert!(progress.next_steps.is_empty(), "{progress:#?}");
    // Everything else in the user's two files is byte for byte as the user
    // had it (Requirement 5.2); the two files mmhmem owns are gone; nothing
    // of Vibe is left in the record.
    assert_eq!(home.read(CONFIG), OTHER_SERVERS);
    assert_eq!(home.read(NOTES), USER_NOTES);
    assert!(!home.path(SKILL).exists(), "the skill file is deleted");
    assert_eq!(home.read(HOOKS), "", "the hook element was the whole file");
    assert_eq!(home.store().load().unwrap(), None);
    assert!(!home.binary().exists());
}

/// An install made before a release supported Vibe, Vibe installed
/// afterwards, then the update to that release: the run the update starts
/// offers Vibe with its default features, as a reviewed change, and only
/// Vibe's files change (Requirement 7).
#[test]
fn an_install_made_before_vibe_is_offered_vibe_by_the_update() {
    // Before: Antigravity only (found by its CLI data folder); no Vibe.
    let home = Home::bare();
    std::fs::create_dir_all(home.path(".gemini/antigravity-cli")).unwrap();
    let mut deps = home.deps();
    deps.version = ReleaseTag::try_from("v1.2.2".to_owned()).unwrap();
    let mut flow = Flow::load(deps);
    flow.set_newest(Newest::Unknown);
    let mut out = Vec::new();
    let code = run_default(&mut flow, &mut out);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    let before = home.record();
    assert!(before["agents"].get("vibe").is_none(), "{before}");
    let kept = before["agents"]["antigravity"]["features"].clone();
    // Vibe is installed later; the update to v1.3.0 starts its run.
    std::fs::create_dir_all(home.path(".vibe/logs")).unwrap();
    let offered = ReleaseTag::try_from("v1.3.0".to_owned()).unwrap();
    let mut deps = home.deps();
    deps.version = offered.clone();
    deps.restart.resumed = Some(offered.clone());
    deps.restart.updated_from = Some(ReleaseTag::try_from("v1.2.2".to_owned()).unwrap());
    let mut flow = Flow::load(deps);
    assert_eq!(flow.resume(), Some(Resumed::Review(offered)));
    let review: Vec<String> = flow
        .update_review()
        .groups
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.summary.clone()))
        .collect();
    assert_eq!(review.len(), 4, "{review:?}");
    assert!(review[0].starts_with("Let Vibe use mmhmem"), "{review:?}");
    assert!(
        review[1].starts_with("Give Vibe the memory guide"),
        "{review:?}"
    );
    assert!(review[2].starts_with("Tell Vibe how to use"), "{review:?}");
    assert!(
        review[3].starts_with("Send Vibe's large file reads"),
        "{review:?}"
    );
    assert_eq!(flow.confirm(), Confirmed::Done);
    let progress = flow.progress().unwrap();
    assert_eq!(progress.code, 0, "{progress:#?}");
    let lines = progress.all_lines();
    assert!(
        lines.contains(&"Vibe: 4 change(s) made.".to_owned()),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.starts_with("✔ Vibe")), "{lines:?}");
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

/// The install command run again on an install made before Vibe was
/// supported, with Vibe installed since: the path the install script
/// takes on an installed system (it asks to update and plans in the same
/// process). Vibe is offered in the review, and only Vibe's files change
/// (Requirement 7).
#[test]
fn the_install_command_run_again_offers_vibe_to_an_install_made_before_it() {
    // An earlier release installed Antigravity only.
    let home = Home::bare();
    std::fs::create_dir_all(home.path(".gemini/antigravity-cli")).unwrap();
    let mut deps = home.deps();
    deps.version = ReleaseTag::try_from("v1.2.2".to_owned()).unwrap();
    let mut flow = Flow::load(deps);
    flow.set_newest(Newest::Unknown);
    let mut out = Vec::new();
    let code = run_default(&mut flow, &mut out);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    let before = home.record();
    assert!(before["agents"].get("vibe").is_none(), "{before}");
    assert_eq!(before["release"], "v1.2.2");

    // Vibe is installed later; the installer of v1.3.0 runs again and is
    // answered yes twice (update, apply).
    std::fs::create_dir_all(home.path(".vibe/logs")).unwrap();
    let mut deps = home.deps();
    deps.version = ReleaseTag::try_from("v1.3.0".to_owned()).unwrap();
    let mut flow = Flow::load(deps);
    flow.set_newest(Newest::Unknown);
    let mut input = b"y\ny\n".as_slice();
    let mut out = Vec::new();
    let code = mmhmem::setup::ui::update::bootstrap(&mut flow, &mut input, &mut out);
    let said = String::from_utf8(out).unwrap();
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("mmhmem v1.2.2 is set up. This installer has v1.3.0."),
        "{said}"
    );
    assert!(said.contains("+ Let Vibe use mmhmem"), "{said}");
    assert!(
        said.contains("+ Tell Vibe how to use the shared memory"),
        "{said}"
    );
    assert!(said.contains("+ Give Vibe the memory guide"), "{said}");
    assert!(
        said.contains("+ Send Vibe's large file reads through mmhmem"),
        "{said}"
    );
    assert!(said.contains("Vibe: 4 change(s) made."), "{said}");
    assert!(said.lines().any(|l| l.starts_with("✔ Vibe")), "{said}");
    assert_installed(&home, true);
    let after = home.record();
    assert_eq!(after["release"], "v1.3.0");
    assert_eq!(
        after["agents"]["antigravity"]["features"],
        before["agents"]["antigravity"]["features"]
    );
}
