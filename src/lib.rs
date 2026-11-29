#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod error;
mod event;
mod harness;
mod payload;
pub mod prelude;
mod response;
mod tool;
pub mod view;

pub use error::Error;
pub use event::{
    AntigravityEvent, AnyEvent, ClaudeCodeEvent, CodexEvent, CursorEvent, EventKind, GrokEvent,
};
pub use harness::{Antigravity, AnyHarness, ClaudeCode, Codex, Cursor, Grok, Harness};
pub use payload::{AnyPayload, Fields, Payload};
pub use response::{
    AddContext, Allow, Ask, Block, Deny, RejectAndHidePrompt, RejectPrompt, ReplaceOutput,
    Response, RewriteInput,
};
pub use tool::{Edit, ShellKind, Tool, ToolCall};
pub use view::{AntigravityView, AnyView, ClaudeCodeView, CodexView, CursorView, GrokView};
