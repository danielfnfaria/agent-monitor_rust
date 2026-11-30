//! Anti-corruption layer (D9): raw transcript line -> `Event`.
//!
//! The only place that knows transcript internal formats and `serde_json`.
//! Unknown line types, malformed JSON and truncated lines **are not errors**:
//! they are expected input, and become a counter.

pub mod antigravity;

use crate::summary::summarize;
use crate::translation::antigravity::{
    AntigravityContext, AntigravitySignal, AntigravityTranslator,
};
use chrono::{DateTime, Utc};
use domain::{Event, MessageId, SessionColor, SessionId, SessionPlatform, Tokens, ToolUseId};
use serde_json::Value;

/// Which session transcript format is being read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SourceKind {
    #[default]
    Claude,
    Antigravity,
}

/// Format-dispatched stateful translator used by [`crate::reader::IncrementalReader`].
#[derive(Debug)]
pub enum FormatTranslator {
    Claude(Translator),
    Antigravity(AntigravityTranslator),
}

impl FormatTranslator {
    pub fn claude() -> Self {
        Self::Claude(Translator::new())
    }

    pub fn antigravity(context: AntigravityContext) -> Self {
        Self::Antigravity(AntigravityTranslator::new(context))
    }

    pub fn fresh_same_kind(&self) -> Self {
        match self {
            Self::Claude(_) => Self::Claude(Translator::new()),
            Self::Antigravity(t) => Self::Antigravity(AntigravityTranslator::new(
                // Recreate with the same session context on file restart.
                t.context_clone(),
            )),
        }
    }

    pub fn unrecognized(&self) -> u64 {
        match self {
            Self::Claude(t) => t.unrecognized,
            Self::Antigravity(t) => t.unrecognized,
        }
    }

    pub fn malformed(&self) -> u64 {
        match self {
            Self::Claude(t) => t.malformed,
            Self::Antigravity(t) => t.malformed,
        }
    }

    pub fn feed(&mut self, line: &str) -> (Vec<Event>, Vec<AntigravitySignal>) {
        match self {
            Self::Claude(t) => (t.feed(line), Vec::new()),
            Self::Antigravity(t) => {
                let out = t.feed(line);
                (out.events, out.signals)
            }
        }
    }
}

/// Result of translating one line. No variant is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Translation {
    Recognized(Event),
    /// A type the observer does not translate (includes `isMeta: true`); counted.
    UnknownType,
    /// Invalid JSON, truncated line, or a known type without the expected fields.
    Malformed,
}

/// Translates one line, statelessly. Covers seven of the eight variants; the
/// `SessionStart` does not come from a line of its own and comes from the [`Translator`].
pub fn translate_line(line: &str) -> Translation {
    match serde_json::from_str::<Value>(line) {
        Ok(value) => translate_value(&value),
        Err(_) => Translation::Malformed,
    }
}

/// Translator for one file: applies [`translate_line`], counts what it does not
/// translate and emits the `SessionStart` exactly once, from the first recognized line.
#[derive(Debug, Default)]
pub struct Translator {
    session_started: bool,
    pub unrecognized: u64,
    pub malformed: u64,
}

impl Translator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the line's events (empty if not recognized).
    pub fn feed(&mut self, line: &str) -> Vec<Event> {
        let value = match serde_json::from_str::<Value>(line) {
            Ok(value) => value,
            Err(_) => {
                self.malformed += 1;
                return Vec::new();
            }
        };
        match translate_value(&value) {
            Translation::Recognized(event) => {
                let mut events = Vec::with_capacity(2);
                if !self.session_started {
                    if let Some(start) = session_start(&value) {
                        events.push(start);
                        self.session_started = true;
                    }
                }
                events.push(event);
                events
            }
            Translation::UnknownType => {
                self.unrecognized += 1;
                Vec::new()
            }
            Translation::Malformed => {
                self.malformed += 1;
                Vec::new()
            }
        }
    }
}

fn translate_value(value: &Value) -> Translation {
    let Some(kind) = value.get("type").and_then(Value::as_str) else {
        return Translation::Malformed;
    };
    match kind {
        "user" => translate_user(value),
        "assistant" => translate_assistant(value),
        "system" => translate_system(value),
        "agent-color" => translate_color(value),
        _ => Translation::UnknownType,
    }
}

/// `agent-color` line (the `/color` choice). Without a textual `agentColor` or
/// `sessionId` it stays counted as unrecognized, as before we knew about it.
fn translate_color(value: &Value) -> Translation {
    match (
        optional_text(value, "sessionId"),
        value.get("agentColor").and_then(Value::as_str),
    ) {
        (Some(session), Some(name)) => Translation::Recognized(Event::SessionColor {
            session: SessionId::new(session),
            color: SessionColor::from_name(name),
        }),
        _ => Translation::UnknownType,
    }
}

/// Instant of the line. Requires a timezone (RFC 3339): a timestamp without a
/// timezone is a malformed line, never a value compared by mistake (finding 4).
fn timestamp_of(value: &Value) -> Option<DateTime<Utc>> {
    let text = value.get("timestamp")?.as_str()?;
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

fn optional_text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn session_start(value: &Value) -> Option<Event> {
    Some(Event::SessionStart {
        timestamp: timestamp_of(value)?,
        session: SessionId::new(value.get("sessionId")?.as_str()?),
        directory: optional_text(value, "cwd"),
        git_branch: optional_text(value, "gitBranch"),
        version: optional_text(value, "version"),
        platform: Some(SessionPlatform::ClaudeCode),
    })
}

/// Joins the text of a `content` that is a string or a list of `text` blocks.
fn content_text(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(blocks) => {
            let parts: Vec<&str> = blocks
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        }
        _ => None,
    }
}

fn translate_user(value: &Value) -> Translation {
    // System reminder, not a user prompt.
    if value.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return Translation::UnknownType;
    }
    let (Some(timestamp), Some(content)) = (
        timestamp_of(value),
        value.get("message").and_then(|m| m.get("content")),
    ) else {
        return Translation::Malformed;
    };
    if let Value::String(text) = content {
        return Translation::Recognized(Event::UserPrompt {
            timestamp,
            summary: summarize(text),
        });
    }
    let Some(blocks) = content.as_array() else {
        return Translation::Malformed;
    };
    let result = blocks
        .iter()
        .find(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"));
    if let Some(block) = result {
        let Some(id) = block.get("tool_use_id").and_then(Value::as_str) else {
            return Translation::Malformed;
        };
        let tool_use = ToolUseId::new(id);
        // A synchronous agent returns the result with `agentId` and a completed status.
        let agent_completed = value.get("toolUseResult").is_some_and(|r| {
            r.get("agentId").is_some()
                && r.get("status").and_then(Value::as_str) == Some("completed")
        });
        if agent_completed {
            return Translation::Recognized(Event::SubagentEnd {
                timestamp,
                tool_use,
            });
        }
        let body = block
            .get("content")
            .and_then(content_text)
            .unwrap_or_default();
        return Translation::Recognized(Event::ToolResult {
            timestamp,
            tool_use,
            summary: summarize(&body),
        });
    }
    match content_text(content) {
        Some(text) => Translation::Recognized(Event::UserPrompt {
            timestamp,
            summary: summarize(&text),
        }),
        None => Translation::UnknownType,
    }
}

fn translate_assistant(value: &Value) -> Translation {
    let (Some(timestamp), Some(message)) = (timestamp_of(value), value.get("message")) else {
        return Translation::Malformed;
    };
    let Some(blocks) = message.get("content").and_then(Value::as_array) else {
        return Translation::Malformed;
    };
    // Each line records one block; if there is a tool use, it defines the event.
    let use_block = blocks
        .iter()
        .find(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"));
    if let Some(block) = use_block {
        let (Some(id), Some(name)) = (
            block.get("id").and_then(Value::as_str),
            block.get("name").and_then(Value::as_str),
        ) else {
            return Translation::Malformed;
        };
        let tool_use = ToolUseId::new(id);
        let message_id = message_id(message);
        let usage = message.get("usage").and_then(tokens);
        if name == "Agent" {
            let input = block.get("input");
            let field = |key: &str| input.and_then(|e| optional_text(e, key));
            return Translation::Recognized(Event::SubagentStart {
                timestamp,
                tool_use,
                kind: field("subagent_type"),
                description: field("description"),
                model: field("model"),
                message: message_id,
                tokens: usage,
            });
        }
        return Translation::Recognized(Event::ToolUseStart {
            timestamp,
            tool_use,
            name: name.to_owned(),
            argument: block.get("input").and_then(tool_argument),
            message: message_id,
            tokens: usage,
        });
    }
    // The turn's effort takes precedence over the session's effort.
    let effort = optional_text(value, "perTurnEffort").or_else(|| optional_text(value, "effort"));
    Translation::Recognized(Event::AssistantTurn {
        timestamp,
        model: optional_text(message, "model").or_else(|| optional_text(value, "requestedModel")),
        effort,
        advisor: optional_text(value, "advisorModel"),
        message: message_id(message),
        tokens: message.get("usage").and_then(tokens),
    })
}

/// Input fields that best say "what the tool does", in order.
const ARGUMENT_FIELDS: [&str; 8] = [
    "command",
    "file_path",
    "path",
    "pattern",
    "url",
    "query",
    "description",
    "prompt",
];

/// One-line preview of the main argument: the first known field that is text,
/// summarized (the full body never goes past here, finding 9).
fn tool_argument(input: &Value) -> Option<String> {
    ARGUMENT_FIELDS
        .iter()
        .find_map(|c| input.get(*c).and_then(Value::as_str))
        .map(summarize)
        .filter(|r| !r.is_empty())
}

fn message_id(message: &Value) -> Option<MessageId> {
    optional_text(message, "id").map(MessageId::new)
}

/// Input and output are mandatory; the cache counters, when absent, mean there
/// was no cache use in that turn.
fn tokens(usage: &Value) -> Option<Tokens> {
    let counter = |key: &str| usage.get(key).and_then(Value::as_u64);
    Some(Tokens {
        input: counter("input_tokens")?,
        output: counter("output_tokens")?,
        cache_read: counter("cache_read_input_tokens").unwrap_or(0),
        cache_creation: counter("cache_creation_input_tokens").unwrap_or(0),
    })
}

/// The only `system` line translated is the turn duration one, which marks the
/// end of the turn; the others are ignored and counted.
fn translate_system(value: &Value) -> Translation {
    if value.get("subtype").and_then(Value::as_str) != Some("turn_duration") {
        return Translation::UnknownType;
    }
    match timestamp_of(value) {
        Some(timestamp) => Translation::Recognized(Event::TurnEnd { timestamp }),
        None => Translation::Malformed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    fn t(s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 18, 0, s)
            .single()
            .expect("valid date")
    }

    fn ts(s: u32) -> String {
        format!("2026-11-20T18:00:{s:02}Z")
    }

    #[test]
    fn table_one_case_per_vocabulary_type() {
        let cases: Vec<(&str, Value, Event)> = vec![
            (
                "user prompt",
                json!({"type":"user","timestamp":ts(1),"message":{"role":"user","content":"do x"}}),
                Event::UserPrompt {
                    timestamp: t(1),
                    summary: "do x".into(),
                },
            ),
            (
                "assistant turn",
                json!({"type":"assistant","timestamp":ts(2),"effort":"high","perTurnEffort":"medium",
                  "advisorModel":"adv","message":{"model":"m","content":[{"type":"text","text":"hi"}],
                  "usage":{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}}}),
                Event::AssistantTurn {
                    timestamp: t(2),
                    model: Some("m".into()),
                    effort: Some("medium".into()),
                    advisor: Some("adv".into()),
                    message: None,
                    tokens: Some(Tokens {
                        input: 1,
                        output: 2,
                        cache_read: 3,
                        cache_creation: 4,
                    }),
                },
            ),
            (
                "tool use start",
                json!({"type":"assistant","timestamp":ts(3),"message":{"content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{}}]}}),
                Event::ToolUseStart {
                    timestamp: t(3),
                    tool_use: ToolUseId::new("toolu_1"),
                    name: "Bash".into(),
                    argument: None,
                    message: None,
                    tokens: None,
                },
            ),
            (
                "tool result",
                json!({"type":"user","timestamp":ts(4),"message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"output\nwith lines"}]}}),
                Event::ToolResult {
                    timestamp: t(4),
                    tool_use: ToolUseId::new("toolu_1"),
                    summary: "output with lines".into(),
                },
            ),
            (
                "sub-agent start",
                json!({"type":"assistant","timestamp":ts(5),"message":{"content":[{"type":"tool_use","id":"toolu_2","name":"Agent",
                  "input":{"subagent_type":"executor","description":"task"}}]}}),
                Event::SubagentStart {
                    timestamp: t(5),
                    tool_use: ToolUseId::new("toolu_2"),
                    kind: Some("executor".into()),
                    description: Some("task".into()),
                    model: None,
                    message: None,
                    tokens: None,
                },
            ),
            (
                "sub-agent end",
                json!({"type":"user","timestamp":ts(6),"toolUseResult":{"agentId":"a1","status":"completed"},
                  "message":{"content":[{"type":"tool_result","tool_use_id":"toolu_2","content":"done"}]}}),
                Event::SubagentEnd {
                    timestamp: t(6),
                    tool_use: ToolUseId::new("toolu_2"),
                },
            ),
            (
                "turn end",
                json!({"type":"system","subtype":"turn_duration","timestamp":ts(7),"durationMs":10}),
                Event::TurnEnd { timestamp: t(7) },
            ),
        ];
        for (name, line, expected) in cases {
            assert_eq!(
                translate_line(&line.to_string()),
                Translation::Recognized(expected),
                "{name}"
            );
        }
    }

    #[test]
    fn session_start_comes_out_once_from_the_first_recognized_line() {
        let mut translator = Translator::new();
        let line =
            json!({"type":"user","timestamp":ts(1),"sessionId":"s1","cwd":"/x","gitBranch":"main",
            "message":{"content":"hi"}})
            .to_string();
        let events = translator.feed(&line);
        assert_eq!(
            events[0],
            Event::SessionStart {
                timestamp: t(1),
                session: SessionId::new("s1"),
                directory: Some("/x".into()),
                git_branch: Some("main".into()),
                version: None,
                platform: Some(SessionPlatform::ClaudeCode),
            }
        );
        assert_eq!(events.len(), 2);
        assert_eq!(translator.feed(&line).len(), 1);
    }

    #[test]
    fn turn_without_effort_nor_advisor_nor_usage() {
        let line = json!({"type":"assistant","timestamp":ts(1),"message":{"content":[{"type":"text","text":"x"}]}});
        assert_eq!(
            translate_line(&line.to_string()),
            Translation::Recognized(Event::AssistantTurn {
                timestamp: t(1),
                model: None,
                effort: None,
                advisor: None,
                message: None,
                tokens: None
            })
        );
    }

    #[test]
    fn bad_inputs_are_neither_error_nor_panic() {
        let no_timezone =
            json!({"type":"user","timestamp":"2026-11-20T18:00:01","message":{"content":"x"}});
        let cases = [
            ("{\"type\": \"user\", \"mess", Translation::Malformed),
            ("", Translation::Malformed),
            ("[1,2]", Translation::Malformed),
            ("{\"no\":\"type\"}", Translation::Malformed),
            ("{\"type\":\"user\"}", Translation::Malformed),
            (
                "{\"type\":\"assistant\",\"timestamp\":\"2026-11-20T18:00:01Z\"}",
                Translation::Malformed,
            ),
            (&no_timezone.to_string(), Translation::Malformed),
            ("{\"type\":\"new-thing\"}", Translation::UnknownType),
            (
                "{\"type\":\"mode\",\"mode\":\"normal\"}",
                Translation::UnknownType,
            ),
            (
                "{\"type\":\"system\",\"subtype\":\"other\",\"timestamp\":\"2026-11-20T18:00:01Z\"}",
                Translation::UnknownType,
            ),
        ];
        for (line, expected) in cases {
            assert_eq!(translate_line(line), expected, "{line}");
        }
    }

    #[test]
    fn meta_line_does_not_become_prompt() {
        let line =
            json!({"type":"user","isMeta":true,"timestamp":ts(1),"message":{"content":"reminder"}});
        assert_eq!(translate_line(&line.to_string()), Translation::UnknownType);
    }

    #[test]
    fn prompt_and_result_enter_as_a_one_line_summary() {
        let body = "x".repeat(5_000);
        let line = json!({"type":"user","timestamp":ts(1),"message":{"content":body}}).to_string();
        let Translation::Recognized(Event::UserPrompt { summary, .. }) = translate_line(&line)
        else {
            panic!("expected prompt");
        };
        assert!(!summary.contains('\n'));
        assert!(summary.chars().count() < 200);
        assert!(summary.contains("omitted"));
        assert!(!line.is_empty() && !summary.contains(&body));
        let line = json!({"type":"user","timestamp":ts(1),"message":{"content":[
            {"type":"tool_result","tool_use_id":"t","content":body}]}})
        .to_string();
        let Translation::Recognized(Event::ToolResult { summary, .. }) = translate_line(&line)
        else {
            panic!("expected result");
        };
        assert!(summary.contains("4920 characters omitted"));
    }

    const PINK_COLOR: &str = r#"{"type":"agent-color","agentColor":"pink","sessionId":"1b15e702-1485-4833-866a-9709e963e939"}"#;

    #[test]
    fn agent_color_is_recognized() {
        assert_eq!(
            translate_line(PINK_COLOR),
            Translation::Recognized(Event::SessionColor {
                session: SessionId::new("1b15e702-1485-4833-866a-9709e963e939"),
                color: SessionColor::Pink,
            })
        );
        let unknown = r#"{"type":"agent-color","agentColor":"chartreuse","sessionId":"s"}"#;
        assert_eq!(
            translate_line(unknown),
            Translation::Recognized(Event::SessionColor {
                session: SessionId::new("s"),
                color: SessionColor::Unknown("chartreuse".into()),
            })
        );
    }

    #[test]
    fn agent_color_stops_counting_as_unrecognized() {
        let input = [
            PINK_COLOR,
            PINK_COLOR,
            r#"{"type":"new-thing"}"#,
            PINK_COLOR,
            r#"{"type":"mode","mode":"normal"}"#,
        ]
        .join("\n");
        let mut translator = Translator::new();
        let mut events = 0;
        for line in input.lines() {
            events += translator.feed(line).len();
        }
        // Before the change: 5 unrecognized and no events. Now: only the 2.
        assert_eq!(translator.unrecognized, 2);
        assert_eq!(translator.malformed, 0);
        assert_eq!(events, 3);
    }

    #[test]
    fn malformed_agent_color_stays_unrecognized_without_panic() {
        let cases = [
            r#"{"type":"agent-color","sessionId":"s"}"#,
            r#"{"type":"agent-color","agentColor":"pink"}"#,
            r#"{"type":"agent-color","agentColor":7,"sessionId":"s"}"#,
            r#"{"type":"agent-color","agentColor":"pink","sessionId":null}"#,
            r#"{"type":"agent-color","agentColor":null,"sessionId":"s"}"#,
            r#"{"type":"agent-color"}"#,
        ];
        for line in cases {
            assert_eq!(translate_line(line), Translation::UnknownType, "{line}");
            let mut t = Translator::new();
            assert!(t.feed(line).is_empty());
            assert_eq!((t.unrecognized, t.malformed), (1, 0), "{line}");
        }
    }
}
