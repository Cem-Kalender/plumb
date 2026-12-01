//! A dummy host for the FR-033 structural test only (`#[cfg(test)]`): one stop event, one owned
//! file and seven parity entries, listed in `HOSTS` and nowhere else.

use serde_json::{Value, json};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};

pub static HOST: Host = Host {
    id: "test-host",
    hook_name: "test-host",
    about: "Test host (FR-033 structural test).",
    display: "Test host",
    events: &[EventDef {
        event: Event::Stop,
        name: "stop",
        command: "hook test-host stop",
    }],
    parse,
    render,
    json_field: JsonField::Output,
    claude_options: false,
    files,
    parity: PARITY,
    min_versions: &[MinVersion {
        surface: "Test host",
        version: "not stated",
        source: "none",
    }],
    marker: None,
    own_stop_probe: None,
    user_skill_dir: None,
};

fn parse(_: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    input.as_ref().map_err(Clone::clone)?;
    Ok(HookInput::default())
}

fn render(_: Event, o: &HookOutput) -> Option<Value> {
    Some(match (&o.agent_text, &o.user_text) {
        (Some(t), _) if o.block => json!({"test_host": "block", "reason": t}),
        (_, Some(t)) => json!({"test_host": "user", "text": t}),
        _ => json!({"test_host": "silent"}),
    })
}

fn files(req: &FileRequest<'_>) -> plumb_core::plugin::PluginBundle {
    plumb_core::plugin::PluginBundle {
        files: vec![plumb_core::plugin::PluginFile {
            path: ".test-host/plumb.txt".into(),
            content: format!("plumb {} {}\n", req.root, req.version),
        }],
        ..Default::default()
    }
}

const SOURCE: (&str, &str) = ("none (test host)", "2026-11-28");

const fn confirmed(capability: &'static str) -> ParityEntry {
    ParityEntry {
        capability,
        route: "test route",
        level: Level::Confirmed,
        tests: &["hosts::tests"],
        sources: &[SOURCE],
        gap: None,
        fallback: None,
    }
}

static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "none",
        level: Level::Gap,
        tests: &[],
        sources: &[],
        gap: Some("no post-edit hook"),
        fallback: Some("CI"),
    },
    confirmed("C2"),
    confirmed("C3"),
    confirmed("C4"),
    confirmed("C5"),
    confirmed("C6"),
    confirmed("C7"),
];
