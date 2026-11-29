use std::path::{Path, PathBuf};

use pabal::{AddContext, Allow, Block, Codex, Deny, Payload, RejectPrompt, Response, RewriteInput};
use serde_json::{Map, Value, json};

/// The Codex schema directory: `PABAL_CODEX_SCHEMAS`, else the vendored copy.
fn schema_dir() -> PathBuf {
    std::env::var_os("PABAL_CODEX_SCHEMAS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/schemas/codex/rust-v0.172.0"),
        PathBuf::from,
    )
}

/// The hook_event_name values a schema accepts, from `const`, `enum`, or a
/// `oneOf` branch.
fn event_names(schema: &Value) -> Vec<&str> {
    std::iter::once(schema)
        .chain(
            schema
                .get("oneOf")
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        )
        .filter_map(|node| node.pointer("/properties/hook_event_name"))
        .flat_map(|prop| {
            let constant = prop.get("const").and_then(Value::as_str);
            let variants = prop
                .get("enum")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str);
            constant.into_iter().chain(variants)
        })
        .collect()
}

fn read_schema(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// Finds the `*.command.input.schema.json` file whose `hook_event_name` accepts
/// `event`.
fn input_schema(dir: &Path, event: &str) -> (PathBuf, Value) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".command.input.schema.json"))
        })
        .find_map(|path| {
            let schema = read_schema(&path);
            let accepts = event_names(&schema).contains(&event);
            accepts.then_some((path, schema))
        })
        .unwrap_or_else(|| {
            panic!(
                "no input schema in {} declares hook_event_name {event}",
                dir.display()
            )
        })
}

fn schema(event: &str, kind: &str) -> Value {
    let dir = schema_dir();
    let (input_path, input) = input_schema(&dir, event);
    if kind == "input" {
        return input;
    }
    let name = input_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap()
        .replace(".command.input.", &format!(".command.{kind}."));
    read_schema(&dir.join(name))
}

fn errors(schema: &Value, instance: &Value) -> Vec<String> {
    jsonschema::validator_for(schema)
        .unwrap()
        .iter_errors(instance)
        .map(|e| format!("{} at {}", e, e.instance_path()))
        .collect()
}

fn payload(event: &str) -> Payload<Codex> {
    Payload::from_value(json!({"hook_event_name": event})).unwrap()
}

#[test]
fn codex_responses_match_the_output_schemas() {
    let pre = payload("PreToolUse");
    let pre = pre.pre_tool_use().unwrap();
    let input = Map::from_iter([("command".to_owned(), json!("ls"))]);
    let mut responses: Vec<(&str, Response)> = vec![
        ("PreToolUse", pre.deny("no")),
        ("PreToolUse", pre.add_context("x")),
        ("PreToolUse", pre.rewrite_input(input.clone(), None)),
        ("PreToolUse", pre.rewrite_input(input, Some("x"))),
    ];
    let post = payload("PostToolUse");
    let prompt = payload("UserPromptSubmit");
    let start = payload("SessionStart");
    let sub = payload("SubagentStart");
    let stop = payload("Stop");
    let sub_stop = payload("SubagentStop");
    let perm = payload("PermissionRequest");
    responses.extend([
        (
            "PostToolUse",
            post.post_tool_use().unwrap().add_context("x"),
        ),
        (
            "UserPromptSubmit",
            prompt.user_prompt_submit().unwrap().add_context("x"),
        ),
        (
            "SessionStart",
            start.session_start().unwrap().add_context("x"),
        ),
        (
            "SubagentStart",
            sub.subagent_start().unwrap().add_context("x"),
        ),
        ("Stop", stop.stop().unwrap().block("x")),
        ("SubagentStop", sub_stop.subagent_stop().unwrap().block("x")),
        (
            "UserPromptSubmit",
            prompt.user_prompt_submit().unwrap().reject_prompt("x"),
        ),
        ("PostToolUse", post.post_tool_use().unwrap().block("x")),
        (
            "PermissionRequest",
            perm.permission_request().unwrap().deny("x"),
        ),
        (
            "PermissionRequest",
            perm.permission_request().unwrap().allow_skipping_prompt(),
        ),
    ]);
    assert!(
        !errors(&schema("PreToolUse", "output"), &json!({"bogus": 1})).is_empty(),
        "the schema rejects unknown fields"
    );
    let mut failures = Vec::new();
    for (event, response) in responses {
        let instance = response.json().unwrap();
        for e in errors(&schema(event, "output"), instance) {
            failures.push(format!("{event} {instance}: {e}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn codex_fixtures_match_the_input_schemas() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex");
    let mut failures = Vec::new();
    let mut checked = 0;
    for event_dir in std::fs::read_dir(&root).unwrap() {
        let event_dir = event_dir.unwrap().path();
        let event = event_dir.file_name().unwrap().to_str().unwrap().to_owned();
        let schema = schema(&event, "input");
        for file in std::fs::read_dir(&event_dir).unwrap() {
            let path = file.unwrap().path();
            let instance: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for e in errors(&schema, &instance) {
                failures.push(format!("{}: {e}", path.display()));
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "no Codex fixtures under {}", root.display());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
