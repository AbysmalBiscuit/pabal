# pabal (파발)

Typed hook payloads and responses for coding-agent harnesses.

The name is the Joseon-era relay courier system (擺撥): riders carrying dispatches between stations, as this crate carries messages between a harness and its hooks.

A hook command reads a JSON payload on stdin and may answer with JSON on stdout. `pabal` parses the payload, narrows it to its event, gives a typed view of the tool call, and builds the response the harness accepts. It does not read stdin, pick exit codes or install hooks; those stay with the hook command.

## Supported harnesses

| Harness | Type | `--harness` name |
|---|---|---|
| Claude Code | `ClaudeCode` | `claude-code` (alias `claude`) |
| Codex | `Codex` | `codex` |
| Cursor | `Cursor` | `cursor` |
| Google Antigravity | `Antigravity` | `antigravity` |
| xAI Grok | `Grok` | `grok` |

The Cursor CLI also runs hooks configured for Claude Code, and sends them its own payloads; those parse as `Cursor`.

Grok also runs hooks from Claude Code's `settings.json` and Cursor's `hooks.json`, and sends them its own payloads. Its `hook_event_name` carries Claude Code's event names, so `AnyHarness::infer` tells it apart by its camelCase `hookEventName` and `workspaceRoot` keys, after it checks for Antigravity's `conversationId`, because Antigravity 1.5 also sends `hookEventName`; a hook pinned to another harness with an explicit harness keeps reading it as that harness.

Antigravity before 1.5 leaves the event out of its payload, and 1.5 sends it as `hookEventName`. Have each hook command in `hooks.json` name its event, for example `my-hook --event PreToolUse`, and parse with `Payload::<Antigravity>::parse_named(event, stdin)`.

## Example

Parse stdin for a known harness, narrow it to its event, and answer:

```rust
use pabal::prelude::*;

let stdin = r#"{"hook_event_name":"PreToolUse","turn_id":"t1","cwd":"/repo",
    "tool_name":"Bash","tool_input":{"command":"rm -rf target"}}"#;
let payload = Payload::<Codex>::parse(stdin).unwrap();
let response = match payload.view() {
    CodexView::PreToolUse(pre) => match pre.tool() {
        Some(Tool::Shell { command, .. }) if command.starts_with("rm ") => {
            pre.deny("locked by session abc")
        }
        _ => Response::none(),
    },
    CodexView::SessionStart(start) => start.add_context("hello"),
    _ => Response::none(),
};
assert_eq!(
    response.to_string(),
    r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"locked by session abc"}}"#
);
```

When the harness is known only at runtime, from a flag or from the payload itself, use `AnyPayload`:

```rust
use pabal::prelude::*;

let stdin = r#"{"hook_event_name":"SessionStart","session_id":"s1"}"#;
let payload = AnyPayload::parse(AnyHarness::ClaudeCode, stdin).unwrap();
let response = match payload.view() {
    AnyView::SessionStart(start) => start.add_context("tasks: none").unwrap_or_default(),
    _ => Response::none(),
};
assert_eq!(
    response.json(),
    Some(&serde_json::json!({"hookSpecificOutput": {
        "hookEventName": "SessionStart",
        "additionalContext": "tasks: none"
    }}))
);
```

`AnyPayload::parse_inferred` guesses the harness from the payload. The guess is wrong for a few payload shapes (see `AnyHarness::infer`), so pass the harness explicitly when the hook command can be told it.

A response method exists only on the events whose harness accepts it: `deny` on a `SessionEnd` view does not compile.

The answers a `PreToolUse` view offers on each harness. On `AnyPreToolUse` the methods missing here return `None`.

| Answer | Claude Code | Codex | Cursor | Antigravity | Grok |
|---|---|---|---|---|---|
| `deny` | yes | yes | yes | yes | yes |
| `ask` | yes | no | no | yes | yes |
| `allow_skipping_prompt` | yes | no | no | yes | no |
| `add_context` | yes | yes | yes | no | yes |
| `rewrite_input` | yes | yes | yes | yes | yes |

Antigravity's `rewrite_input` merges the new keys into the call's arguments, so it can add or replace a key but not remove one. Its answer has no context field, so it drops the context. Its `allow_skipping_prompt` answers `auto_approve`, which still honors the user's explicit rules.

Antigravity's `PostToolUse` takes no answer, so its per-turn context goes through `add_context` on the Antigravity-only `PreInvocation` and `PostInvocation` views, before and after each model call.

Grok delivers `add_context` text after the call has run, beside its result. It ignores context on `SessionStart`, `UserPromptSubmit` and `SubagentStart`, so `add_context` does not compile on those Grok views and returns `None` on their `Any*` views.

On `Stop` and `SubagentStop`, `block` keeps the agent from ending its turn and gives it the reason as its next prompt. On `AnyStop` and `AnySubagentStop` it returns `None` where this table says no.

| Event | Claude Code | Codex | Cursor | Antigravity | Grok |
|---|---|---|---|---|---|
| `Stop` | yes | yes | yes | yes | yes |
| `SubagentStop` | yes | yes | no | not sent | yes |

Claude Code also takes `add_context` on `Stop` and `SubagentStop`. The agent gets the text as feedback and keeps running. On `AnyStop` and `AnySubagentStop` it returns `None` on the other harnesses.

Claude Code's `PostToolUse` view also has `replace_output`, which gives the model a new tool output. On `AnyPostToolUse` it returns `None` on the other harnesses.

Every `UserPromptSubmit` view and Cursor's `beforeSubmitPrompt` view have `reject_prompt`, which stops the prompt and shows the reason to the user. Only Claude Code also has `reject_and_hide_prompt`, which leaves the original prompt out of that message. On `AnyUserPromptSubmit` it returns `None` on the other harnesses.

Claude Code and Codex take these answers on other events. Grok also takes the `PostToolUse` `block`. Nobody has run the Grok and Cursor answers against their CLIs. `AnyPostToolUse::block` returns `None` on Cursor and Antigravity.

| Event | Answer | Claude Code | Codex |
|---|---|---|---|
| `UserPromptSubmit` | `reject_prompt` | Drops the prompt and shows the reason to the user. | Drops the prompt and shows the reason. |
| `PostToolUse` | `block` | The tool has run. Claude reads the reason beside the result. | The tool has run. Codex gives the reason to the model as feedback. |
| `PermissionRequest` | `deny`, `allow_skipping_prompt` | A deny tells Claude why. An allow grants the permission. | A deny from any hook wins. Otherwise an allow approves the request without the user's prompt. |

Codex's `PostToolUse` schema lists `updatedMCPToolOutput`, but Codex rejects it, so `pabal` does not offer it.

Claude Code's `PreSkillShellCommand` fires before a skill or command runs a shell command from its text. Its view reads the command through `tool()` and offers only `deny`: Claude Code reads `ask` and `defer` as a refusal too, and never applies a rewritten input.

## Exhaustive enums and semver

Event, view and tool enums are not `#[non_exhaustive]`. An event, tool or view the crate does not know parses into an `Other` variant, and parsing fails only on input that is not a JSON object. When a harness adds an event, `pabal` adds a variant in a minor release (0.x), and every exhaustive `match` in a consumer fails to compile at the spot that has to handle it.

The optional `clap` feature derives `clap::ValueEnum` on `AnyHarness`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/AbysmalBiscuit/pabal/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/AbysmalBiscuit/pabal/blob/main/LICENSE-MIT) at your option.
