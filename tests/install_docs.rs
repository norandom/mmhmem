//! Docs check for the install commands (reliable-installers tasks 9.1 and
//! 9.2): README.md shows the two release one-liners before any other install
//! text, user docs point at release URLs only and carry no checkout-based or
//! old-installer instructions, the release notes template starts with the
//! same one-liners, and the root `install.ps1` / `install.sh` stubs print
//! them without any download command.

use std::fs;
use std::path::{Path, PathBuf};

const WINDOWS: &str =
    "irm https://github.com/norandom/mmhmem/releases/latest/download/install.ps1 | iex";
const UNIX: &str =
    "curl -fsSL https://github.com/norandom/mmhmem/releases/latest/download/install.sh | sh";
const RELEASE_URLS: [&str; 2] = [
    "https://github.com/norandom/mmhmem/releases/latest/download/",
    "https://github.com/norandom/mmhmem/releases/download/",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> String {
    fs::read_to_string(root().join(relative))
        .unwrap_or_else(|e| panic!("{relative}: {e}"))
        .replace("\r\n", "\n")
}

/// The contents of every fenced code block, in order.
fn code_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match current.take() {
                Some(lines) => blocks.push(lines.join("\n").trim().to_owned()),
                None => current = Some(Vec::new()),
            }
        } else if let Some(lines) = current.as_mut() {
            lines.push(line);
        }
    }
    blocks
}

/// Docs written for people who install and use mmhmem.
/// `docs/development.md` describes the old engine and the stubs that stay
/// until task 9.3, and `docs/adding-agents.md` is the contributor recipe
/// for agent integrations, so both are checked for URLs only (see
/// [`all_docs`]).
fn user_docs() -> Vec<PathBuf> {
    let mut docs: Vec<PathBuf> = all_docs()
        .into_iter()
        .filter(|p| !p.ends_with("docs/development.md") && !p.ends_with("docs/adding-agents.md"))
        .collect();
    for extra in [
        "deploy/README.md",
        ".marketplace/README.md",
        "deploy/skills/unified-memory/README.md",
        "plugins/unified-memory/skills/unified-memory/README.md",
    ] {
        docs.push(root().join(extra));
    }
    docs
}

/// README.md and every `docs/*.md`.
fn all_docs() -> Vec<PathBuf> {
    let mut docs = vec![root().join("README.md")];
    let mut dir: Vec<PathBuf> = fs::read_dir(root().join("docs"))
        .expect("docs/")
        .map(|e| e.expect("docs entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    dir.sort();
    docs.extend(dir);
    docs
}

fn relative(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[test]
fn readme_starts_with_the_two_release_one_liners() {
    let readme = read("README.md");
    let blocks = code_blocks(&readme);
    assert!(
        blocks.len() >= 2,
        "README.md has fewer than two code blocks"
    );
    assert_eq!(blocks[0], WINDOWS, "README.md's first code block");
    assert_eq!(blocks[1], UNIX, "README.md's second code block");
    let first_install = readme
        .lines()
        .find(|l| {
            [
                "irm ",
                "iwr ",
                "curl ",
                "wget ",
                "install.ps1",
                "install.sh",
                "git clone",
                "cargo ",
            ]
            .iter()
            .any(|w| l.contains(w))
        })
        .expect("README.md has install text");
    assert_eq!(
        first_install, WINDOWS,
        "the first install text in README.md"
    );
    let install = readme
        .find("## Install")
        .expect("README.md has an Install section");
    assert!(readme.find(WINDOWS).expect("one-liner") > install);
}

#[test]
fn install_urls_in_docs_are_release_urls_only() {
    for path in all_docs().iter().chain(user_docs().iter()) {
        let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", relative(path)));
        for word in text.split(|c: char| c.is_whitespace() || "`()<>[]\"'".contains(c)) {
            if !(word.contains("/install.ps1") || word.contains("/install.sh")) {
                continue;
            }
            assert!(
                RELEASE_URLS.iter().any(|u| word.starts_with(u)),
                "{}: install URL is not a release URL: {word}",
                relative(path)
            );
        }
    }
}

#[test]
fn user_docs_have_no_checkout_or_old_installer_instructions() {
    // Old PowerShell flags start with a space, so "Multi-Agent " is not one.
    let forbidden = [
        "raw.githubusercontent.com/norandom/mmhmem/HEAD/install",
        "install_local",
        "bash -s --",
        ".\\install.ps1",
        "-OutFile install.ps1",
        "--hooks ",
        " -Hooks ",
        "--remove-hooks",
        " -RemoveHooks",
        "--worker-model",
        " -WorkerModel",
        "--agent ",
        " -Agent ",
    ];
    for path in user_docs() {
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", relative(&path)));
        for bad in forbidden {
            assert!(!text.contains(bad), "{} contains {bad:?}", relative(&path));
        }
    }
    // A checkout is for the optional server (docs/server.md) and for
    // contributors, never for installing mmhmem.
    for doc in ["README.md", "docs/installation.md"] {
        let text = read(doc);
        for bad in ["git clone", "cargo build", "cargo install"] {
            assert!(!text.contains(bad), "{doc} contains {bad:?}");
        }
    }
}

#[test]
fn release_notes_template_starts_with_the_one_liners() {
    let notes = read(".github/release-notes.md");
    let blocks = code_blocks(&notes);
    assert!(
        blocks.len() >= 2,
        "release notes have fewer than two code blocks"
    );
    assert_eq!(blocks[0], WINDOWS);
    assert_eq!(blocks[1], UNIX);
    assert!(notes.contains("gh attestation verify <archive> --repo norandom/mmhmem"));
    assert!(notes.contains("mmhmem setup") && notes.contains("mmhmem update"));
}

/// The stub's code lines without the printed one-liner and comments.
fn stub_code(text: &str, one_liner: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| l.replace(one_liner, ""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'));
        edge(before) && edge(after)
    })
}

#[test]
fn root_stubs_print_the_readme_one_liners_and_download_nothing() {
    let ps1 = read("install.ps1");
    assert!(
        ps1.lines()
            .any(|l| l.trim() == format!("Write-Host '  {WINDOWS}'")),
        "install.ps1 does not print the Windows one-liner"
    );
    assert!(ps1.contains("$global:LASTEXITCODE = 2") && ps1.contains("exit 2"));
    let code = stub_code(&ps1, WINDOWS).to_ascii_lowercase();
    for word in [
        "invoke-webrequest",
        "invoke-restmethod",
        "iwr",
        "irm",
        "webclient",
        "httpclient",
        "start-bitstransfer",
        "curl",
        "wget",
    ] {
        assert!(!has_word(&code, word), "install.ps1 uses {word}");
    }
    let sh = read("install.sh");
    assert!(sh.starts_with("#!/bin/sh\n"), "install.sh must be POSIX sh");
    assert!(
        sh.lines().any(|l| l == format!("  {UNIX}")),
        "install.sh does not print the Unix one-liner"
    );
    assert!(sh.trim_end().ends_with("exit 2"));
    let code = stub_code(&sh, UNIX);
    for word in ["curl", "wget", "fetch", "nc", "python", "python3"] {
        assert!(!has_word(&code, word), "install.sh uses {word}");
    }
}

/// The paragraphs, list items, headings and table rows of a Markdown text,
/// each with its wrapped lines joined by a space.
fn items(text: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let line = line.trim();
        let numbered = line
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        let single = line.starts_with('|') || line.starts_with('#');
        let starts = single || numbered || line.starts_with("- ") || line.starts_with("* ");
        match items.last_mut() {
            _ if line.is_empty() => open = false,
            Some(item) if open && !starts => {
                item.push(' ');
                item.push_str(line);
            }
            _ => {
                items.push(line.to_owned());
                open = !single;
            }
        }
    }
    items
}

/// antigravity-native-setup task 5.2 (Requirements 1.5, 6.1 and 6.2): the
/// README and the installation guide say that setup configures Antigravity
/// itself (its server entry and read hook in `~/.gemini/config/`) and that
/// only a new session is left; nothing about Antigravity tells the user to
/// import or paste a snippet. The manual example they point to is valid JSON
/// for that file.
#[test]
fn antigravity_guidance_says_setup_configures_it_and_only_a_new_session_is_left() {
    for doc in ["README.md", "docs/installation.md"] {
        let items = items(&read(doc));
        let step = items
            .iter()
            .find(|i| i.starts_with("- **Antigravity**:"))
            .unwrap_or_else(|| panic!("{doc} has no Antigravity next step"));
        assert!(
            step.starts_with("- **Antigravity**: start a new session."),
            "{doc}: {step}"
        );
        for file in [
            "~/.gemini/config/mcp_config.json",
            "~/.gemini/config/hooks.json",
        ] {
            assert!(
                step.contains(file),
                "{doc}: the Antigravity step names {file}: {step}"
            );
        }
        for item in items.iter().filter(|i| i.contains("Antigravity")) {
            let lower = item.to_lowercase();
            for bad in ["snippet", "import", "paste", "no command line"] {
                assert!(
                    !lower.contains(bad),
                    "{doc} says {bad:?} for Antigravity: {item}"
                );
            }
        }
    }
    let example = "deploy/examples/antigravity-mcp_config-local.json";
    let manual = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.contains(example.trim_start_matches("deploy/examples/")))
        .expect("the installation guide points at the Antigravity example");
    assert!(
        manual.contains("~/.gemini/config/mcp_config.json"),
        "{manual}"
    );
    let value: serde_json::Value = serde_json::from_str(&read(example)).expect("valid JSON");
    let entry = &value["mcpServers"]["mmhmem"];
    assert_eq!(entry["args"], serde_json::json!(["stdio"]), "{example}");
    assert!(entry["command"].is_string(), "{example}");
}

/// zcode-native-setup task 9 (Requirements 1.1, 2.1, 4.1, 5.3 and 7.2): the
/// README and the installation guide say that setup configures ZCode itself
/// (its server entry in `~/.zcode/cli/config.json` and its instructions in
/// `~/.zcode/AGENTS.md`) and that only a new session is left. The guide also
/// gives the fallback-file rule and says ZCode is checked without a command
/// of its own. The manual example is valid JSON with only the keys ZCode
/// accepts for a stdio server: an unknown key makes ZCode drop the server.
#[test]
fn zcode_guidance_says_setup_configures_it_and_only_a_new_session_is_left() {
    for doc in ["README.md", "docs/installation.md"] {
        let step = zcode_step(doc);
        assert!(
            step.starts_with("- **ZCode**: start a new session."),
            "{doc}: {step}"
        );
        for file in ["~/.zcode/cli/config.json", "~/.zcode/AGENTS.md"] {
            assert!(
                step.contains(file),
                "{doc}: the ZCode step names {file}: {step}"
            );
        }
    }
    // Only the guide has room for the rules.
    let step = zcode_step("docs/installation.md");
    for rule in [
        "~/.agents/mcp.json",
        "only while",
        "run setup again",
        "no read-routing hook",
    ] {
        assert!(
            step.contains(rule),
            "the guide's ZCode step lacks {rule:?}: {step}"
        );
    }
    let checks = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.starts_with("After applying,"))
        .expect("the guide has the checks paragraph");
    assert!(checks.contains("ZCode and Vibe have no"), "{checks}");
    let example = "deploy/examples/zcode-config.json";
    let manual = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.contains(example.trim_start_matches("deploy/examples/")))
        .expect("the installation guide points at the ZCode example");
    assert!(manual.contains("~/.zcode/cli/config.json"), "{manual}");
    let value: serde_json::Value = serde_json::from_str(&read(example)).expect("valid JSON");
    let entry = value["mcp"]["servers"]["mmhmem"]
        .as_object()
        .expect("a server entry");
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["args", "command", "type"], "{example}");
    assert_eq!(entry["type"], "stdio", "{example}");
    assert_eq!(entry["args"], serde_json::json!(["stdio"]), "{example}");
    assert!(entry["command"].is_string(), "{example}");
}

/// The "Next steps" item for ZCode in `doc`.
fn zcode_step(doc: &str) -> String {
    items(&read(doc))
        .into_iter()
        .find(|i| i.starts_with("- **ZCode**:"))
        .unwrap_or_else(|| panic!("{doc} has no ZCode next step"))
}

/// The "Next steps" item for Vibe in `doc`.
fn vibe_step(doc: &str) -> String {
    items(&read(doc))
        .into_iter()
        .find(|i| i.starts_with("- **Vibe**:"))
        .unwrap_or_else(|| panic!("{doc} has no Vibe next step"))
}

/// vibe-read-hook task 6 (Requirements 6.1, 6.3 and 6.4) over
/// vibe-native-setup task 5 (Requirements 1.1, 2.1, 4.3, 6.1, 6.2 and
/// 6.4): the README and the installation guide say that setup configures
/// Vibe itself (its server element in `~/.vibe/config.toml`, its
/// instructions in `~/.vibe/AGENTS.md`, its read-routing hook in
/// `~/.vibe/hooks.toml` and the memory guide in `~/.vibe/skills/`),
/// that both Vibe apps read the files, and that only a new session is
/// left. The guide also says Vibe is checked without a command of its
/// own and that the hook is on by default. The manual example is valid
/// TOML with the element keys Vibe needs: a list `command`, which Vibe
/// starts verbatim, and the stdio transport.
#[test]
fn vibe_guidance_says_setup_configures_it_and_only_a_new_session_is_left() {
    for doc in ["README.md", "docs/installation.md"] {
        let step = vibe_step(doc);
        assert!(
            step.starts_with("- **Vibe**: start a new session."),
            "{doc}: {step}"
        );
        for file in [
            "~/.vibe/config.toml",
            "~/.vibe/AGENTS.md",
            "~/.vibe/hooks.toml",
            "~/.vibe/skills/unified-memory/",
        ] {
            assert!(
                step.contains(file),
                "{doc}: the Vibe step names {file}: {step}"
            );
        }
        assert!(
            step.contains("CLI and Vibe Desktop"),
            "{doc}: both apps read the same files: {step}"
        );
        assert!(
            step.contains("All four features are on by default"),
            "{doc}: the four features are the defaults: {step}"
        );
        assert!(
            step.contains("hooks bind when a session starts"),
            "{doc}: the hook needs a new session: {step}"
        );
    }
    // Only the guide has room for the rule.
    let checks = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.starts_with("After applying,"))
        .expect("the guide has the checks paragraph");
    assert!(checks.contains("Vibe have no"), "{checks}");
    // The hook section lists Vibe among its defaults (Req 6.1).
    let hook = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.starts_with("The read-routing hook sends"))
        .expect("the guide has the hook paragraph");
    assert!(hook.contains("OpenCode, Antigravity and Vibe"), "{hook}");
    let example = "deploy/examples/vibe-config.toml";
    let manual = items(&read("docs/installation.md"))
        .into_iter()
        .find(|i| i.contains(example.trim_start_matches("deploy/examples/")))
        .expect("the installation guide points at the Vibe example");
    assert!(manual.contains("~/.vibe/config.toml"), "{manual}");
    let servers = mmhmem::setup::edit::toml::element::get_element_json(
        &read(example),
        &["mcp_servers"],
        "mmhmem",
    )
    .expect("valid TOML")
    .expect("the mmhmem element");
    assert_eq!(
        servers["transport"],
        serde_json::json!("stdio"),
        "{example}"
    );
    assert_eq!(servers["args"], serde_json::json!(["stdio"]), "{example}");
    assert!(servers["command"].is_array(), "{example}");
}

/// shunt-cache-efficiency task 4 (Req 4.1, 4.2), restored 2026-11-10: the
/// default threshold is 150 lines, and every place that states it says the
/// same number.
#[test]
fn the_documented_shunt_threshold_is_the_default_of_150_lines() {
    let default = mmhmem::config::DEFAULT_SHUNT_MIN_LINES;
    assert_eq!(default, 150);
    let row = format!("| `SHUNT_MIN_LINES` | `{default}` |");
    for doc in ["docs/configuration.md", "docs/server.md"] {
        assert!(read(doc).contains(&row), "{doc} states {row}");
    }
    let lines = format!("{default} lines");
    for doc in [
        "README.md",
        "docs/installation.md",
        ".kiro/steering/tech.md",
    ] {
        assert!(read(doc).contains(&lines), "{doc} states {lines}");
    }
    let env = read(".env.example");
    assert!(
        env.contains(&format!("(default {default};")),
        ".env.example"
    );
    let line = format!("#SHUNT_MIN_LINES={default}\n");
    assert!(env.contains(&line), ".env.example");
}
