//! Vibe read/shell adapter (vibe-read-hook Req 1; research.md §1, §3).
//!
//! Vibe's `pre_tool` event: one JSON object with `tool_name` (short,
//! or qualified with the `file_system.` prefix; an MCP tool
//! `mcp_<server>.<tool>` is never a read, so mmhmem's own `smart_read`
//! can never be denied even if a hand-written matcher widens),
//! `tool_input`, `cwd` and `session_id`. The answer Vibe understands:
//! exit 0 with `{"decision":"deny","reason":…}` denies the call and
//! gives the reason to the model; empty stdout lets it through, which
//! is also the fail-open answer — a hook that does not run makes Vibe
//! warn and the call proceeds (research.md §1).

use super::adapters::{Harness, ParsedCall, load_input};
use super::{Decision, LineRange, ReadRequest};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The prefix of a qualified built-in tool name (`file_system.read_file`).
const QUALIFIED: &str = "file_system.";

pub(super) fn parse(input: &[u8]) -> ParsedCall {
    let value = load_input(input);
    let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or("");
    let (session_id, cwd, tool) = (text("session_id"), text("cwd"), text("tool_name"));
    let tool_input = value.get("tool_input").unwrap_or(&Value::Null);
    let read = if cwd.is_empty() {
        None
    } else {
        read(tool, tool_input, cwd)
    };
    ParsedCall {
        harness: Harness::Vibe,
        session_id: session_id.to_string(),
        cwd: cwd.to_string(),
        tool: tool.to_string(),
        read,
        // Command compaction is Claude Code's opt-in; Vibe gets none.
        command: None,
    }
}

/// `read_file` (native, `offset` zero-indexed) or one of the shell
/// tools through the shared recogniser; anything else — an MCP tool
/// included — is not a read.
fn read(tool: &str, input: &Value, cwd: &str) -> Option<ReadRequest> {
    let name = tool.strip_prefix(QUALIFIED).unwrap_or(tool);
    // A tool name still holding a dot names an MCP tool
    // (`mcp_<server>.<tool>`); no built-in tool name does.
    if name.contains('.') {
        return None;
    }
    match name {
        "read_file" => native_read(input, cwd).map(|(path, range)| ReadRequest {
            path,
            range,
            tool: tool.to_string(),
        }),
        "bash" | "git_bash" | "powershell" | "process_start" => {
            let command = input.get("command")?.as_str()?;
            let read = super::shell::recognise(command, Path::new(cwd))?;
            Some(ReadRequest {
                path: read.path,
                range: read.range,
                tool: tool.to_string(),
            })
        }
        _ => None,
    }
}

/// `read_file`: `file_path` (joined on `cwd` when relative), and the
/// range of `offset`/`limit` — Vibe's `offset` is zero-indexed
/// (research.md §3), so `offset + 1` is the first line asked for and
/// `0` starts at the top like an absent one. A range key that is not
/// a non-negative integer makes it not a read, as for OpenCode.
fn native_read(input: &Value, cwd: &str) -> Option<(PathBuf, Option<LineRange>)> {
    let file = input.get("file_path")?.as_str().filter(|s| !s.is_empty())?;
    let path = Path::new(file);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        Path::new(cwd).join(path)
    };
    let number = |key: &str| match input.get(key) {
        None => Some(None),
        Some(value) => value.as_u64().map(Some),
    };
    let (offset, limit) = (number("offset")?, number("limit")?);
    Some((
        path,
        LineRange::from_offset_limit(offset.map(|o| o.saturating_add(1)), limit),
    ))
}

/// Redirect: `{"decision":"deny","reason":…}` (Req 1.5), the wording
/// the other harnesses use with Vibe's own names — `smart_read` with
/// the project identity and `agent_harness "vibe"` first, then the
/// ranged fallback naming Vibe's `read_file`, then the `smart_read`
/// slice, then the repeat window; pass: no output, which Vibe reads
/// as "proceed".
pub(super) fn render(decision: &Decision, path: &Path, project: &str, threshold: u32) -> String {
    let Decision::Redirect { lines } = decision else {
        return String::new();
    };
    let reason = format!(
        "mmhmem: {path} has at least {lines} lines. Read it through the mmhmem MCP tool \
         instead: call smart_read with project {project:?}, agent_harness \"vibe\" and \
         file_path {file:?} for a summary with exact line ranges. For exact text, for \
         example before an edit, use read_file with offset and limit for a range under \
         {threshold} lines around what you need, or ask smart_read for a slice with offset \
         and limit. Only if the summary is not enough, repeat this full read within 2 \
         minutes.",
        path = path.display(),
        file = path.to_string_lossy(),
    );
    json!({ "decision": "deny", "reason": reason }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::PassReason;

    const T: u32 = crate::config::DEFAULT_SHUNT_MIN_LINES;

    fn event(tool: &str, input: Value) -> String {
        json!({"hook_event_name":"pre_tool","session_id":"s1","cwd":"/work",
               "tool_name":tool,"tool_call_id":"c1","tool_input":input,"extra":1})
        .to_string()
    }

    fn read_of(tool: &str, input: Value) -> Option<ReadRequest> {
        parse(event(tool, input).as_bytes()).read
    }

    #[test]
    fn qualified_and_short_names_read_the_same_file() {
        let qualified = read_of("file_system.read_file", json!({"file_path":"/work/a.rs"}));
        let short = read_of("read_file", json!({"file_path":"a.rs"}));
        for read in [qualified, short] {
            let read = read.expect("a read");
            assert_eq!(read.path, Path::new("/work/a.rs"));
            assert_eq!(read.range, None);
            assert!(!read.tool.contains("smart_read"));
        }
    }

    #[test]
    fn zero_indexed_offset_and_limit_become_line_ranges() {
        let range = |input: Value| {
            read_of("file_system.read_file", input)
                .expect("a read")
                .range
        };
        let lines = |a, b| Some(LineRange::new(a, b));
        assert_eq!(range(json!({"file_path":"a","offset":0})), lines(1, None));
        assert_eq!(range(json!({"file_path":"a","offset":3})), lines(4, None));
        assert_eq!(
            range(json!({"file_path":"a","limit":10})),
            lines(1, Some(10))
        );
        let both = json!({"file_path":"a","offset":4,"limit":5});
        assert_eq!(range(both), lines(5, Some(9)));
        // A range key of another type is not a read (as for OpenCode).
        for bad in [json!("x"), json!(-1), json!(1.5), json!(null)] {
            assert!(read_of("read_file", json!({"file_path":"a","limit":bad})).is_none());
        }
    }

    #[test]
    fn shell_tools_use_the_recogniser() {
        let bash = read_of("file_system.bash", json!({"command":"cat big.rs"})).expect("a read");
        assert_eq!(bash.path, Path::new("/work").join("big.rs"));
        assert_eq!(bash.range, None);
        let start =
            read_of("process_start", json!({"command":"sed -n 1,400p a.rs"})).expect("a read");
        assert_eq!(start.range, Some(LineRange::new(1, Some(400))));
        let ps = read_of("powershell", json!({"command":"Get-Content x.rs"})).expect("a read");
        assert_eq!(ps.path, Path::new("/work").join("x.rs"));
        // A command that is not a string is not a read.
        assert!(read_of("bash", json!({"command":["cat","a.rs"]})).is_none());
        assert!(read_of("bash", json!({"command":"make test"})).is_none());
    }

    #[test]
    fn mcp_and_other_tools_are_never_reads() {
        for tool in [
            "mcp_mmhmem.smart_read",
            "mcp_other.list",
            "edit",
            "write_file",
        ] {
            assert!(
                read_of(tool, json!({"file_path":"a.rs"})).is_none(),
                "{tool}"
            );
        }
        let call = parse(b"garbage");
        assert!(call.read.is_none());
        let call = parse(event("read_file", json!({"file_path":"a.rs"})).as_bytes());
        assert_eq!(call.cwd, "/work");
        assert_eq!(call.session_id, "s1");
        assert_eq!(call.tool, "read_file");
        let no_cwd =
            json!({"tool_name":"read_file","session_id":"s","tool_input":{"file_path":"a"}})
                .to_string();
        assert!(parse(no_cwd.as_bytes()).read.is_none());
    }

    #[test]
    fn deny_object_and_empty_pass() {
        let lines = u64::from(T);
        let out = render(&Decision::Redirect { lines }, Path::new("/big.rs"), "p", T);
        let output: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(output.as_object().unwrap().len(), 2, "{out}");
        assert_eq!(output["decision"], "deny");
        let reason = output["reason"].as_str().unwrap();
        let head = format!("mmhmem: /big.rs has at least {T} lines.");
        assert!(reason.starts_with(&head), "{reason}");
        let call = r#"smart_read with project "p", agent_harness "vibe" and file_path "/big.rs""#;
        assert!(reason.contains(call), "{reason}");
        super::super::adapters::assert_redirect_text(reason, T, "read_file with offset and limit");
        let pass = Decision::Pass(PassReason::Range);
        assert_eq!(render(&pass, Path::new("/big.rs"), "p", T), "");
        assert_eq!(super::super::adapters::fail_open_output(Harness::Vibe), "");
    }
}
