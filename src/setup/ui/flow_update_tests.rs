//! Tests of what the run after an update offers (zcode-native-setup
//! Requirement 8): a tool that is installed, was never recorded and is first
//! offered by a release after the one updated from is planned with its
//! default features, as a reviewed change. Nothing else changes, and a tool
//! is offered by that update only. Temporary homes with the agent doubles.

use super::*;
use crate::setup::agents::{AgentId, Feature};
use crate::setup::ui::fixtures::{Fx, install, tag, with_clis};

/// An installed home (Claude Code, Codex, OpenCode) as the program started
/// after an update to v1.2.1 sees it. `zcode`: ZCode is installed (found by
/// its `cli` folder). `from`: the release updated from.
fn resumed(zcode: bool, from: Option<&str>) -> (Fx, Flow) {
    let mut fx = with_clis();
    install(&fx);
    if zcode {
        std::fs::create_dir_all(fx.home.home().join(".zcode/cli")).unwrap();
    }
    fx.deps.version = tag("v1.2.1");
    fx.deps.restart = Restart {
        resumed: Some(tag("v1.2.1")),
        updated_from: from.map(tag),
        ..Restart::default()
    };
    let flow = fx.flow(Newest::Unknown);
    (fx, flow)
}

/// The one-line summaries of a review, in order.
fn summaries(review: &ReviewView) -> Vec<String> {
    review
        .groups
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.summary.clone()))
        .collect()
}

#[test]
fn an_update_from_before_zcode_offers_zcode_with_its_default_features() {
    let (fx, mut flow) = resumed(true, Some("v1.2.0"));
    assert_eq!(flow.resume(), Some(Resumed::Review(tag("v1.2.1"))));
    // Only ZCode's two changes: the recorded tools keep their files.
    let listed = summaries(&flow.update_review());
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert!(listed[0].starts_with("Let ZCode use mmhmem"), "{listed:?}");
    assert!(
        listed[1].starts_with("Tell ZCode how to use the shared memory"),
        "{listed:?}"
    );
    assert_eq!(flow.confirm(), Confirmed::Done);
    let progress = flow.progress().expect("results");
    assert_eq!(progress.code, 0, "{:?}", progress.lines);
    let home = fx.home.home();
    for rel in [".zcode/cli/config.json", ".zcode/AGENTS.md"] {
        assert!(home.join(rel).is_file(), "{rel} is missing");
    }
    let record = fx.deps.store.load().unwrap().unwrap();
    let zcode = &record.agents[&AgentId::Zcode];
    assert_eq!(zcode.features.len(), 2);
    assert!(zcode.features[&Feature::Mcp]);
    assert!(zcode.features[&Feature::Instructions]);
    assert_eq!(zcode.managed.len(), 2, "{zcode:?}");
    assert_eq!(record.release, Some(tag("v1.2.1")));
}

#[test]
fn an_update_from_a_release_that_knows_zcode_offers_nothing_new() {
    let (_fx, mut flow) = resumed(true, Some("v1.2.1"));
    assert_eq!(flow.resume(), Some(Resumed::Check(tag("v1.2.1"))));
}

#[test]
fn zcode_that_is_not_installed_is_not_offered() {
    let (_fx, mut flow) = resumed(false, Some("v1.2.0"));
    assert_eq!(flow.resume(), Some(Resumed::Check(tag("v1.2.1"))));
}

#[test]
fn a_run_that_updated_from_no_release_offers_nothing_new() {
    let (_fx, mut flow) = resumed(true, None);
    assert_eq!(flow.resume(), Some(Resumed::Check(tag("v1.2.1"))));
}

#[test]
fn a_tool_that_is_recorded_is_not_offered_again() {
    // Installed while ZCode was known: it is recorded with both features.
    let mut fx = with_clis();
    std::fs::create_dir_all(fx.home.home().join(".zcode/cli")).unwrap();
    install(&fx);
    fx.deps.version = tag("v1.2.1");
    fx.deps.restart = Restart {
        resumed: Some(tag("v1.2.1")),
        updated_from: Some(tag("v1.2.0")),
        ..Restart::default()
    };
    let mut flow = fx.flow(Newest::Unknown);
    assert_eq!(flow.resume(), Some(Resumed::Check(tag("v1.2.1"))));
}
