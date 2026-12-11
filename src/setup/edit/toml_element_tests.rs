//! Tests of the array-of-tables element editor (vibe-native-setup
//! task 2). Pure in-memory edits; nothing here touches the disk.

use serde_json::json;

use super::TomlEditError;
use super::element::{
    ElementEntry, elements_json, get_element_json, missing_parents, remove_element, set_element,
};

fn entry(command: &[&str]) -> ElementEntry {
    ElementEntry {
        name: "mmhmem".to_owned(),
        transport: "stdio".to_owned(),
        command: command.iter().map(|c| (*c).to_owned()).collect(),
        args: vec!["stdio".to_owned()],
    }
}

const GOLDEN: &str = "\
# the user's own comment
active_model = \"mistral-large-4-0\"

[[mcp_servers]]
name = \"context7\"
transport = \"streamable-http\"
url = \"https://mcp.context7.com/mcp\"

[[mcp_servers]]
name = \"filesystem\"
transport = \"stdio\"
command = \"npx\"
args = [\"-y\", \"@modelcontextprotocol/server-filesystem\"]
env = { \"SECRET\" = \"<redacted>\" }
";

#[test]
fn a_missing_file_gets_only_the_element() {
    let set = set_element("", &["mcp_servers"], &entry(&["/bin/mmhmem"])).unwrap();
    assert_eq!(
        set,
        "[[mcp_servers]]\nname = \"mmhmem\"\ntransport = \"stdio\"\n\
         command = [\"/bin/mmhmem\"]\nargs = [\"stdio\"]\n"
    );
    assert_eq!(
        get_element_json(&set, &["mcp_servers"], "mmhmem").unwrap(),
        Some(json!({
            "name": "mmhmem",
            "transport": "stdio",
            "command": ["/bin/mmhmem"],
            "args": ["stdio"],
        }))
    );
    assert_eq!(missing_parents("", &["mcp_servers"], "mmhmem").unwrap(), 2);
}

#[test]
fn an_element_is_added_to_an_existing_array_and_the_rest_stays() {
    let set = set_element(GOLDEN, &["mcp_servers"], &entry(&["/bin/mmhmem"])).unwrap();
    // The element follows the file, after a blank line.
    assert_eq!(
        set,
        format!(
            "{GOLDEN}\n[[mcp_servers]]\nname = \"mmhmem\"\ntransport = \"stdio\"\n\
             command = [\"/bin/mmhmem\"]\nargs = [\"stdio\"]\n"
        )
    );
    assert_eq!(
        missing_parents(GOLDEN, &["mcp_servers"], "mmhmem").unwrap(),
        1
    );
    // Removing the element gives the golden file back, byte for byte.
    assert_eq!(
        remove_element(&set, &["mcp_servers"], "mmhmem").unwrap(),
        GOLDEN
    );
    assert_eq!(
        remove_element(GOLDEN, &["mcp_servers"], "mmhmem").unwrap(),
        GOLDEN
    );
}

#[test]
fn an_existing_element_is_updated_in_place_and_keeps_the_users_keys() {
    let seeded = "\
[[mcp_servers]]
name = \"other\"
command = \"npx\"

[[mcp_servers]]
name = \"mmhmem\" # the user's comment
transport = \"stdio\"
command = [\"/old/mmhmem\", \"--flag\"] # kept comment
args = [\"serve\"]
prompt = \"the user's own hint\"
disabled = false
";
    let set = set_element(seeded, &["mcp_servers"], &entry(&["/new/mmhmem"])).unwrap();
    // Only the managed keys change; the user's keys, comments and decor
    // stay as they are.
    assert!(
        set.contains("name = \"mmhmem\" # the user's comment"),
        "{set}"
    );
    assert!(
        set.contains("command = [\"/new/mmhmem\"] # kept comment"),
        "{set}"
    );
    assert!(set.contains("args = [\"stdio\"]"), "{set}");
    assert!(set.contains("prompt = \"the user's own hint\""), "{set}");
    assert!(set.contains("disabled = false"), "{set}");
    assert!(
        set.contains("name = \"other\""),
        "the other server stays: {set}"
    );
    assert_eq!(
        missing_parents(seeded, &["mcp_servers"], "mmhmem").unwrap(),
        0
    );
    // Setting the same values again changes nothing.
    let again = set_element(&set, &["mcp_servers"], &entry(&["/new/mmhmem"])).unwrap();
    assert_eq!(again, set);
}

#[test]
fn the_same_element_twice_is_updated_and_both_go_on_removal() {
    let seeded = "\
[[mcp_servers]]
name = \"mmhmem\"
transport = \"stdio\"
command = [\"/old/mmhmem\"]

[[mcp_servers]]
name = \"mmhmem\"
transport = \"stdio\"
command = [\"/other/mmhmem\"]
";
    let set = set_element(seeded, &["mcp_servers"], &entry(&["/new/mmhmem"])).unwrap();
    // The first element is updated; the duplicate stays.
    assert!(set.contains("/new/mmhmem"), "{set}");
    assert!(set.contains("/other/mmhmem"), "{set}");
    // Removal takes both.
    let gone = remove_element(&set, &["mcp_servers"], "mmhmem").unwrap();
    assert_eq!(gone, "", "both elements go and nothing is left");
}

#[test]
fn crlf_files_keep_their_line_endings() {
    let crlf = GOLDEN.replace('\n', "\r\n");
    let set = set_element(&crlf, &["mcp_servers"], &entry(&["/bin/mmhmem"])).unwrap();
    assert!(set.starts_with("# the user's own comment\r\n"), "{set}");
    assert!(set.contains("[[mcp_servers]]\r\n"), "{set}");
    let gone = remove_element(&set, &["mcp_servers"], "mmhmem").unwrap();
    assert_eq!(gone, crlf);
    // Mixed line endings are refused.
    let mixed = format!("{crlf}extra = 1\n");
    assert_eq!(
        set_element(&mixed, &["mcp_servers"], &entry(&["/b"])),
        Err(TomlEditError::MixedLineEndings)
    );
    assert_eq!(
        remove_element(&mixed, &["mcp_servers"], "mmhmem"),
        Err(TomlEditError::MixedLineEndings)
    );
}

#[test]
fn an_inline_array_and_a_same_named_table_are_refused() {
    let inline = "mcp_servers = [{ name = \"other\", command = \"npx\" }]\n";
    assert_eq!(
        set_element(inline, &["mcp_servers"], &entry(&["/b"])),
        Err(TomlEditError::UnsupportedLayout)
    );
    let table = "[mcp_servers]\nother = 1\n";
    assert_eq!(
        set_element(table, &["mcp_servers"], &entry(&["/b"])),
        Err(TomlEditError::UnsupportedLayout)
    );
    assert_eq!(
        set_element("", &[], &entry(&["/b"])),
        Err(TomlEditError::EmptyPath)
    );
    // Reading tolerates an inline array; writing does not.
    assert_eq!(
        get_element_json(inline, &["mcp_servers"], "other").unwrap(),
        Some(json!({"name": "other", "command": "npx"}))
    );
    assert_eq!(
        get_element_json(inline, &["mcp_servers"], "mmhmem").unwrap(),
        None
    );
    // Nothing of mmhmem's shape is there to take out: unchanged.
    assert_eq!(
        remove_element(inline, &["mcp_servers"], "mmhmem").unwrap(),
        inline
    );
}

#[test]
fn every_element_is_readable_as_json() {
    assert_eq!(
        elements_json(GOLDEN, &["mcp_servers"]).unwrap(),
        vec![
            json!({
                "name": "context7",
                "transport": "streamable-http",
                "url": "https://mcp.context7.com/mcp",
            }),
            json!({
                "name": "filesystem",
                "transport": "stdio",
                "command": "npx",
                "args": ["-y", "@modelcontextprotocol/server-filesystem"],
                "env": { "SECRET": "<redacted>" },
            }),
        ]
    );
    assert_eq!(
        elements_json("", &["mcp_servers"]).unwrap(),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(
        elements_json("not toml", &["mcp_servers"]),
        Err(TomlEditError::Syntax { line: 1, column: 5 })
    );
}
