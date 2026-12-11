//! Array-of-tables element edits for TOML documents (vibe-native-setup
//! design.md "The element editor"): Vibe keeps its MCP servers in the
//! `[[mcp_servers]]` array of tables of `~/.vibe/config.toml`, and the
//! array is shared with the user's own servers, so only mmhmem's element
//! — the one whose `name` key is `mmhmem` — may change.
//!
//! The same guarantees as the parent module apply: other elements, keys
//! the user added inside mmhmem's element, comments, blank lines, CRLF
//! and key order stay byte-identical; every result is re-parsed before
//! it is returned; errors carry positions and fixed messages only.

use std::ops::Range;

use serde_json::Value as Json;
use toml_edit::{DocumentMut, Item, Key, Table, Value};

use super::json_view::item_json;
use super::{TomlEditError, body_end, checked, delete_region, eol_of, item_at, parse, put};

/// mmhmem's element of an array of tables: the four keys it manages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementEntry {
    /// The element's `name` key: `mmhmem`.
    pub name: String,
    /// The transport key: `stdio`.
    pub transport: String,
    /// The `command` key, as a list Vibe starts verbatim (a string would
    /// be split like a shell line, so a path with spaces could not be
    /// written; research.md §3).
    pub command: Vec<String>,
    /// The arguments.
    pub args: Vec<String>,
}

/// mmhmem's read-routing hook element of a `[[hooks]]` array (the five
/// keys it manages; vibe-read-hook Req 2.1): one `pre_tool` hook Vibe
/// fails open on, so `strict` is never written.
#[derive(Debug, Clone, PartialEq)]
pub struct HookEntry {
    /// The element's `name` key: `mmhmem-read-routing`.
    pub name: String,
    /// The `type` key: `pre_tool`.
    pub hook_type: String,
    /// The `match` key: the tool-name matcher.
    pub matcher: String,
    /// The `command` key: one shell line running `<binary> hook vibe`.
    pub command: String,
    /// The `timeout` key, in seconds.
    pub timeout: f64,
}

/// The name key of an array element, as a string.
fn name_of(t: &Table) -> Option<&str> {
    t.get("name").and_then(Item::as_str)
}

/// The name key of an inline-array element, as a string.
fn inline_name_of(v: &Value) -> Option<&str> {
    v.as_inline_table()
        .and_then(|t| t.get("name"))
        .and_then(Value::as_str)
}

/// The indices of the elements of the array at `array` whose `name` key
/// is `name`, in document order. An absent array gives none. Works for
/// `[[…]]` blocks and inline arrays alike (read-only).
fn find_indices(input: &str, array: &[&str], name: &str) -> Result<Vec<usize>, TomlEditError> {
    if array.is_empty() {
        return Err(TomlEditError::EmptyPath);
    }
    let doc = parse(input)?;
    let Some(item) = item_at(doc.as_item(), array) else {
        return Ok(Vec::new());
    };
    let found = match item {
        Item::ArrayOfTables(a) => a
            .iter()
            .enumerate()
            .filter(|(_, t)| name_of(t) == Some(name))
            .map(|(i, _)| i)
            .collect(),
        Item::Value(Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter(|(_, v)| inline_name_of(v) == Some(name))
            .map(|(i, _)| i)
            .collect(),
        _ => return Err(TomlEditError::UnsupportedLayout),
    };
    Ok(found)
}

/// Every element of the array at `array`, as JSON by the module rule of
/// `toml_json.rs`, in document order.
pub fn elements_json(input: &str, array: &[&str]) -> Result<Vec<Json>, TomlEditError> {
    let doc = parse(input)?;
    let Some(item) = item_at(doc.as_item(), array) else {
        return Ok(Vec::new());
    };
    let of = match item {
        Item::ArrayOfTables(a) => a
            .iter()
            .map(|t| item_json(&Item::Table(t.clone())))
            .collect(),
        Item::Value(Value::Array(a)) => a
            .iter()
            .map(|v| item_json(&Item::Value(v.clone())))
            .collect(),
        _ => return Err(TomlEditError::UnsupportedLayout),
    };
    Ok(of)
}

/// The first element of the array at `array` whose `name` key is `name`,
/// as JSON; `None` when the array or the element is absent.
pub fn get_element_json(
    input: &str,
    array: &[&str],
    name: &str,
) -> Result<Option<Json>, TomlEditError> {
    Ok(elements_json(input, array)?
        .into_iter()
        .find(|e| e.get("name").and_then(Json::as_str) == Some(name)))
}

/// The number of parents of the element that a set would create: the
/// array, then the element itself. An existing element gives 0.
pub fn missing_parents(input: &str, array: &[&str], name: &str) -> Result<usize, TomlEditError> {
    let doc = parse(input)?;
    let missing = match item_at(doc.as_item(), array) {
        // The array and then the element are both created.
        None | Some(Item::None) => 2,
        Some(Item::ArrayOfTables(a)) => {
            if a.iter().any(|t| name_of(t) == Some(name)) {
                0
            } else {
                1
            }
        }
        Some(Item::Value(Value::Array(a))) => {
            if a.iter().any(|v| inline_name_of(v) == Some(name)) {
                0
            } else {
                1
            }
        }
        _ => return Err(TomlEditError::UnsupportedLayout),
    };
    Ok(missing)
}

/// Sets the managed keys of mmhmem's element of the array at `array`. An
/// existing element is updated in place: each key keeps its surrounding
/// whitespace and inline comment, missing keys are appended to it, and
/// every other key of the element, every other element and every byte
/// outside them stays unchanged. Without the element a new one is
/// appended at the end of the document, after a blank line, creating the
/// array; an inline array or a same-named table is
/// [`TomlEditError::UnsupportedLayout`]. Setting identical values returns
/// the input unchanged.
pub fn set_element(
    input: &str,
    array: &[&str],
    entry: &ElementEntry,
) -> Result<String, TomlEditError> {
    set_any(input, array, &entry.name, |t| set_values(t, entry))
}

/// Sets the managed keys of mmhmem's read-routing hook element, with
/// the guarantees of [`set_element`] (vibe-read-hook Req 2.2).
pub fn set_hook_element(
    input: &str,
    array: &[&str],
    entry: &HookEntry,
) -> Result<String, TomlEditError> {
    set_any(input, array, &entry.name, |t| set_hook_values(t, entry))
}

/// The set flow [`set_element`] and [`set_hook_element`] share.
fn set_any(
    input: &str,
    array: &[&str],
    name: &str,
    set: impl Fn(&mut Table),
) -> Result<String, TomlEditError> {
    if array.is_empty() {
        return Err(TomlEditError::EmptyPath);
    }
    let crlf = input.contains("\r\n");
    if crlf && input.replace("\r\n", "").contains('\n') {
        return Err(TomlEditError::MixedLineEndings);
    }
    let lf = input.replace("\r\n", "\n");
    let existing = find_indices(&lf, array, name)?;
    if existing.is_empty() {
        // An array that is not made of `[[…]]` blocks (an inline array, a
        // same-named table) cannot take one: adding a header beside it
        // would make the file invalid, so it is refused, not rewritten.
        let doc = parse(&lf)?;
        match item_at(doc.as_item(), array) {
            None | Some(Item::None) | Some(Item::ArrayOfTables(_)) => {}
            Some(_) => return Err(TomlEditError::UnsupportedLayout),
        }
        let after = append_element(&lf, array, set)?;
        return checked(if crlf {
            after.replace('\n', "\r\n")
        } else {
            after
        });
    }
    let mut doc: DocumentMut = lf.parse().map_err(|_| TomlEditError::InvalidOutput)?;
    let element = mmhmem_element_mut(&mut doc, array, name)?;
    set(element);
    let after = doc.to_string();
    checked(if crlf {
        after.replace('\n', "\r\n")
    } else {
        after
    })
}

/// Removes every element of the array at `array` whose `name` key is
/// `name`, with the blank-line tidying of the parent module. Absent:
/// the input is returned unchanged.
pub fn remove_element(input: &str, array: &[&str], name: &str) -> Result<String, TomlEditError> {
    if array.is_empty() {
        return Err(TomlEditError::EmptyPath);
    }
    let crlf = input.contains("\r\n");
    if crlf && input.replace("\r\n", "").contains('\n') {
        return Err(TomlEditError::MixedLineEndings);
    }
    let lf = input.replace("\r\n", "\n");
    let doc = parse(&lf)?;
    let Some(Item::ArrayOfTables(tables)) = item_at(doc.as_item(), array) else {
        // Nothing of mmhmem's shape is there: an inline array holds no
        // element of ours to take out (an install refuses to add one),
        // and an absent array has none either.
        return Ok(input.to_owned());
    };
    // A table's own span is only its header; `body_end` adds its key/value
    // lines, as `regions` does for whole tables.
    let spans: Vec<Range<usize>> = tables
        .iter()
        .filter(|t| name_of(t) == Some(name))
        .filter_map(|t| t.span().map(|span| span.start..body_end(t).max(span.end)))
        .collect();
    if spans.is_empty() {
        return Ok(input.to_owned());
    }
    // Line-align each element's span, as `regions` does for tables.
    let mut out = lf;
    for span in spans.into_iter().rev() {
        let start = out[..span.start].rfind('\n').map_or(0, |i| i + 1);
        let tail = span.end.saturating_sub(1).max(start);
        let end = out[tail..].find('\n').map_or(out.len(), |i| tail + i + 1);
        delete_region(&mut out, start..end);
    }
    checked(if crlf { out.replace('\n', "\r\n") } else { out })
}

/// mmhmem's element of `array` in `doc`, for an in-place update.
fn mmhmem_element_mut<'a>(
    doc: &'a mut DocumentMut,
    array: &[&str],
    name: &str,
) -> Result<&'a mut Table, TomlEditError> {
    let mut table = doc.as_table_mut();
    let (last, parents) = array.split_last().expect("a non-empty array");
    for seg in parents {
        table = table
            .get_mut(seg)
            .and_then(Item::as_table_mut)
            .ok_or(TomlEditError::UnsupportedLayout)?;
    }
    let item = table
        .get_mut(last)
        .ok_or(TomlEditError::UnsupportedLayout)?;
    let tables = item
        .as_array_of_tables_mut()
        .ok_or(TomlEditError::UnsupportedLayout)?;
    let index = tables
        .iter()
        .position(|t| name_of(t) == Some(name))
        .expect("the caller found the element");
    Ok(tables.get_mut(index).expect("the index is in range"))
}

/// Sets the four managed keys of `element`, each only when it is missing
/// or different, keeping the decor of the old value.
fn set_values(element: &mut Table, entry: &ElementEntry) {
    let strings = |values: &[String]| {
        let mut array = toml_edit::Array::new();
        for value in values {
            array.push(Value::from(value.as_str()));
        }
        array
    };
    fn current<'t>(t: &'t Table, key: &str) -> Option<&'t Value> {
        t.get(key).and_then(Item::as_value)
    }
    if current(element, "name").and_then(Value::as_str) != Some(entry.name.as_str()) {
        put(element, "name", Value::from(entry.name.as_str()));
    }
    if current(element, "transport").and_then(Value::as_str) != Some(entry.transport.as_str()) {
        put(element, "transport", Value::from(entry.transport.as_str()));
    }
    let is_command = current(element, "command").is_some_and(|v| {
        v.as_array().is_some_and(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .eq(entry.command.iter().map(String::as_str))
        })
    });
    if !is_command {
        put(element, "command", Value::Array(strings(&entry.command)));
    }
    let is_args = current(element, "args").is_some_and(|v| {
        v.as_array().is_some_and(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .eq(entry.args.iter().map(String::as_str))
        })
    });
    if !is_args {
        put(element, "args", Value::Array(strings(&entry.args)));
    }
}

/// Sets the five managed keys of the hook `element`, each only when it
/// is missing or different, keeping the decor of the old value. An
/// integer a user hand-wrote for `timeout` becomes the float mmhmem
/// writes, the one managed key whose value type Vibe's examples fix.
fn set_hook_values(element: &mut Table, entry: &HookEntry) {
    fn current<'t>(t: &'t Table, key: &str) -> Option<&'t Value> {
        t.get(key).and_then(Item::as_value)
    }
    let mut string = |key: &str, want: &str| {
        if current(element, key).and_then(Value::as_str) != Some(want) {
            put(element, key, Value::from(want));
        }
    };
    string("name", &entry.name);
    string("type", &entry.hook_type);
    string("match", &entry.matcher);
    string("command", &entry.command);
    if current(element, "timeout").and_then(Value::as_float) != Some(entry.timeout) {
        put(element, "timeout", Value::from(entry.timeout));
    }
}

/// Appends mmhmem's element to the document text: the `[[…]]` header
/// after a blank line, then the element's keys through the same
/// in-place setter, so the formatting of the values matches an update.
fn append_element(
    input: &str,
    array: &[&str],
    set: impl Fn(&mut Table),
) -> Result<String, TomlEditError> {
    let eol = eol_of(input);
    let mut out = input.to_owned();
    if !out.is_empty() {
        if !out.ends_with('\n') {
            out.push_str(eol);
        }
        out.push_str(eol);
    }
    let keys: Vec<String> = array
        .iter()
        .map(|k| Key::new(*k).display_repr().into_owned())
        .collect();
    out.push_str(&format!("[[{keys}]]{eol}", keys = keys.join(".")));
    // The header is the element: fill it in through the update path.
    let mut doc: DocumentMut = out.parse().map_err(|_| TomlEditError::InvalidOutput)?;
    let (last, parents) = array.split_last().expect("a non-empty array");
    let mut table = doc.as_table_mut();
    for seg in parents {
        table = table
            .get_mut(seg)
            .and_then(Item::as_table_mut)
            .ok_or(TomlEditError::UnsupportedLayout)?;
    }
    let created = table
        .get_mut(last)
        .and_then(Item::as_array_of_tables_mut)
        .ok_or(TomlEditError::UnsupportedLayout)?;
    let index = created.len().checked_sub(1).expect("the header was added");
    set(created.get_mut(index).expect("the element was added"));
    checked(doc.to_string())
}
