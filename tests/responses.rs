use pabal::{
    AddContext, Allow, Antigravity, AnyHarness, AnyPayload, AnyView, Ask, Block, ClaudeCode, Codex,
    Cursor, Deny, Fields, Grok, Harness, Payload, RejectAndHidePrompt, RejectPrompt, ReplaceOutput,
    Response, RewriteInput,
};
use serde_json::{Map, Value, json};

fn parsed(r: &Response) -> Value {
    serde_json::from_str(&r.to_string()).unwrap()
}

fn payload<H: Harness>(event: &str) -> Payload<H> {
    Payload::from_value(json!({"hook_event_name": event, "session_id": "s"})).unwrap()
}

fn any(harness: AnyHarness, event: &str) -> AnyPayload {
    AnyPayload::from_value(harness, json!({"hook_event_name": event})).unwrap()
}

#[test]
fn deny() {
    let expected = json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": "use devrun"
    }});
    let c = payload::<ClaudeCode>("PreToolUse");
    let x = payload::<Codex>("PreToolUse");
    assert_eq!(
        parsed(&c.pre_tool_use().unwrap().deny("use devrun")),
        expected
    );
    assert_eq!(
        parsed(&x.pre_tool_use().unwrap().deny("use devrun")),
        expected
    );
}

#[test]
fn claude_code_can_ask_and_allow() {
    let c = payload::<ClaudeCode>("PreToolUse");
    let pre = c.pre_tool_use().unwrap();
    assert_eq!(
        parsed(&pre.ask("sure?")),
        json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "ask",
            "permissionDecisionReason": "sure?"
        }})
    );
    assert_eq!(
        parsed(&pre.allow_skipping_prompt()),
        json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow"}})
    );
}

#[test]
fn any_view_asks_and_allows_only_on_claude_code() {
    let c = any(AnyHarness::ClaudeCode, "PreToolUse");
    let AnyView::PreToolUse(pre) = c.view() else {
        panic!()
    };
    assert_eq!(
        parsed(&pre.ask("sure?").unwrap())["hookSpecificOutput"]["permissionDecision"],
        "ask"
    );
    assert_eq!(
        parsed(&pre.allow_skipping_prompt().unwrap())["hookSpecificOutput"]["permissionDecision"],
        "allow"
    );
    let x = any(AnyHarness::Codex, "PreToolUse");
    let AnyView::PreToolUse(pre) = x.view() else {
        panic!()
    };
    assert_eq!(pre.ask("sure?"), None);
    assert_eq!(pre.allow_skipping_prompt(), None);
}

#[test]
fn a_blank_deny_reason_is_replaced() {
    let x = payload::<Codex>("PreToolUse");
    for r in [
        x.pre_tool_use().unwrap().deny(" \n"),
        Response::deny_pre_tool_use(AnyHarness::Codex, ""),
    ] {
        let reason = parsed(&r)["hookSpecificOutput"]["permissionDecisionReason"].clone();
        assert!(!reason.as_str().unwrap().trim().is_empty(), "{reason}");
    }
}

fn context(event: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": "x"}})
}

macro_rules! contexts {
    ($h:ty) => {
        vec![
            (
                "PreToolUse",
                payload::<$h>("PreToolUse")
                    .pre_tool_use()
                    .unwrap()
                    .add_context("x"),
            ),
            (
                "PostToolUse",
                payload::<$h>("PostToolUse")
                    .post_tool_use()
                    .unwrap()
                    .add_context("x"),
            ),
            (
                "UserPromptSubmit",
                payload::<$h>("UserPromptSubmit")
                    .user_prompt_submit()
                    .unwrap()
                    .add_context("x"),
            ),
            (
                "SessionStart",
                payload::<$h>("SessionStart")
                    .session_start()
                    .unwrap()
                    .add_context("x"),
            ),
            (
                "SubagentStart",
                payload::<$h>("SubagentStart")
                    .subagent_start()
                    .unwrap()
                    .add_context("x"),
            ),
        ]
    };
}

#[test]
fn hook_specific_context() {
    let batch = payload::<ClaudeCode>("PostToolBatch");
    let mut all = contexts!(ClaudeCode);
    all.extend(contexts!(Codex));
    all.push((
        "PostToolBatch",
        batch.post_tool_batch().unwrap().add_context("x"),
    ));
    for (event, response) in all {
        let v = parsed(&response);
        assert_eq!(v, context(event));
        assert!(v["hookSpecificOutput"].get("permissionDecision").is_none());
    }
}

#[test]
fn deny_without_a_payload() {
    let c = payload::<ClaudeCode>("PreToolUse");
    let x = payload::<Codex>("PreToolUse");
    assert_eq!(
        Response::deny_pre_tool_use(AnyHarness::ClaudeCode, "no"),
        c.pre_tool_use().unwrap().deny("no")
    );
    assert_eq!(
        Response::deny_pre_tool_use(AnyHarness::Codex, "no"),
        x.pre_tool_use().unwrap().deny("no")
    );
}

#[test]
fn none_writes_nothing() {
    assert_eq!(Response::none().to_string(), "");
    assert!(Response::none().is_none());
    assert!(Response::none().json().is_none());
}

#[test]
fn reasons_survive_json_escaping() {
    let reason = "a \"q\"\nü";
    let r = payload::<Codex>("PreToolUse")
        .pre_tool_use()
        .unwrap()
        .deny(reason);
    assert_eq!(
        parsed(&r)["hookSpecificOutput"]["permissionDecisionReason"],
        reason
    );
}

#[test]
fn the_warning_envelope_allows_without_a_permission_decision() {
    let p = any(AnyHarness::ClaudeCode, "PreToolUse");
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    let w = parsed(&pre.add_context("not checked").unwrap());
    assert_eq!(w["hookSpecificOutput"]["additionalContext"], "not checked");
    assert!(w["hookSpecificOutput"].get("permissionDecision").is_none());
    let p = any(AnyHarness::Codex, "PreToolUse");
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    assert_eq!(
        parsed(&pre.deny("no"))["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
}

#[test]
fn each_harness_gets_its_own_deny_envelope() {
    let p = any(AnyHarness::ClaudeCode, "PreToolUse");
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    let cc = parsed(&pre.deny("use devrun"));
    assert_eq!(cc["hookSpecificOutput"]["permissionDecision"], "deny");
    assert_eq!(
        cc["hookSpecificOutput"]["permissionDecisionReason"],
        "use devrun"
    );
}

#[test]
fn any_view_context_on_every_shared_context_event() {
    for harness in [AnyHarness::ClaudeCode, AnyHarness::Codex] {
        for event in [
            "PostToolUse",
            "UserPromptSubmit",
            "SessionStart",
            "SubagentStart",
        ] {
            let p = any(harness, event);
            let r = match p.view() {
                AnyView::PostToolUse(v) => v.add_context("x").unwrap(),
                AnyView::UserPromptSubmit(v) => v.add_context("x").unwrap(),
                AnyView::SessionStart(v) => v.add_context("x").unwrap(),
                AnyView::SubagentStart(v) => v.add_context("x").unwrap(),
                _ => panic!("{event}"),
            };
            assert_eq!(parsed(&r), context(event));
        }
    }
}

#[test]
fn cursor_denies_with_its_permission_envelope() {
    let expected = json!({
        "permission": "deny",
        "user_message": "use devrun",
        "agent_message": "use devrun",
    });
    let pre = payload::<Cursor>("preToolUse");
    let shell = payload::<Cursor>("beforeShellExecution");
    let mcp = payload::<Cursor>("beforeMCPExecution");
    for r in [
        pre.pre_tool_use().unwrap().deny("use devrun"),
        shell.before_shell_execution().unwrap().deny("use devrun"),
        mcp.before_mcp_execution().unwrap().deny("use devrun"),
        Response::deny_pre_tool_use(AnyHarness::Cursor, "use devrun"),
    ] {
        assert_eq!(parsed(&r), expected);
    }
    let blank = shell.before_shell_execution().unwrap().deny(" ");
    assert!(
        !parsed(&blank)["user_message"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty()
    );
}

#[test]
fn cursor_asks_on_shell_execution() {
    let shell = payload::<Cursor>("beforeShellExecution");
    let r = shell.before_shell_execution().unwrap().ask("sure?");
    assert_eq!(parsed(&r)["permission"], "ask");
    assert_eq!(parsed(&r)["user_message"], "sure?");
}

#[test]
fn cursor_context_is_a_top_level_field() {
    let expected = json!({"additional_context": "x"});
    let start = payload::<Cursor>("sessionStart");
    let pre = payload::<Cursor>("preToolUse");
    let post = payload::<Cursor>("postToolUse");
    for r in [
        start.session_start().unwrap().add_context("x"),
        pre.pre_tool_use().unwrap().add_context("x"),
        post.post_tool_use().unwrap().add_context("x"),
    ] {
        assert_eq!(parsed(&r), expected);
    }
    let p = any(AnyHarness::Cursor, "sessionStart");
    let AnyView::SessionStart(v) = p.view() else {
        panic!()
    };
    assert_eq!(parsed(&v.add_context("x").unwrap()), expected);
}

#[test]
fn any_view_offers_cursor_only_what_it_honors() {
    let p = any(AnyHarness::Cursor, "preToolUse");
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    assert_eq!(parsed(&pre.deny("no"))["permission"], "deny");
    assert_eq!(pre.ask("sure?"), None);
    assert_eq!(pre.allow_skipping_prompt(), None);
    assert_eq!(
        pre.add_context("x").map(|r| parsed(&r)),
        Some(json!({"additional_context": "x"}))
    );
    for event in ["beforeSubmitPrompt", "subagentStart"] {
        let p = any(AnyHarness::Cursor, event);
        let r = match p.view() {
            AnyView::UserPromptSubmit(v) => v.add_context("x"),
            AnyView::SubagentStart(v) => v.add_context("x"),
            _ => panic!("{event}"),
        };
        assert_eq!(r, None, "{event}");
    }
}

#[test]
fn antigravity_decides_with_its_decision_envelope() {
    let p = payload::<Antigravity>("PreToolUse");
    let pre = p.pre_tool_use().unwrap();
    assert_eq!(
        parsed(&pre.deny("use devrun")),
        json!({"decision": "deny", "reason": "use devrun"})
    );
    assert_eq!(
        parsed(&pre.ask("sure?")),
        json!({"decision": "ask", "reason": "sure?"})
    );
    assert_eq!(
        parsed(&pre.allow_skipping_prompt()),
        json!({"decision": "auto_approve"})
    );
    let input = Map::from_iter([("CommandLine".to_owned(), json!("cargo nextest run"))]);
    assert_eq!(
        parsed(&pre.rewrite_input(input, Some("dropped"))),
        json!({"decision": "allow", "overwrite": {"CommandLine": "cargo nextest run"}})
    );
    assert_eq!(
        Response::deny_pre_tool_use(AnyHarness::Antigravity, "use devrun"),
        pre.deny("use devrun")
    );
}

#[test]
fn any_view_offers_antigravity_only_what_it_honors() {
    let p = AnyPayload::parse_named(AnyHarness::Antigravity, "PreToolUse", "{}").unwrap();
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    assert_eq!(parsed(&pre.ask("sure?").unwrap())["decision"], "ask");
    assert_eq!(
        parsed(&pre.allow_skipping_prompt().unwrap())["decision"],
        "auto_approve"
    );
    assert_eq!(pre.add_context("x"), None);
    assert_eq!(
        parsed(&pre.rewrite_input(Map::new(), None).unwrap())["decision"],
        "allow"
    );
    let p = AnyPayload::parse_named(AnyHarness::Antigravity, "PostToolUse", "{}").unwrap();
    let AnyView::PostToolUse(post) = p.view() else {
        panic!()
    };
    assert_eq!(post.add_context("x"), None);
    let p = AnyPayload::parse_named(AnyHarness::Antigravity, "SessionStart", "{}").unwrap();
    let AnyView::SessionStart(start) = p.view() else {
        panic!()
    };
    assert_eq!(
        start.add_context("tasks: none").map(|r| parsed(&r)),
        Some(json!({"injectSteps": [{"systemMessage": {"systemMessage": "tasks: none"}}]}))
    );
}

#[test]
fn antigravity_invocations_add_context_with_inject_steps() {
    let expected = json!({"injectSteps": [{"systemMessage": {"systemMessage": "lint first"}}]});
    let read = |event: &str| {
        let path = format!(
            "{}/tests/fixtures/antigravity/{event}/agy.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).unwrap()
    };
    let pre = Payload::<Antigravity>::parse(&read("PreInvocation")).unwrap();
    assert_eq!(
        parsed(&pre.pre_invocation().unwrap().add_context("lint first")),
        expected
    );
    assert!(pre.post_invocation().is_none());
    let post = Payload::<Antigravity>::parse(&read("PostInvocation")).unwrap();
    assert_eq!(
        parsed(&post.post_invocation().unwrap().add_context("lint first")),
        expected
    );
    assert!(post.pre_invocation().is_none());
}

fn fixture(harness: AnyHarness, rel: &str) -> AnyPayload {
    let path = format!("{}/tests/fixtures/{rel}", env!("CARGO_MANIFEST_DIR"));
    AnyPayload::parse(harness, &std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The payload's `tool_input` with its command prefixed, as a hook that
/// tags each shell call would rewrite it.
fn prefixed(payload: &AnyPayload) -> Map<String, Value> {
    let mut input = payload.raw()["tool_input"].as_object().unwrap().clone();
    let command = format!("HOLDER=a {}", input["command"].as_str().unwrap());
    input.insert("command".to_owned(), json!(command));
    input
}

#[test]
fn each_harness_rewrites_a_recorded_call_in_its_own_envelope() {
    let claude_input = json!({
        "command": "HOLDER=a npm test",
        "description": "Run test suite",
        "timeout": 120000,
        "run_in_background": false
    });
    let codex_input = json!({"command": "HOLDER=a cargo test"});
    let cursor_input = json!({"command": "HOLDER=a echo pabal-probe", "cwd": "", "timeout": 30000});
    let grok_input = json!({"command": "HOLDER=a echo pabal-probe", "description": "probe"});
    let cases = [
        (
            AnyHarness::ClaudeCode,
            "claude-code/PreToolUse/bash.json",
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "updatedInput": claude_input,
                "additionalContext": "tagged"
            }}),
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "updatedInput": claude_input
            }}),
        ),
        (
            AnyHarness::Codex,
            "codex/PreToolUse/bash.json",
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": codex_input,
                "additionalContext": "tagged"
            }}),
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": codex_input
            }}),
        ),
        (
            AnyHarness::Cursor,
            "cursor/preToolUse/shell.json",
            json!({"updated_input": cursor_input, "additional_context": "tagged"}),
            json!({"updated_input": cursor_input}),
        ),
        (
            AnyHarness::Grok,
            "grok/PreToolUse/run-terminal-command.json",
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "updatedInput": grok_input,
                "additionalContext": "tagged"
            }}),
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "updatedInput": grok_input
            }}),
        ),
    ];
    for (harness, rel, with_context, without_context) in cases {
        let payload = fixture(harness, rel);
        let AnyView::PreToolUse(pre) = payload.view() else {
            panic!("{rel}")
        };
        let input = prefixed(&payload);
        let answer = pre.rewrite_input(input.clone(), Some("tagged")).unwrap();
        assert_eq!(parsed(&answer), with_context, "{rel}");
        let answer = pre.rewrite_input(input, None).unwrap();
        assert_eq!(parsed(&answer), without_context, "{rel}");
    }
}

#[test]
fn each_harness_blocks_a_recorded_stop_in_its_own_envelope() {
    let decision = json!({"decision": "block", "reason": "finish the todos"});
    let cases = [
        (
            AnyHarness::ClaudeCode,
            "claude-code/Stop/docs.json",
            &decision,
        ),
        (
            AnyHarness::ClaudeCode,
            "claude-code/SubagentStop/docs.json",
            &decision,
        ),
        (AnyHarness::Codex, "codex/Stop/schema.json", &decision),
        (
            AnyHarness::Codex,
            "codex/SubagentStop/schema.json",
            &decision,
        ),
        (
            AnyHarness::Cursor,
            "cursor/stop/cli.json",
            &json!({"followup_message": "finish the todos"}),
        ),
        (AnyHarness::Grok, "grok/Stop/end-turn.json", &decision),
        (AnyHarness::Grok, "grok/SubagentStop/cli.json", &decision),
    ];
    for (harness, rel, expected) in cases {
        let payload = fixture(harness, rel);
        let answer = match payload.view() {
            AnyView::Stop(stop) => stop.block("finish the todos"),
            AnyView::SubagentStop(stop) => stop.block("finish the todos"),
            _ => panic!("{rel}"),
        };
        assert_eq!(answer.map(|r| parsed(&r)).as_ref(), Some(expected), "{rel}");
    }
}

#[test]
fn stops_without_a_block_answer_none() {
    let p = fixture(AnyHarness::Cursor, "cursor/subagentStop/docs.json");
    let AnyView::SubagentStop(stop) = p.view() else {
        panic!()
    };
    assert_eq!(stop.block("finish the todos"), None);
}

#[test]
fn antigravity_blocks_a_stop_with_continue() {
    let p = payload::<Antigravity>("Stop");
    assert_eq!(
        parsed(&p.stop().unwrap().block("finish the todos")),
        json!({"decision": "continue", "reason": "finish the todos"})
    );
    assert_eq!(
        parsed(&p.stop().unwrap().block(" "))["reason"],
        "A hook blocked this stop; keep working."
    );
    let p = AnyPayload::parse_named(AnyHarness::Antigravity, "Stop", "{}").unwrap();
    let AnyView::Stop(stop) = p.view() else {
        panic!()
    };
    assert_eq!(
        stop.block("finish the todos")
            .map(|r| parsed(&r)["decision"].clone()),
        Some(json!("continue"))
    );
}

#[test]
fn a_blank_block_reason_is_replaced() {
    let claude = payload::<ClaudeCode>("Stop");
    let codex = payload::<Codex>("Stop");
    let sub = payload::<Codex>("SubagentStop");
    let cursor = payload::<Cursor>("stop");
    let reasons: Vec<Value> = [
        (claude.stop().unwrap().block("\t"), "reason"),
        (codex.stop().unwrap().block(" \n"), "reason"),
        (sub.subagent_stop().unwrap().block(""), "reason"),
        (cursor.stop().unwrap().block(" "), "followup_message"),
    ]
    .into_iter()
    .map(|(r, field)| parsed(&r)[field].clone())
    .collect();
    assert!(
        !reasons[0].as_str().unwrap().trim().is_empty(),
        "{reasons:?}"
    );
    assert!(reasons.iter().all(|r| r == &reasons[0]), "{reasons:?}");
}

#[test]
fn codex_rejects_prompts_blocks_tool_results_and_decides_permission_requests() {
    let prompt = payload::<Codex>("UserPromptSubmit");
    let tool = payload::<Codex>("PostToolUse");
    let permission = payload::<Codex>("PermissionRequest");
    assert_eq!(
        parsed(
            &prompt
                .user_prompt_submit()
                .unwrap()
                .reject_prompt("slow down")
        ),
        json!({"decision": "block", "reason": "slow down"})
    );
    assert_eq!(
        parsed(&tool.post_tool_use().unwrap().block("output looked wrong")),
        json!({"decision": "block", "reason": "output looked wrong"})
    );
    assert_eq!(
        parsed(&permission.permission_request().unwrap().deny("no network")),
        json!({"hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "no network"}
        }})
    );
    assert_eq!(
        parsed(
            &permission
                .permission_request()
                .unwrap()
                .allow_skipping_prompt()
        ),
        json!({"hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": {"behavior": "allow"}
        }})
    );
}

#[test]
fn codex_replaces_blank_reasons_on_the_new_answers() {
    let prompt = payload::<Codex>("UserPromptSubmit");
    let tool = payload::<Codex>("PostToolUse");
    let permission = payload::<Codex>("PermissionRequest");
    assert_eq!(
        parsed(&prompt.user_prompt_submit().unwrap().reject_prompt(" "))["reason"],
        "A hook rejected this prompt."
    );
    assert_eq!(
        parsed(&tool.post_tool_use().unwrap().block(""))["reason"],
        "A hook flagged this tool result."
    );
    assert_eq!(
        parsed(&permission.permission_request().unwrap().deny("\t"))["hookSpecificOutput"]["decision"]
            ["message"],
        "Denied by a hook."
    );
}

/// Each envelope here is one the `grok` CLI honors: the deny blocks the call
/// and tells the model the reason, the ask raises the permission prompt, and
/// both contexts reach the model beside the call's result.
#[test]
fn grok_answers_a_recorded_tool_call_in_claudes_envelope() {
    let pre = fixture(
        AnyHarness::Grok,
        "grok/PreToolUse/run-terminal-command.json",
    );
    let AnyView::PreToolUse(pre) = pre.view() else {
        panic!()
    };
    let decision = |decision: &str, reason: &str| {
        json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": decision,
            "permissionDecisionReason": reason
        }})
    };
    assert_eq!(
        parsed(&pre.deny("use devrun")),
        decision("deny", "use devrun")
    );
    assert_eq!(
        Response::deny_pre_tool_use(AnyHarness::Grok, "use devrun"),
        pre.deny("use devrun")
    );
    assert_eq!(
        pre.ask("sure?").map(|r| parsed(&r)),
        Some(decision("ask", "sure?"))
    );
    assert_eq!(
        pre.add_context("x").map(|r| parsed(&r)),
        Some(context("PreToolUse"))
    );
    let post = fixture(
        AnyHarness::Grok,
        "grok/PostToolUse/run-terminal-command.json",
    );
    let AnyView::PostToolUse(post) = post.view() else {
        panic!()
    };
    assert_eq!(
        post.add_context("x").map(|r| parsed(&r)),
        Some(context("PostToolUse"))
    );
}

/// Grok ignores `SessionStart` stdout, discards a `UserPromptSubmit` hook's
/// context, treats `SubagentStart` as passive, and still prompts after an
/// `allow`.
#[test]
fn any_view_offers_grok_only_what_it_honors() {
    let p = fixture(
        AnyHarness::Grok,
        "grok/PreToolUse/run-terminal-command.json",
    );
    let AnyView::PreToolUse(pre) = p.view() else {
        panic!()
    };
    assert_eq!(pre.allow_skipping_prompt(), None);
    for rel in [
        "grok/SessionStart/cli.json",
        "grok/UserPromptSubmit/cli.json",
        "grok/SubagentStart/cli.json",
    ] {
        let p = fixture(AnyHarness::Grok, rel);
        let r = match p.view() {
            AnyView::SessionStart(v) => v.add_context("x"),
            AnyView::UserPromptSubmit(v) => v.add_context("x"),
            AnyView::SubagentStart(v) => v.add_context("x"),
            _ => panic!("{rel}"),
        };
        assert_eq!(r, None, "{rel}");
    }
}

#[test]
fn claude_code_denies_a_skill_shell_command() {
    let c = payload::<ClaudeCode>("PreSkillShellCommand");
    assert_eq!(
        parsed(&c.pre_skill_shell_command().unwrap().deny("not here")),
        json!({"hookSpecificOutput": {
            "hookEventName": "PreSkillShellCommand",
            "permissionDecision": "deny",
            "permissionDecisionReason": "not here"
        }})
    );
    let blank = parsed(&c.pre_skill_shell_command().unwrap().deny(" "));
    assert!(
        !blank["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty()
    );
    assert!(
        payload::<ClaudeCode>("PreToolUse")
            .pre_skill_shell_command()
            .is_none()
    );
}

#[test]
fn claude_code_blocks_tool_results_and_decides_permission_requests() {
    let tool = payload::<ClaudeCode>("PostToolUse");
    let permission = payload::<ClaudeCode>("PermissionRequest");
    assert_eq!(
        parsed(&tool.post_tool_use().unwrap().block("output looked wrong")),
        json!({"decision": "block", "reason": "output looked wrong"})
    );
    assert_eq!(
        parsed(&permission.permission_request().unwrap().deny("no network")),
        json!({"hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "no network"}
        }})
    );
    assert_eq!(
        parsed(
            &permission
                .permission_request()
                .unwrap()
                .allow_skipping_prompt()
        ),
        json!({"hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": {"behavior": "allow"}
        }})
    );
}

#[test]
fn claude_code_stops_take_context() {
    let stop = payload::<ClaudeCode>("Stop");
    let sub = payload::<ClaudeCode>("SubagentStop");
    assert_eq!(
        parsed(&stop.stop().unwrap().add_context("x")),
        context("Stop")
    );
    assert_eq!(
        parsed(&sub.subagent_stop().unwrap().add_context("x")),
        context("SubagentStop")
    );
    let c = any(AnyHarness::ClaudeCode, "Stop");
    let AnyView::Stop(c_stop) = c.view() else {
        panic!()
    };
    assert_eq!(
        c_stop.add_context("x").map(|r| parsed(&r)),
        Some(context("Stop"))
    );
    let cs = any(AnyHarness::ClaudeCode, "SubagentStop");
    let AnyView::SubagentStop(c_sub) = cs.view() else {
        panic!()
    };
    assert_eq!(
        c_sub.add_context("x").map(|r| parsed(&r)),
        Some(context("SubagentStop"))
    );
    let x = any(AnyHarness::Codex, "Stop");
    let AnyView::Stop(x_stop) = x.view() else {
        panic!()
    };
    assert_eq!(x_stop.add_context("x"), None);
}

#[test]
fn claude_code_replaces_a_tool_output() {
    let c = payload::<ClaudeCode>("PostToolUse");
    let output = json!({"stdout": "redacted", "exitCode": 0});
    assert_eq!(
        parsed(&c.post_tool_use().unwrap().replace_output(output.clone())),
        json!({"hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": output
        }})
    );
    let any_c = any(AnyHarness::ClaudeCode, "PostToolUse");
    let AnyView::PostToolUse(post) = any_c.view() else {
        panic!()
    };
    assert!(post.replace_output(json!("x")).is_some());
    let any_x = any(AnyHarness::Codex, "PostToolUse");
    let AnyView::PostToolUse(post) = any_x.view() else {
        panic!()
    };
    assert_eq!(post.replace_output(json!("x")), None);
}

#[test]
fn claude_code_rejects_a_prompt() {
    let c = payload::<ClaudeCode>("UserPromptSubmit");
    let submit = c.user_prompt_submit().unwrap();
    assert_eq!(
        parsed(&submit.reject_prompt("no secrets")),
        json!({"decision": "block", "reason": "no secrets"})
    );
    assert_eq!(
        parsed(&submit.reject_and_hide_prompt("no secrets")),
        json!({
            "decision": "block",
            "reason": "no secrets",
            "hookSpecificOutput": {
                "hookEventName": "UserPromptSubmit",
                "suppressOriginalPrompt": true
            }
        })
    );
    let blank = parsed(&submit.reject_prompt(" "));
    assert!(!blank["reason"].as_str().unwrap().trim().is_empty());
    let any_x = any(AnyHarness::Codex, "UserPromptSubmit");
    let AnyView::UserPromptSubmit(x) = any_x.view() else {
        panic!()
    };
    assert_eq!(x.reject_and_hide_prompt("no"), None);
}

#[test]
fn any_views_reject_prompts_and_block_tool_results_where_the_harness_can() {
    for h in [AnyHarness::ClaudeCode, AnyHarness::Codex, AnyHarness::Grok] {
        let p = any(h, "UserPromptSubmit");
        let AnyView::UserPromptSubmit(v) = p.view() else {
            panic!()
        };
        assert_eq!(
            parsed(&v.reject_prompt("slow down")),
            json!({"decision": "block", "reason": "slow down"})
        );
        let p = any(h, "PostToolUse");
        let AnyView::PostToolUse(v) = p.view() else {
            panic!()
        };
        assert_eq!(
            v.block("slow down").map(|r| parsed(&r)),
            Some(json!({"decision": "block", "reason": "slow down"}))
        );
    }

    let p = any(AnyHarness::Cursor, "beforeSubmitPrompt");
    let AnyView::UserPromptSubmit(v) = p.view() else {
        panic!()
    };
    assert_eq!(
        parsed(&v.reject_prompt("slow down")),
        json!({"continue": false, "user_message": "slow down"})
    );

    let p = any(AnyHarness::Cursor, "postToolUse");
    let AnyView::PostToolUse(v) = p.view() else {
        panic!()
    };
    assert_eq!(v.block("x"), None);

    let p = AnyPayload::parse_named(AnyHarness::Antigravity, "PostToolUse", "{}").unwrap();
    let AnyView::PostToolUse(v) = p.view() else {
        panic!()
    };
    assert_eq!(v.block("x"), None);
}

#[test]
fn grok_and_cursor_replace_blank_reasons() {
    let grok = payload::<Grok>("UserPromptSubmit");
    let cursor = payload::<Cursor>("beforeSubmitPrompt");
    let tool = payload::<Grok>("PostToolUse");
    assert_eq!(
        parsed(&grok.user_prompt_submit().unwrap().reject_prompt(" "))["reason"],
        "A hook rejected this prompt."
    );
    assert_eq!(
        parsed(&cursor.user_prompt_submit().unwrap().reject_prompt(""))["user_message"],
        "A hook rejected this prompt."
    );
    assert_eq!(
        parsed(&tool.post_tool_use().unwrap().block(""))["reason"],
        "A hook flagged this tool result."
    );
}

#[test]
fn any_permission_request_denies_and_allows_on_both_harnesses() {
    for h in [AnyHarness::ClaudeCode, AnyHarness::Codex] {
        let p = any(h, "PermissionRequest");
        let AnyView::PermissionRequest(v) = p.view() else {
            panic!()
        };
        assert_eq!(
            parsed(&v.deny("no network")),
            json!({"hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {"behavior": "deny", "message": "no network"}
            }})
        );
        assert_eq!(
            parsed(&v.allow_skipping_prompt()),
            json!({"hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {"behavior": "allow"}
            }})
        );
    }
}
