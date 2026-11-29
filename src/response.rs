//! Hook responses, built from the view of the event they answer. A response
//! the harness would not accept for an event does not compile.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::{
    Antigravity, AnyHarness, ClaudeCode, Codex, Cursor, Grok, Harness,
    view::{
        AnyPermissionRequest, AnyPostToolUse, AnyPreToolUse, AnySessionStart, AnyStop,
        AnySubagentStart, AnySubagentStop, AnyUserPromptSubmit, BeforeMcpExecution,
        BeforeShellExecution, PermissionRequest, PostInvocation, PostToolBatch, PostToolUse,
        PreInvocation, PreSkillShellCommand, PreToolUse, SessionStart, Stop, SubagentStart,
        SubagentStop, UserPromptSubmit,
    },
};

/// What a hook writes to stdout: a JSON object, or nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Response(Option<Value>);

impl Response {
    /// An empty stdout.
    pub fn none() -> Self {
        Self(None)
    }

    /// Whether the hook writes nothing.
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }

    /// The JSON the hook writes, if any.
    pub fn json(&self) -> Option<&Value> {
        self.0.as_ref()
    }

    /// Denies a `PreToolUse` call when no payload could be parsed. Grok reads
    /// Claude Code's envelope, and Claude Code also reads it as a deny on
    /// `PreSkillShellCommand`. On Cursor the same envelope also denies
    /// `beforeShellExecution` and `beforeMCPExecution`.
    ///
    /// ```
    /// use pabal::{AnyHarness, Response};
    /// let r = Response::deny_pre_tool_use(AnyHarness::Codex, "stdin was not JSON");
    /// assert_eq!(
    ///     r.json().unwrap()["hookSpecificOutput"]["permissionDecision"],
    ///     "deny"
    /// );
    /// let r = Response::deny_pre_tool_use(AnyHarness::Cursor, "stdin was not JSON");
    /// assert_eq!(r.json().unwrap()["permission"], "deny");
    /// ```
    pub fn deny_pre_tool_use(harness: AnyHarness, reason: &str) -> Self {
        let reason = nonblank(reason, DENY_FALLBACK);
        match harness {
            AnyHarness::ClaudeCode | AnyHarness::Codex | AnyHarness::Grok => {
                permission("PreToolUse", "deny", Some(reason))
            }
            AnyHarness::Cursor => cursor_permission("deny", reason),
            AnyHarness::Antigravity => decision("deny", reason),
        }
    }
}

impl fmt::Display for Response {
    /// Writes compact JSON, or nothing for [`Response::none`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(v) => write!(f, "{v}"),
            None => Ok(()),
        }
    }
}

fn hook_specific(event: &str, fields: Map<String, Value>) -> Response {
    let mut output = Map::from_iter([("hookEventName".to_owned(), json!(event))]);
    output.extend(fields);
    Response(Some(json!({ "hookSpecificOutput": output })))
}

fn permission(event: &str, decision: &str, reason: Option<&str>) -> Response {
    let mut fields = Map::from_iter([("permissionDecision".to_owned(), json!(decision))]);
    if let Some(reason) = reason {
        fields.insert("permissionDecisionReason".to_owned(), json!(reason));
    }
    hook_specific(event, fields)
}

/// Cursor's permission envelope. The CLI reads only `user_message`, and
/// passes it to the agent on a deny; hooks Cursor's server runs also read
/// `agent_message`.
fn cursor_permission(decision: &str, reason: &str) -> Response {
    Response(Some(json!({
        "permission": decision,
        "user_message": reason,
        "agent_message": reason,
    })))
}

/// The top-level `decision` envelope: Antigravity's `PreToolUse` and `Stop`
/// answers, and Claude Code's, Codex's and Grok's block on `Stop` and
/// `SubagentStop`.
/// `reason` reaches the agent or the user, whichever the decision involves.
fn decision(decision: &str, reason: &str) -> Response {
    Response(Some(json!({ "decision": decision, "reason": reason })))
}

/// Codex rejects a blank deny or block reason, and runs the tool anyway on
/// a deny. Cursor ignores an empty `followup_message`.
fn nonblank<'a>(reason: &'a str, fallback: &'a str) -> &'a str {
    if reason.trim().is_empty() {
        fallback
    } else {
        reason
    }
}

const DENY_FALLBACK: &str = "Denied by a hook.";
const BLOCK_FALLBACK: &str = "A hook blocked this stop; keep working.";
const PROMPT_REJECT_FALLBACK: &str = "A hook rejected this prompt.";
const TOOL_RESULT_BLOCK_FALLBACK: &str = "A hook flagged this tool result.";

fn context(event: &str, text: &str) -> Response {
    hook_specific(
        event,
        Map::from_iter([("additionalContext".to_owned(), json!(text))]),
    )
}

/// Cursor drops context longer than 10,000 characters.
fn cursor_context(text: &str) -> Response {
    Response(Some(json!({ "additional_context": text })))
}

/// Blocks the tool call, telling the agent why. `PreToolUse`, Claude Code's
/// `PreSkillShellCommand`, Cursor's `beforeShellExecution` and
/// `beforeMCPExecution`, and Claude Code's and Codex's `PermissionRequest`
/// have it:
///
/// ```compile_fail
/// use pabal::{Codex, Deny, Payload};
/// let p = Payload::<Codex>::parse("{}").unwrap();
/// p.session_end().unwrap().deny("no");
/// ```
pub trait Deny {
    /// A deny with `reason`; a blank reason becomes a fixed one.
    fn deny(&self, reason: &str) -> Response;
}

/// Adds text to the agent's context. On Claude Code's `Stop` and
/// `SubagentStop` the agent keeps running to act on it; elsewhere the outcome
/// does not change.
///
/// ```compile_fail
/// use pabal::{AddContext, Antigravity, Payload};
/// let p = Payload::<Antigravity>::parse_named("Stop", "{}").unwrap();
/// p.stop().unwrap().add_context("x");
/// ```
///
/// Grok ignores `SessionStart` stdout and discards a `UserPromptSubmit`
/// hook's context, so neither has it:
///
/// ```compile_fail
/// use pabal::{AddContext, Grok, Payload};
/// let p = Payload::<Grok>::parse(r#"{"hook_event_name":"SessionStart"}"#).unwrap();
/// p.session_start().unwrap().add_context("x");
/// ```
///
/// ```compile_fail
/// use pabal::{AddContext, Grok, Payload};
/// let p = Payload::<Grok>::parse(r#"{"hook_event_name":"UserPromptSubmit"}"#).unwrap();
/// p.user_prompt_submit().unwrap().add_context("x");
/// ```
pub trait AddContext {
    /// The response that adds `text`.
    fn add_context(&self, text: &str) -> Response;
}

/// Asks the user to confirm the tool call. Claude Code's, Antigravity's and
/// Grok's `PreToolUse` and Cursor's `beforeShellExecution` have it; Codex fails
/// open on `ask`, and Cursor ignores it on `preToolUse` and
/// `beforeMCPExecution`:
///
/// ```compile_fail
/// use pabal::{Ask, Codex, Payload};
/// let p = Payload::<Codex>::parse("{}").unwrap();
/// p.pre_tool_use().unwrap().ask("sure?");
/// ```
pub trait Ask {
    /// The response that asks, showing `reason`.
    fn ask(&self, reason: &str) -> Response;
}

/// Allows the tool call, skipping the user's own permission prompt. Claude
/// Code's and Antigravity's `PreToolUse` and Claude Code's and Codex's
/// `PermissionRequest` have it; Grok reads `allow` as "not blocked":
///
/// ```compile_fail
/// use pabal::{Allow, Codex, Payload};
/// let p = Payload::<Codex>::parse("{}").unwrap();
/// p.pre_tool_use().unwrap().allow_skipping_prompt();
/// ```
///
/// ```compile_fail
/// use pabal::{Allow, Grok, Payload};
/// let p = Payload::<Grok>::parse(r#"{"hook_event_name":"PreToolUse"}"#).unwrap();
/// p.pre_tool_use().unwrap().allow_skipping_prompt();
/// ```
pub trait Allow {
    /// The response that allows the call.
    fn allow_skipping_prompt(&self) -> Response;
}

/// Replaces the tool call's input before it runs, adding `context` to the
/// agent's context in the same answer when given and when the harness has a
/// field for it; Antigravity drops it. The harness's own
/// permission check then runs on the new input. Every harness's `PreToolUse`
/// has it, and no other event does:
///
/// ```compile_fail
/// use pabal::{Codex, Payload, RewriteInput};
/// use serde_json::Map;
/// let p = Payload::<Codex>::parse(r#"{"hook_event_name":"PostToolUse"}"#).unwrap();
/// p.post_tool_use().unwrap().rewrite_input(Map::new(), None);
/// ```
///
/// Claude Code never applies `updatedInput` on `PreSkillShellCommand`, and
/// any value keeps the command from running:
///
/// ```compile_fail
/// use pabal::{ClaudeCode, Payload, RewriteInput};
/// use serde_json::Map;
/// let p = Payload::<ClaudeCode>::parse(r#"{"hook_event_name":"PreSkillShellCommand"}"#).unwrap();
/// p.pre_skill_shell_command().unwrap().rewrite_input(Map::new(), None);
/// ```
pub trait RewriteInput {
    /// The response that runs the call with `input`.
    fn rewrite_input(&self, input: Map<String, Value>, context: Option<&str>) -> Response;
}

/// Answers `decision: block` with a reason. On `Stop` and `SubagentStop` it
/// keeps the agent from ending its turn, giving it `reason` as its next
/// prompt. Claude Code's, Codex's and Grok's `PostToolUse` also have it.
/// Claude Code's, Codex's and Grok's `Stop` and `SubagentStop`, Cursor's `stop`
/// and Antigravity's `Stop` have it; Cursor's `subagentStop` has none:
///
/// ```compile_fail
/// use pabal::{Block, Cursor, Payload};
/// let p = Payload::<Cursor>::parse(r#"{"hook_event_name":"subagentStop"}"#).unwrap();
/// p.subagent_stop().unwrap().block("finish the todos");
/// ```
pub trait Block {
    /// A block with `reason`; a blank reason becomes a fixed one.
    fn block(&self, reason: &str) -> Response;
}

/// Replaces the tool's output before the model sees it. Only Claude Code's
/// `PostToolUse` has it, for every tool. Claude Code keeps the original
/// output when the new one does not match the tool's output shape:
///
/// ```compile_fail
/// use pabal::{Codex, Payload, ReplaceOutput};
/// let p = Payload::<Codex>::parse(r#"{"hook_event_name":"PostToolUse"}"#).unwrap();
/// p.post_tool_use().unwrap().replace_output(serde_json::json!("x"));
/// ```
pub trait ReplaceOutput {
    /// The response that gives the model `output` in place of the tool's.
    fn replace_output(&self, output: Value) -> Response;
}

/// Rejects the user's prompt before the agent sees it, and shows `reason` to
/// the user. Every `UserPromptSubmit` view and Cursor's `beforeSubmitPrompt`
/// have it.
pub trait RejectPrompt {
    /// A rejection with `reason`; a blank reason becomes a fixed one.
    fn reject_prompt(&self, reason: &str) -> Response;
}

/// [`RejectPrompt`], with the original prompt left out of the message. Only
/// Claude Code's `UserPromptSubmit` has it:
///
/// ```compile_fail
/// use pabal::{Codex, Payload, RejectAndHidePrompt};
/// let p = Payload::<Codex>::parse(r#"{"hook_event_name":"UserPromptSubmit"}"#).unwrap();
/// p.user_prompt_submit().unwrap().reject_and_hide_prompt("no");
/// ```
pub trait RejectAndHidePrompt {
    /// A rejection with `reason` that hides the prompt.
    fn reject_and_hide_prompt(&self, reason: &str) -> Response;
}

impl<H: Harness> Deny for PreToolUse<'_, H> {
    fn deny(&self, reason: &str) -> Response {
        Response::deny_pre_tool_use(H::KIND, reason)
    }
}

/// Claude Code reads `ask` and `defer` as a refusal too, so this view has
/// only `Deny`.
impl Deny for PreSkillShellCommand<'_> {
    fn deny(&self, reason: &str) -> Response {
        permission(
            "PreSkillShellCommand",
            "deny",
            Some(nonblank(reason, "Denied by a hook.")),
        )
    }
}

impl Ask for PreToolUse<'_, ClaudeCode> {
    fn ask(&self, reason: &str) -> Response {
        permission("PreToolUse", "ask", Some(reason))
    }
}

/// Grok raises its permission prompt even where a mode or a saved grant
/// would have approved the call, naming the hook and showing `reason`.
impl Ask for PreToolUse<'_, Grok> {
    fn ask(&self, reason: &str) -> Response {
        permission("PreToolUse", "ask", Some(reason))
    }
}

impl Allow for PreToolUse<'_, ClaudeCode> {
    fn allow_skipping_prompt(&self) -> Response {
        permission("PreToolUse", "allow", None)
    }
}

fn permission_request(decision: Value) -> Response {
    hook_specific(
        "PermissionRequest",
        Map::from_iter([("decision".to_owned(), decision)]),
    )
}

macro_rules! permission_request_answers {
    ($($harness:ident),*) => {$(
        /// A deny tells the agent why. On Codex, a deny from any hook wins over
        /// every allow.
        impl Deny for PermissionRequest<'_, $harness> {
            fn deny(&self, reason: &str) -> Response {
                permission_request(json!({
                    "behavior": "deny",
                    "message": nonblank(reason, DENY_FALLBACK),
                }))
            }
        }

        /// Grants the permission without the user's prompt. On Codex, another
        /// hook's deny still wins.
        impl Allow for PermissionRequest<'_, $harness> {
            fn allow_skipping_prompt(&self) -> Response {
                permission_request(json!({ "behavior": "allow" }))
            }
        }
    )*};
}

permission_request_answers!(ClaudeCode, Codex);

impl Deny for AnyPermissionRequest<'_> {
    fn deny(&self, reason: &str) -> Response {
        match self {
            AnyPermissionRequest::ClaudeCode(v) => v.deny(reason),
            AnyPermissionRequest::Codex(v) => v.deny(reason),
        }
    }
}

impl Allow for AnyPermissionRequest<'_> {
    fn allow_skipping_prompt(&self) -> Response {
        match self {
            AnyPermissionRequest::ClaudeCode(v) => v.allow_skipping_prompt(),
            AnyPermissionRequest::Codex(v) => v.allow_skipping_prompt(),
        }
    }
}

fn hook_specific_rewrite(
    mut fields: Map<String, Value>,
    input: Map<String, Value>,
    context: Option<&str>,
) -> Response {
    fields.insert("updatedInput".to_owned(), Value::Object(input));
    if let Some(text) = context {
        fields.insert("additionalContext".to_owned(), json!(text));
    }
    hook_specific("PreToolUse", fields)
}

/// The input replaces the whole object, so it keeps the fields the hook
/// leaves alone.
impl RewriteInput for PreToolUse<'_, ClaudeCode> {
    fn rewrite_input(&self, input: Map<String, Value>, context: Option<&str>) -> Response {
        hook_specific_rewrite(Map::new(), input, context)
    }
}

/// Grok applies the last rewrite once every hook has run, and blocks the call
/// when the new input fails the tool's schema.
impl RewriteInput for PreToolUse<'_, Grok> {
    fn rewrite_input(&self, input: Map<String, Value>, context: Option<&str>) -> Response {
        hook_specific_rewrite(Map::new(), input, context)
    }
}

/// Codex applies `updatedInput` only beside an `allow`, which it otherwise
/// rejects. The call still goes through Codex's own approval. Shell and
/// `apply_patch` calls take only `command` from the input and keep their
/// other arguments.
impl RewriteInput for PreToolUse<'_, Codex> {
    fn rewrite_input(&self, input: Map<String, Value>, context: Option<&str>) -> Response {
        let allow = Map::from_iter([("permissionDecision".to_owned(), json!("allow"))]);
        hook_specific_rewrite(allow, input, context)
    }
}

/// Cursor reads only the fields it knows for each tool, such as a shell
/// call's `command`, `cwd` and `timeout`.
impl RewriteInput for PreToolUse<'_, Cursor> {
    fn rewrite_input(&self, input: Map<String, Value>, context: Option<&str>) -> Response {
        let mut answer = Map::from_iter([("updated_input".to_owned(), Value::Object(input))]);
        if let Some(text) = context {
            answer.insert("additional_context".to_owned(), json!(text));
        }
        Response(Some(Value::Object(answer)))
    }
}

impl Ask for PreToolUse<'_, Antigravity> {
    fn ask(&self, reason: &str) -> Response {
        decision("ask", reason)
    }
}

/// Antigravity approves where its default policy would prompt, and still
/// honors the user's explicit rules. Its plain `allow` only defers to the
/// next hook or the default policy.
impl Allow for PreToolUse<'_, Antigravity> {
    fn allow_skipping_prompt(&self) -> Response {
        Response(Some(json!({ "decision": "auto_approve" })))
    }
}

/// Antigravity merges the input's top-level keys into the call's arguments,
/// so it can add or replace a key but not remove one, and tells the agent
/// which keys changed. A `reason` beside `allow` does not reach the agent, so
/// `context` is dropped.
impl RewriteInput for PreToolUse<'_, Antigravity> {
    fn rewrite_input(&self, input: Map<String, Value>, _context: Option<&str>) -> Response {
        Response(Some(json!({ "decision": "allow", "overwrite": input })))
    }
}

/// Antigravity re-enters its loop and injects the reason as a system
/// message. The payload's `fullyIdle` is `false` while background tasks run.
impl Block for Stop<'_, Antigravity> {
    fn block(&self, reason: &str) -> Response {
        decision("continue", nonblank(reason, BLOCK_FALLBACK))
    }
}

fn inject_system_message(text: &str) -> Response {
    Response(Some(json!({
        "injectSteps": [{ "systemMessage": { "systemMessage": text } }]
    })))
}

/// The text stays in the conversation history as a system message.
impl AddContext for SessionStart<'_, Antigravity> {
    fn add_context(&self, text: &str) -> Response {
        inject_system_message(text)
    }
}

/// The text stays in the conversation history as a system message, added before
/// the model call.
impl AddContext for PreInvocation<'_> {
    fn add_context(&self, text: &str) -> Response {
        inject_system_message(text)
    }
}

/// The text stays in the conversation history as a system message, added after
/// the model call.
impl AddContext for PostInvocation<'_> {
    fn add_context(&self, text: &str) -> Response {
        inject_system_message(text)
    }
}

macro_rules! decision_block {
    ($($view:ident $harness:ident),*) => {$(
        impl Block for $view<'_, $harness> {
            fn block(&self, reason: &str) -> Response {
                decision("block", nonblank(reason, BLOCK_FALLBACK))
            }
        }
    )*};
}

decision_block!(
    Stop ClaudeCode,
    Stop Codex,
    SubagentStop ClaudeCode,
    SubagentStop Codex,
    Stop Grok,
    SubagentStop Grok
);

/// Cursor submits the message as the user's next prompt, and stops
/// following up after the `loop_limit` in `hooks.json`.
impl Block for Stop<'_, Cursor> {
    fn block(&self, reason: &str) -> Response {
        Response(Some(
            json!({ "followup_message": nonblank(reason, BLOCK_FALLBACK) }),
        ))
    }
}

macro_rules! prompt_and_tool_result_answers {
    ($($harness:ident),*) => {$(
        impl RejectPrompt for UserPromptSubmit<'_, $harness> {
            fn reject_prompt(&self, reason: &str) -> Response {
                decision("block", nonblank(reason, PROMPT_REJECT_FALLBACK))
            }
        }

        /// The tool has run. The model reads the reason beside the result.
        impl Block for PostToolUse<'_, $harness> {
            fn block(&self, reason: &str) -> Response {
                decision("block", nonblank(reason, TOOL_RESULT_BLOCK_FALLBACK))
            }
        }
    )*};
}

prompt_and_tool_result_answers!(ClaudeCode, Codex, Grok);

impl RejectPrompt for UserPromptSubmit<'_, Cursor> {
    fn reject_prompt(&self, reason: &str) -> Response {
        Response(Some(json!({
            "continue": false,
            "user_message": nonblank(reason, PROMPT_REJECT_FALLBACK),
        })))
    }
}

impl RejectPrompt for AnyUserPromptSubmit<'_> {
    fn reject_prompt(&self, reason: &str) -> Response {
        match self {
            AnyUserPromptSubmit::ClaudeCode(v) => v.reject_prompt(reason),
            AnyUserPromptSubmit::Codex(v) => v.reject_prompt(reason),
            AnyUserPromptSubmit::Cursor(v) => v.reject_prompt(reason),
            AnyUserPromptSubmit::Grok(v) => v.reject_prompt(reason),
        }
    }
}

impl AnyPostToolUse<'_> {
    /// [`Block::block`], or `None` on a harness without it.
    pub fn block(&self, reason: &str) -> Option<Response> {
        match self {
            AnyPostToolUse::ClaudeCode(v) => Some(v.block(reason)),
            AnyPostToolUse::Codex(v) => Some(v.block(reason)),
            AnyPostToolUse::Grok(v) => Some(v.block(reason)),
            AnyPostToolUse::Cursor(_) | AnyPostToolUse::Antigravity(_) => None,
        }
    }
}

impl AnyStop<'_> {
    /// [`Block::block`], or `None` on a harness without it.
    pub fn block(&self, reason: &str) -> Option<Response> {
        match self {
            AnyStop::ClaudeCode(v) => Some(v.block(reason)),
            AnyStop::Codex(v) => Some(v.block(reason)),
            AnyStop::Cursor(v) => Some(v.block(reason)),
            AnyStop::Grok(v) => Some(v.block(reason)),
            AnyStop::Antigravity(v) => Some(v.block(reason)),
        }
    }
}

impl AnySubagentStop<'_> {
    /// [`Block::block`], or `None` on a harness without it.
    pub fn block(&self, reason: &str) -> Option<Response> {
        match self {
            AnySubagentStop::ClaudeCode(v) => Some(v.block(reason)),
            AnySubagentStop::Codex(v) => Some(v.block(reason)),
            AnySubagentStop::Grok(v) => Some(v.block(reason)),
            AnySubagentStop::Cursor(_) => None,
        }
    }
}

impl AddContext for PostToolBatch<'_> {
    fn add_context(&self, text: &str) -> Response {
        context("PostToolBatch", text)
    }
}

macro_rules! cursor_deny {
    ($($view:ident),*) => {$(
        impl Deny for $view<'_> {
            fn deny(&self, reason: &str) -> Response {
                Response::deny_pre_tool_use(AnyHarness::Cursor, reason)
            }
        }
    )*};
}

cursor_deny!(BeforeShellExecution, BeforeMcpExecution);

impl Ask for BeforeShellExecution<'_> {
    fn ask(&self, reason: &str) -> Response {
        cursor_permission("ask", reason)
    }
}

macro_rules! add_context {
    ($($view:ident $harness:ident),*) => {$(
        impl AddContext for $view<'_, $harness> {
            fn add_context(&self, text: &str) -> Response {
                context(stringify!($view), text)
            }
        }
    )*};
}

add_context!(
    PreToolUse ClaudeCode,
    PreToolUse Codex,
    PostToolUse ClaudeCode,
    PostToolUse Codex,
    UserPromptSubmit ClaudeCode,
    UserPromptSubmit Codex,
    SessionStart ClaudeCode,
    SessionStart Codex,
    SubagentStart ClaudeCode,
    SubagentStart Codex,
    // Claude Code gives the text to the agent as feedback and keeps it running.
    Stop ClaudeCode,
    SubagentStop ClaudeCode,
    // Grok delivers the text to the model after the call has run, beside
    // its result.
    PreToolUse Grok,
    PostToolUse Grok
);

macro_rules! cursor_add_context {
    ($($view:ident),*) => {$(
        impl AddContext for $view<'_, Cursor> {
            fn add_context(&self, text: &str) -> Response {
                cursor_context(text)
            }
        }
    )*};
}

cursor_add_context!(SessionStart, PreToolUse, PostToolUse);

macro_rules! any_add_context {
    ($($any:ident [$($with:ident)*] [$($without:ident)*];)*) => {$(
        impl $any<'_> {
            /// [`AddContext::add_context`], or `None` on a harness without it.
            pub fn add_context(&self, text: &str) -> Option<Response> {
                match self {
                    $($any::$with(v) => Some(v.add_context(text)),)*
                    $($any::$without(_) => None,)*
                }
            }
        }
    )*};
}

any_add_context! {
    AnySessionStart [ClaudeCode Codex Cursor Antigravity] [Grok];
    AnyPreToolUse [ClaudeCode Codex Cursor Grok] [Antigravity];
    AnyPostToolUse [ClaudeCode Codex Cursor Grok] [Antigravity];
    AnyUserPromptSubmit [ClaudeCode Codex] [Cursor Grok];
    AnyStop [ClaudeCode] [Codex Cursor Antigravity Grok];
    AnySubagentStop [ClaudeCode] [Codex Cursor Grok];
    AnySubagentStart [ClaudeCode Codex] [Cursor Grok];
}

impl ReplaceOutput for PostToolUse<'_, ClaudeCode> {
    fn replace_output(&self, output: Value) -> Response {
        hook_specific(
            "PostToolUse",
            Map::from_iter([("updatedToolOutput".to_owned(), output)]),
        )
    }
}

impl RejectAndHidePrompt for UserPromptSubmit<'_, ClaudeCode> {
    fn reject_and_hide_prompt(&self, reason: &str) -> Response {
        let mut answer = self.reject_prompt(reason);
        if let Some(Value::Object(fields)) = &mut answer.0 {
            fields.insert(
                "hookSpecificOutput".to_owned(),
                json!({ "hookEventName": "UserPromptSubmit", "suppressOriginalPrompt": true }),
            );
        }
        answer
    }
}

impl AnyPostToolUse<'_> {
    /// [`ReplaceOutput::replace_output`], or `None` on a harness without it.
    pub fn replace_output(&self, output: Value) -> Option<Response> {
        match self {
            AnyPostToolUse::ClaudeCode(v) => Some(v.replace_output(output)),
            AnyPostToolUse::Codex(_)
            | AnyPostToolUse::Cursor(_)
            | AnyPostToolUse::Antigravity(_)
            | AnyPostToolUse::Grok(_) => None,
        }
    }
}

impl AnyUserPromptSubmit<'_> {
    /// [`RejectAndHidePrompt::reject_and_hide_prompt`], or `None` on a harness
    /// without it.
    pub fn reject_and_hide_prompt(&self, reason: &str) -> Option<Response> {
        match self {
            AnyUserPromptSubmit::ClaudeCode(v) => Some(v.reject_and_hide_prompt(reason)),
            AnyUserPromptSubmit::Codex(_)
            | AnyUserPromptSubmit::Cursor(_)
            | AnyUserPromptSubmit::Grok(_) => None,
        }
    }
}

impl Deny for AnyPreToolUse<'_> {
    fn deny(&self, reason: &str) -> Response {
        Response::deny_pre_tool_use(self.fields().harness(), reason)
    }
}

impl AnyPreToolUse<'_> {
    /// [`Ask::ask`], or `None` on a harness without it.
    pub fn ask(&self, reason: &str) -> Option<Response> {
        match self {
            AnyPreToolUse::ClaudeCode(v) => Some(v.ask(reason)),
            AnyPreToolUse::Antigravity(v) => Some(v.ask(reason)),
            AnyPreToolUse::Grok(v) => Some(v.ask(reason)),
            AnyPreToolUse::Codex(_) | AnyPreToolUse::Cursor(_) => None,
        }
    }

    /// [`RewriteInput::rewrite_input`], or `None` on a harness without it.
    pub fn rewrite_input(
        &self,
        input: Map<String, Value>,
        context: Option<&str>,
    ) -> Option<Response> {
        match self {
            AnyPreToolUse::ClaudeCode(v) => Some(v.rewrite_input(input, context)),
            AnyPreToolUse::Codex(v) => Some(v.rewrite_input(input, context)),
            AnyPreToolUse::Cursor(v) => Some(v.rewrite_input(input, context)),
            AnyPreToolUse::Grok(v) => Some(v.rewrite_input(input, context)),
            AnyPreToolUse::Antigravity(v) => Some(v.rewrite_input(input, context)),
        }
    }

    /// [`Allow::allow_skipping_prompt`], or `None` on a harness without it.
    pub fn allow_skipping_prompt(&self) -> Option<Response> {
        match self {
            AnyPreToolUse::ClaudeCode(v) => Some(v.allow_skipping_prompt()),
            AnyPreToolUse::Antigravity(v) => Some(v.allow_skipping_prompt()),
            AnyPreToolUse::Codex(_) | AnyPreToolUse::Cursor(_) | AnyPreToolUse::Grok(_) => None,
        }
    }
}
