use std::path::Path;

use serde_json::Value;

use super::{AnyHarness, Harness, Keys, sealed};
use crate::{
    AntigravityEvent, Payload, Tool,
    payload::text,
    tool::field,
    view::{
        AntigravityView, PostInvocation, PostToolUse, PreInvocation, PreToolUse, Raw, SessionStart,
        Stop,
    },
};

/// Google Antigravity.
///
/// Antigravity before 1.5 leaves the event out of the payload, so parse its
/// stdin with [`Payload::parse_named`], naming the event the hook was
/// configured for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Antigravity;

impl sealed::Sealed for Antigravity {}

impl Harness for Antigravity {
    type Event = AntigravityEvent;
    type View<'a> = AntigravityView<'a>;

    const KEYS: Keys = Keys {
        event: &["hook_event_name", "hookEventName"],
        session_id: &["conversationId"],
        cwd: &["cwd"],
        transcript_path: &["transcriptPath"],
        agent_id: &[],
        agent_type: &[],
        agent: &[],
        tool_use_id: &["/toolCall/id"],
    };
    const KIND: AnyHarness = AnyHarness::Antigravity;

    fn tool<'a>(payload: &'a Value, cwd: Option<&'a Path>) -> Option<Tool<'a>> {
        let call = payload.get("toolCall")?;
        let name = text(call, "name")?;
        let args = field(call, "args");
        let known = match name {
            "run_command" => {
                let cwd = text(args, "Cwd").map(Path::new).or(cwd);
                Tool::shell(args, "CommandLine", cwd, None)
            }
            "write_file" | "edit_file" => Tool::write(args, "Path"),
            "write_to_file" | "replace_file_content" | "multi_replace_file_content" => {
                Tool::write(args, "TargetFile")
            }
            _ => None,
        };
        Some(known.unwrap_or(Tool::Other { name, input: args }))
    }

    fn view(payload: &Payload<Self>) -> AntigravityView<'_> {
        match payload.event() {
            AntigravityEvent::SessionStart => AntigravityView::SessionStart(SessionStart(payload)),
            AntigravityEvent::PreToolUse => AntigravityView::PreToolUse(PreToolUse(payload)),
            AntigravityEvent::PostToolUse => AntigravityView::PostToolUse(PostToolUse(payload)),
            AntigravityEvent::PreInvocation => {
                AntigravityView::PreInvocation(PreInvocation(payload))
            }
            AntigravityEvent::PostInvocation => {
                AntigravityView::PostInvocation(PostInvocation(payload))
            }
            AntigravityEvent::Stop => AntigravityView::Stop(Stop(payload)),
            AntigravityEvent::Other(_) => AntigravityView::Other(Raw(payload)),
        }
    }
}
