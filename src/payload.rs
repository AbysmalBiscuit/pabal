use std::{marker::PhantomData, path::Path};

use serde_json::Value;

use crate::{
    Antigravity, AnyEvent, AnyHarness, ClaudeCode, Codex, Cursor, Error, EventKind, Grok, Harness,
    Tool,
};

/// A hook payload from harness `H`: its event and the raw JSON.
#[derive(Debug, Clone)]
pub struct Payload<H: Harness> {
    event: H::Event,
    raw: Value,
    _h: PhantomData<fn() -> H>,
}

impl<H: Harness> Payload<H> {
    /// Parses hook stdin. Fails only when it is not a JSON object.
    ///
    /// ```
    /// use pabal::{Codex, CodexEvent, Payload};
    /// let p = Payload::<Codex>::parse(r#"{"hook_event_name":"Stop"}"#).unwrap();
    /// assert_eq!(p.event(), &CodexEvent::Stop);
    /// assert!(Payload::<Codex>::parse("[]").is_err());
    /// ```
    pub fn parse(stdin: &str) -> Result<Self, Error> {
        Self::from_value(serde_json::from_str(stdin)?)
    }

    /// Parses hook stdin from a harness that leaves the event out of the
    /// payload, such as Antigravity before 1.5. `event` names it, typically
    /// from a flag the hook's config passes; an event name in the payload
    /// still wins. The raw payload stays as sent.
    ///
    /// ```
    /// use pabal::{Antigravity, AntigravityEvent, Payload};
    /// let p = Payload::<Antigravity>::parse_named("Stop", r#"{"conversationId":"c1"}"#).unwrap();
    /// assert_eq!(p.event(), &AntigravityEvent::Stop);
    /// ```
    pub fn parse_named(event: &str, stdin: &str) -> Result<Self, Error> {
        Self::new(serde_json::from_str(stdin)?, event)
    }

    /// Wraps an already parsed payload. Fails only when it is not an object.
    pub fn from_value(raw: Value) -> Result<Self, Error> {
        Self::new(raw, "")
    }

    fn new(raw: Value, event: &str) -> Result<Self, Error> {
        if !raw.is_object() {
            return Err(Error::NotObject);
        }
        let event = H::Event::from(first(&raw, H::KEYS.event).unwrap_or(event));
        Ok(Self {
            event,
            raw,
            _h: PhantomData,
        })
    }

    /// The event, from `hook_event_name` (Antigravity: also `hookEventName`).
    pub fn event(&self) -> &H::Event {
        &self.event
    }

    /// Narrows the payload to its event's view.
    pub fn view(&self) -> H::View<'_> {
        H::view(self)
    }
}

/// The accessors every payload has, whatever its harness.
///
/// Each reads the harness's own spelling of the field. An absent field, a JSON
/// `null`, a wrong-typed value and an empty string all read as `None`.
#[ambassador::delegatable_trait]
pub trait Fields {
    /// The harness that sent the payload.
    fn harness(&self) -> AnyHarness;
    /// The event in its harness-independent form.
    fn any_event(&self) -> AnyEvent;
    /// The `hook_event_name` as sent, or as named to
    /// [`Payload::parse_named`], including events this crate does not know.
    fn event_name(&self) -> String;
    /// The `session_id`. Cursor sends it only on `sessionStart` and
    /// `sessionEnd`, equal to `conversation_id`, so on Cursor this falls back
    /// to `conversation_id`.
    fn session_id(&self) -> Option<&str>;
    /// The `cwd`, verbatim.
    fn cwd(&self) -> Option<&Path>;
    /// The `transcript_path`, verbatim.
    fn transcript_path(&self) -> Option<&Path>;
    /// The raw `agent_id` (Cursor: `subagent_id`; Grok: `subagentId`, sent
    /// only on `SubagentStart` and `SubagentStop`), set for subagents and for
    /// Claude Code forks alike.
    fn agent_id(&self) -> Option<&str>;
    /// The subagent this payload speaks for: `agent_id` when `agent_type`
    /// (Cursor: `subagent_type`; Grok: `subagentType`) is also set. A Claude
    /// Code fork has no `agent_type` and speaks for its session. A Grok
    /// subagent's own events name it only by their session id.
    fn agent(&self) -> Option<&str>;
    /// The `tool_use_id` of a single-tool event. On Claude Code's
    /// `PreSkillShellCommand` it identifies the command and names no tool call
    /// in the transcript.
    fn tool_use_id(&self) -> Option<&str>;
    /// The tool call of a single-tool event; `None` when the payload names no
    /// tool.
    fn tool(&self) -> Option<Tool<'_>>;
    /// The payload as parsed, for fields this crate does not model.
    fn raw(&self) -> &Value;
}

impl<H: Harness> Fields for Payload<H> {
    fn harness(&self) -> AnyHarness {
        H::KIND
    }

    fn any_event(&self) -> AnyEvent {
        self.event.to_any()
    }

    fn event_name(&self) -> String {
        self.event.to_string()
    }

    fn session_id(&self) -> Option<&str> {
        first(&self.raw, H::KEYS.session_id)
    }

    fn cwd(&self) -> Option<&Path> {
        first(&self.raw, H::KEYS.cwd).map(Path::new)
    }

    fn transcript_path(&self) -> Option<&Path> {
        first(&self.raw, H::KEYS.transcript_path).map(Path::new)
    }

    fn agent_id(&self) -> Option<&str> {
        first(&self.raw, H::KEYS.agent_id)
    }

    fn agent(&self) -> Option<&str> {
        first(&self.raw, H::KEYS.agent_type).and(first(&self.raw, H::KEYS.agent))
    }

    fn tool_use_id(&self) -> Option<&str> {
        first(&self.raw, H::KEYS.tool_use_id)
    }

    fn tool(&self) -> Option<Tool<'_>> {
        H::tool(&self.raw, self.cwd())
    }

    fn raw(&self) -> &Value {
        &self.raw
    }
}

/// A payload whose harness is chosen at runtime.
#[derive(Debug, Clone, ambassador::Delegate)]
#[delegate(Fields)]
#[allow(missing_docs, reason = "each variant is its harness")]
pub enum AnyPayload {
    ClaudeCode(Payload<ClaudeCode>),
    Codex(Payload<Codex>),
    Cursor(Payload<Cursor>),
    Antigravity(Payload<Antigravity>),
    Grok(Payload<Grok>),
}

impl AnyPayload {
    /// Parses hook stdin as coming from `harness`.
    pub fn parse(harness: AnyHarness, stdin: &str) -> Result<Self, Error> {
        Self::from_value(harness, serde_json::from_str(stdin)?)
    }

    /// Parses hook stdin as coming from `harness`, naming its event as
    /// [`Payload::parse_named`] does.
    pub fn parse_named(harness: AnyHarness, event: &str, stdin: &str) -> Result<Self, Error> {
        Self::new(harness, serde_json::from_str(stdin)?, event)
    }

    /// Wraps an already parsed payload from `harness`.
    pub fn from_value(harness: AnyHarness, raw: Value) -> Result<Self, Error> {
        Self::new(harness, raw, "")
    }

    fn new(harness: AnyHarness, raw: Value, event: &str) -> Result<Self, Error> {
        Ok(match harness {
            AnyHarness::ClaudeCode => Self::ClaudeCode(Payload::new(raw, event)?),
            AnyHarness::Codex => Self::Codex(Payload::new(raw, event)?),
            AnyHarness::Cursor => Self::Cursor(Payload::new(raw, event)?),
            AnyHarness::Antigravity => Self::Antigravity(Payload::new(raw, event)?),
            AnyHarness::Grok => Self::Grok(Payload::new(raw, event)?),
        })
    }

    /// Parses hook stdin, guessing the harness with [`AnyHarness::infer`].
    ///
    /// ```
    /// use pabal::{AnyHarness, AnyPayload, Fields};
    /// let p = AnyPayload::parse_inferred(r#"{"hook_event_name":"Stop","turn_id":"t"}"#);
    /// assert_eq!(p.unwrap().harness(), AnyHarness::Codex);
    /// ```
    pub fn parse_inferred(stdin: &str) -> Result<Self, Error> {
        let raw: Value = serde_json::from_str(stdin)?;
        Self::from_value(AnyHarness::infer(&raw), raw)
    }
}

/// A non-empty string field, else `None`.
pub(crate) fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str().filter(|s| !s.is_empty())
}

/// The first of `keys` that holds a non-empty string. A key starting with `/`
/// is a JSON pointer.
fn first<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| {
        if key.starts_with('/') {
            v.pointer(key)?.as_str().filter(|s| !s.is_empty())
        } else {
            text(v, key)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CodexEvent;

    #[test]
    fn not_an_object_is_the_only_error() {
        assert!(matches!(
            Payload::<Codex>::parse("[]"),
            Err(Error::NotObject)
        ));
        assert!(matches!(
            Payload::<Codex>::parse("nope"),
            Err(Error::Json(_))
        ));
        let empty = Payload::<Codex>::parse("{}").unwrap();
        assert_eq!(empty.event(), &CodexEvent::Other(String::new()));
    }

    #[test]
    fn blank_and_wrong_typed_fields_are_none() {
        let p = Payload::<ClaudeCode>::parse(
            r#"{"session_id":"","cwd":null,"transcript_path":7,"tool_use_id":["x"]}"#,
        )
        .unwrap();
        assert_eq!(
            (
                p.session_id(),
                p.cwd(),
                p.transcript_path(),
                p.tool_use_id()
            ),
            (None, None, None, None)
        );
    }

    #[test]
    fn codex_null_transcript_path_is_none() {
        let p = Payload::<Codex>::parse(r#"{"session_id":"0199a-root","transcript_path":null,"cwd":"CWD","hook_event_name":"SessionStart","model":"gpt-5","permission_mode":"default","source":"resume"}"#).unwrap();
        assert_eq!(p.event(), &CodexEvent::SessionStart);
        assert_eq!(p.session_id(), Some("0199a-root"));
        assert_eq!(p.cwd(), Some(Path::new("CWD")));
        assert_eq!(p.transcript_path(), None);
    }

    #[test]
    fn missing_identity_stays_missing() {
        let p = Payload::<ClaudeCode>::parse(
            r#"{ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": "ls" } }"#,
        )
        .unwrap();
        assert!(p.session_id().is_none() && p.cwd().is_none());
    }

    #[test]
    fn claude_forks_speak_for_their_session() {
        let fork = Payload::<ClaudeCode>::parse(r#"{"agent_id":"f1"}"#).unwrap();
        assert_eq!((fork.agent_id(), fork.agent()), (Some("f1"), None));
        let sub =
            Payload::<ClaudeCode>::parse(r#"{"agent_id":"a1","agent_type":"Explore"}"#).unwrap();
        assert_eq!(sub.agent(), Some("a1"));
        let blank = Payload::<ClaudeCode>::parse(r#"{"agent_id":"a1","agent_type":""}"#).unwrap();
        assert_eq!(blank.agent(), None);
    }

    #[test]
    fn codex_uses_the_same_subagent_rule() {
        let fork = Payload::<Codex>::parse(r#"{"agent_id":"f1"}"#).unwrap();
        assert_eq!((fork.agent_id(), fork.agent()), (Some("f1"), None));
        let sub = Payload::<Codex>::parse(r#"{"agent_id":"a1","agent_type":"worker"}"#).unwrap();
        assert_eq!(sub.agent(), Some("a1"));
        let blank = Payload::<Codex>::parse(r#"{"agent_id":"a1","agent_type":""}"#).unwrap();
        assert_eq!(blank.agent(), None);
    }

    #[test]
    fn cursor_reads_its_own_spellings() {
        let tool = Payload::<Cursor>::parse(
            r#"{"hook_event_name":"preToolUse","conversation_id":"c1","cwd":"/w","tool_use_id":"t1"}"#,
        )
        .unwrap();
        assert_eq!(
            (tool.session_id(), tool.cwd(), tool.tool_use_id()),
            (Some("c1"), Some(Path::new("/w")), Some("t1"))
        );
        let start = Payload::<Cursor>::parse(
            r#"{"hook_event_name":"subagentStart","conversation_id":"c1","session_id":"s1",
                "subagent_id":"a1","subagent_type":"explore","parent_conversation_id":"c1"}"#,
        )
        .unwrap();
        assert_eq!(start.session_id(), Some("s1"));
        assert_eq!((start.agent_id(), start.agent()), (Some("a1"), Some("a1")));
        let stop = Payload::<Cursor>::parse(
            r#"{"hook_event_name":"subagentStop","subagent_type":"explore"}"#,
        )
        .unwrap();
        assert_eq!(stop.agent(), None);
    }

    #[test]
    fn a_named_event_fills_in_only_a_missing_hook_event_name() {
        let named = AnyPayload::parse_named(
            AnyHarness::Antigravity,
            "PreToolUse",
            r#"{"conversationId":"c1","transcriptPath":"/t.jsonl"}"#,
        )
        .unwrap();
        assert_eq!(named.any_event(), AnyEvent::PreToolUse);
        assert!(named.raw().get("hook_event_name").is_none());
        assert_eq!(
            (named.session_id(), named.transcript_path()),
            (Some("c1"), Some(Path::new("/t.jsonl")))
        );
        let sent =
            Payload::<Codex>::parse_named("Stop", r#"{"hook_event_name":"SessionStart"}"#).unwrap();
        assert_eq!(sent.event(), &CodexEvent::SessionStart);
    }

    #[test]
    fn any_payload_delegates() {
        let p = AnyPayload::parse(
            AnyHarness::Codex,
            r#"{"hook_event_name":"PreToolUse","session_id":"s","cwd":"/w"}"#,
        )
        .unwrap();
        assert_eq!(p.harness(), AnyHarness::Codex);
        assert_eq!(p.any_event(), AnyEvent::PreToolUse);
        assert_eq!(p.event_name(), "PreToolUse");
        assert_eq!(
            (p.session_id(), p.cwd()),
            (Some("s"), Some(Path::new("/w")))
        );
        let q = AnyPayload::parse_inferred(r#"{"hook_event_name":"PreToolUse","turn_id":"t"}"#)
            .unwrap();
        assert_eq!(q.harness(), AnyHarness::Codex);
        assert!(matches!(
            AnyPayload::parse_inferred("[]"),
            Err(Error::NotObject)
        ));
    }
}
