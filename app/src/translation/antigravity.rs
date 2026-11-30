//! Anti-corruption layer for Antigravity CLI (`agy`) transcripts (`transcript.jsonl`).
//!
//! Translates Antigravity's internal step-based JSONL format into the pure
//! `domain::Event` vocabulary, plus lightweight subagent/turn signals for
//! `app`-side node tracking. Unknown line types and malformed lines are never
//! errors: they are counted and skipped.

use crate::summary::summarize;
use crate::translation::Translation;
use chrono::{DateTime, Utc};
use domain::{AgentId, Event, MessageId, SessionId, SessionPlatform, Tokens, ToolUseId};
use serde_json::Value;

/// Session-level context known from discovery (Antigravity transcript lines do
/// not embed `sessionId` or `cwd` on every line).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AntigravityContext {
    pub session: Option<SessionId>,
    pub directory: Option<String>,
    pub is_subagent: bool,
}

/// Side-channel signals observed in an Antigravity transcript, consumed by
/// `app`'s subagent tracker without leaking Antigravity format details into `domain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AntigravitySignal {
    InvokeSubagent {
        tool_use: ToolUseId,
        timestamp: DateTime<Utc>,
        kind: Option<String>,
        description: Option<String>,
        model: Option<String>,
    },
    SubagentCreated {
        child_id: AgentId,
        timestamp: DateTime<Utc>,
    },
    SubagentsKilled {
        child_ids: Vec<AgentId>,
    },
    SubagentsKilledAll,
    TurnOpened,
    TurnClosed,
    BackgroundTaskStarted(String),
    BackgroundTaskFinished(String),
    Cancelled,
    ModelObserved(String),
}

/// Output of feeding one Antigravity transcript line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AntigravityLineOutput {
    pub events: Vec<Event>,
    pub signals: Vec<AntigravitySignal>,
}

use std::collections::HashSet;

/// Stateful per-file translator for Antigravity `transcript.jsonl`.
#[derive(Debug, Default)]
pub struct AntigravityTranslator {
    context: AntigravityContext,
    session_started: bool,
    last_model: Option<String>,
    open_tasks: HashSet<String>,
    pub unrecognized: u64,
    pub malformed: u64,
}

impl AntigravityTranslator {
    pub fn new(context: AntigravityContext) -> Self {
        Self {
            context,
            session_started: false,
            last_model: None,
            open_tasks: HashSet::new(),
            unrecognized: 0,
            malformed: 0,
        }
    }

    pub(crate) fn context_clone(&self) -> AntigravityContext {
        self.context.clone()
    }

    /// Feeds one raw JSONL line and returns translated domain events + signals.
    pub fn feed(&mut self, line: &str) -> AntigravityLineOutput {
        let value = match serde_json::from_str::<Value>(line) {
            Ok(v) if v.is_object() => v,
            _ => {
                self.malformed += 1;
                return AntigravityLineOutput::default();
            }
        };
        let Some(kind) = value.get("type").and_then(Value::as_str) else {
            self.malformed += 1;
            return AntigravityLineOutput::default();
        };
        let mut out = AntigravityLineOutput::default();
        let recognized = match kind {
            "USER_INPUT" => self.translate_user_input(&value, &mut out),
            "PLANNER_RESPONSE" => self.translate_planner_response(&value, &mut out),
            "GENERIC" => self.translate_generic(&value, &mut out),
            "SYSTEM_MESSAGE" => self.translate_system_message(&value, &mut out),
            _ => {
                self.unrecognized += 1;
                return out;
            }
        };
        match recognized {
            LineStatus::Recognized(ts) => {
                if !self.session_started {
                    if let Some(session) = self.context.session.clone() {
                        out.events.insert(
                            0,
                            Event::SessionStart {
                                timestamp: ts,
                                session,
                                directory: self.context.directory.clone(),
                                git_branch: None,
                                version: None,
                                platform: Some(SessionPlatform::Antigravity),
                            },
                        );
                        self.session_started = true;
                    }
                }
            }
            LineStatus::UnknownType => {
                self.unrecognized += 1;
            }
            LineStatus::Malformed => {
                self.malformed += 1;
            }
        }
        out
    }

    fn translate_user_input(
        &mut self,
        value: &Value,
        out: &mut AntigravityLineOutput,
    ) -> LineStatus {
        let Some(timestamp) = timestamp_of(value) else {
            return LineStatus::Malformed;
        };
        let Some(content) = value.get("content").and_then(Value::as_str) else {
            return LineStatus::Malformed;
        };
        let prompt = extract_user_request(content);
        out.events.push(Event::UserPrompt {
            timestamp,
            summary: summarize(prompt),
        });
        out.signals.push(AntigravitySignal::TurnOpened);
        LineStatus::Recognized(timestamp)
    }

    fn translate_planner_response(
        &mut self,
        value: &Value,
        out: &mut AntigravityLineOutput,
    ) -> LineStatus {
        let Some(timestamp) = timestamp_of(value) else {
            return LineStatus::Malformed;
        };
        let step_index = value.get("step_index").and_then(Value::as_u64);
        let message = step_index.map(|i| MessageId::new(format!("step-{i}")));
        let status = value.get("status").and_then(Value::as_str);
        let model = optional_non_empty(value, "model");
        if let Some(m) = &model {
            out.signals
                .push(AntigravitySignal::ModelObserved(m.clone()));
        }
        let effort = optional_non_empty(value, "effort")
            .or_else(|| model.as_deref().and_then(extract_effort_from_model));
        let tokens = extract_tokens(value);
        let tool_calls = value
            .get("tool_calls")
            .and_then(Value::as_array)
            .filter(|calls| !calls.is_empty());

        if let Some(calls) = tool_calls {
            out.signals.push(AntigravitySignal::TurnOpened);
            // Announce model on first sight or model switch so the root box never
            // stays "unknown" during tool-calling turns. Shared `message` ensures
            // tokens are counted once.
            if model.is_some() && model != self.last_model {
                self.last_model = model.clone();
                out.events.push(Event::AssistantTurn {
                    timestamp,
                    model: model.clone(),
                    effort: effort.clone(),
                    advisor: None,
                    message: message.clone(),
                    tokens,
                });
            }
            let step_num = step_index.unwrap_or(0);
            let mut emitted_call = false;
            for (idx, call) in calls.iter().enumerate() {
                let Some(name) = call.get("name").and_then(Value::as_str) else {
                    continue;
                };
                emitted_call = true;
                let tool_use = ToolUseId::new(format!("step-{step_num}-call-{idx}"));
                let args = call.get("args");
                if name == "invoke_subagent" {
                    let kind = args.and_then(|a| arg_string(a, "TypeName"));
                    let description = args.and_then(|a| arg_string(a, "Role"));
                    let req_model = args
                        .and_then(|a| arg_string(a, "Model"))
                        .filter(|m| !m.eq_ignore_ascii_case("inherit"));
                    out.signals.push(AntigravitySignal::InvokeSubagent {
                        tool_use: tool_use.clone(),
                        timestamp,
                        kind: kind.clone(),
                        description: description.clone(),
                        model: req_model.clone(),
                    });
                    out.events.push(Event::SubagentStart {
                        timestamp,
                        tool_use,
                        kind,
                        description,
                        model: req_model,
                        message: message.clone(),
                        tokens,
                    });
                } else {
                    if name == "manage_subagents" {
                        if let Some(a) = args {
                            match arg_string(a, "Action").as_deref() {
                                Some("kill") => {
                                    let child_ids = extract_killed_ids(a);
                                    if !child_ids.is_empty() {
                                        out.signals
                                            .push(AntigravitySignal::SubagentsKilled { child_ids });
                                    }
                                }
                                Some("kill_all") => {
                                    out.signals.push(AntigravitySignal::SubagentsKilledAll);
                                }
                                _ => {}
                            }
                        }
                    }
                    out.events.push(Event::ToolUseStart {
                        timestamp,
                        tool_use,
                        name: name.to_owned(),
                        argument: args.and_then(tool_argument),
                        message: message.clone(),
                        tokens,
                    });
                }
            }
            if !emitted_call {
                return LineStatus::Malformed;
            }
            return LineStatus::Recognized(timestamp);
        }

        if model.is_some() {
            self.last_model = model.clone();
        }
        out.events.push(Event::AssistantTurn {
            timestamp,
            model,
            effort,
            advisor: None,
            message,
            tokens,
        });
        match status {
            Some("DONE") => {
                // Only close the turn when no background task is still running.
                if self.open_tasks.is_empty() {
                    out.events.push(Event::TurnEnd { timestamp });
                    out.signals.push(AntigravitySignal::TurnClosed);
                } else {
                    out.signals.push(AntigravitySignal::TurnOpened);
                }
            }
            Some("CANCELLED") => {
                self.open_tasks.clear();
                out.events.push(Event::TurnEnd { timestamp });
                out.signals.push(AntigravitySignal::Cancelled);
            }
            _ => {
                out.signals.push(AntigravitySignal::TurnOpened);
            }
        }
        LineStatus::Recognized(timestamp)
    }

    fn translate_generic(&mut self, value: &Value, out: &mut AntigravityLineOutput) -> LineStatus {
        let Some(timestamp) = timestamp_of(value) else {
            return LineStatus::Malformed;
        };
        let status = value.get("status").and_then(Value::as_str);
        let content = value.get("content").and_then(Value::as_str).unwrap_or("");
        let error = value
            .get("error")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty());

        if let Some(child_id) = extract_created_subagent_id(content) {
            out.signals.push(AntigravitySignal::SubagentCreated {
                child_id: AgentId::new(child_id),
                timestamp,
            });
        }
        if status == Some("RUNNING") {
            if let Some(task_id) = extract_background_task_id(content) {
                self.open_tasks.insert(task_id.clone());
                out.signals
                    .push(AntigravitySignal::BackgroundTaskStarted(task_id));
            }
        }
        if status == Some("CANCELLED") {
            out.signals.push(AntigravitySignal::Cancelled);
        }

        let summary_source = if status == Some("ERROR") {
            error.unwrap_or_else(|| strip_generic_timestamps(content))
        } else {
            let cleaned = strip_generic_timestamps(content);
            if cleaned.trim().is_empty() && status == Some("RUNNING") {
                "running in background"
            } else {
                cleaned
            }
        };
        let step_num = value.get("step_index").and_then(Value::as_u64).unwrap_or(0);
        out.events.push(Event::ToolResult {
            timestamp,
            tool_use: ToolUseId::new(format!("step-{step_num}")),
            summary: summarize(summary_source),
        });
        LineStatus::Recognized(timestamp)
    }

    fn translate_system_message(
        &mut self,
        value: &Value,
        out: &mut AntigravityLineOutput,
    ) -> LineStatus {
        let Some(timestamp) = timestamp_of(value) else {
            return LineStatus::Malformed;
        };
        let content = value.get("content").and_then(Value::as_str).unwrap_or("");
        if let Some(sender) = extract_sender_id(content) {
            if sender.contains("/task-") {
                self.open_tasks.remove(&sender);
                out.signals
                    .push(AntigravitySignal::BackgroundTaskFinished(sender));
            }
        }
        if self.context.is_subagent {
            // In a subagent transcript, SYSTEM_MESSAGE is the initial task or a
            // follow-up message that resumes the subagent.
            out.signals.push(AntigravitySignal::TurnOpened);
            out.events.push(Event::UserPrompt {
                timestamp,
                summary: summarize(strip_system_message_wrapper(content)),
            });
            return LineStatus::Recognized(timestamp);
        }
        if content.contains("sender=") {
            let step_num = value.get("step_index").and_then(Value::as_u64).unwrap_or(0);
            out.events.push(Event::ToolResult {
                timestamp,
                tool_use: ToolUseId::new(format!("step-{step_num}")),
                summary: summarize(strip_system_message_wrapper(content)),
            });
            return LineStatus::Recognized(timestamp);
        }
        LineStatus::UnknownType
    }
}

/// Stateless helper mirroring `translation::translate_line` for a single Antigravity line
/// (returns the first translated event, if any).
pub fn translate_line(line: &str) -> Translation {
    let mut t = AntigravityTranslator::new(AntigravityContext::default());
    let out = t.feed(line);
    if let Some(event) = out.events.into_iter().next() {
        Translation::Recognized(event)
    } else if t.malformed > 0 {
        Translation::Malformed
    } else {
        Translation::UnknownType
    }
}

enum LineStatus {
    Recognized(DateTime<Utc>),
    UnknownType,
    Malformed,
}

fn timestamp_of(value: &Value) -> Option<DateTime<Utc>> {
    let text = value.get("created_at")?.as_str()?;
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

fn optional_non_empty(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Antigravity encodes reasoning effort as a trailing suffix on the model ID
/// (e.g. `gemini-4-neon-high` -> `high`). Returns `None` when the model ID has
/// no explicit effort suffix, never inventing a value.
pub fn extract_effort_from_model(model: &str) -> Option<String> {
    let lower = model.to_ascii_lowercase();
    for level in ["xhigh", "high", "medium", "low", "max"] {
        if lower.ends_with(&format!("-{level}")) {
            return Some(level.to_owned());
        }
    }
    None
}

fn extract_tokens(value: &Value) -> Option<Tokens> {
    let input = value.get("input_tokens")?.as_u64()?;
    let output = value.get("output_tokens")?.as_u64()?;
    let cache_read = value
        .get("cache_read_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(Tokens {
        input,
        output,
        cache_read,
        cache_creation: 0,
    })
}

/// Antigravity encodes string values in `tool_calls[].args` as JSON strings
/// (e.g. `"\"/path/to/file\""`). Unwrap one layer of JSON string encoding if present.
pub fn unwrap_json_string(raw: &str) -> String {
    serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_owned())
}

fn arg_string(args: &Value, key: &str) -> Option<String> {
    let raw = args.get(key)?.as_str()?;
    let unwrapped = unwrap_json_string(raw);
    let trimmed = unwrapped.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

const ARGUMENT_FIELDS: [&str; 12] = [
    "toolSummary",
    "CommandLine",
    "Path",
    "TargetFile",
    "query",
    "Query",
    "Role",
    "Description",
    "Prompt",
    "Action",
    "Message",
    "Url",
];

fn tool_argument(args: &Value) -> Option<String> {
    ARGUMENT_FIELDS
        .iter()
        .find_map(|field| arg_string(args, field))
        .map(|s| summarize(&s))
        .filter(|s| !s.is_empty())
}

/// Extracts the inner `<USER_REQUEST>...</USER_REQUEST>` body when present.
pub fn extract_user_request(content: &str) -> &str {
    const OPEN: &str = "<USER_REQUEST>";
    const CLOSE: &str = "</USER_REQUEST>";
    if let Some(start) = content.find(OPEN) {
        let after = &content[start + OPEN.len()..];
        if let Some(end) = after.find(CLOSE) {
            return after[..end].trim();
        }
        return after.trim();
    }
    content.trim()
}

/// Strips leading `Created At:` / `Completed At:` boilerplate lines from `GENERIC` outputs.
fn strip_generic_timestamps(content: &str) -> &str {
    let mut rest = content;
    loop {
        let trimmed = rest.trim_start_matches(['\n', '\r']);
        if trimmed.starts_with("Created At:") || trimmed.starts_with("Completed At:") {
            match trimmed.find('\n') {
                Some(nl) => rest = &trimmed[nl + 1..],
                None => return "",
            }
        } else {
            return trimmed;
        }
    }
}

fn strip_system_message_wrapper(content: &str) -> &str {
    const OPEN: &str = "<SYSTEM_MESSAGE>";
    const CLOSE: &str = "</SYSTEM_MESSAGE>";
    if let Some(start) = content.find(OPEN) {
        let after = &content[start + OPEN.len()..];
        if let Some(end) = after.find(CLOSE) {
            let inner = after[..end].trim();
            if !inner.is_empty() {
                return inner;
            }
        }
        // Fallback: if `<SYSTEM_MESSAGE>` appeared inside prose before the actual message line
        if let Some(msg) = content.find("[Message]") {
            return content[msg..].trim();
        }
    }
    content.trim()
}

/// Extracts the task ID from `GENERIC RUNNING` lines such as
/// `"Tool is running as a background task with task id: <conv>/task-4"`.
fn extract_background_task_id(content: &str) -> Option<String> {
    const MARKER: &str = "with task id:";
    let pos = content.find(MARKER)?;
    let rest = content[pos + MARKER.len()..].trim_start();
    let id = rest
        .split_whitespace()
        .next()?
        .trim_matches(['"', '\'', '.', ',']);
    (!id.is_empty()).then(|| id.to_owned())
}

/// Extracts `sender=<id>` from `<SYSTEM_MESSAGE>` notifications.
fn extract_sender_id(content: &str) -> Option<String> {
    const MARKER: &str = "sender=";
    let pos = content.find(MARKER)?;
    let rest = &content[pos + MARKER.len()..];
    let id = rest.split_whitespace().next()?.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

/// Validates a conversation/agent identifier: non-empty, no path separators or traversal.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != ".."
}

/// Extracts `conversationId` from a `GENERIC` output containing
/// `"Created the following subagent:\n{ ... }"`.
pub fn extract_created_subagent_id(content: &str) -> Option<String> {
    const MARKER: &str = "Created the following subagent:";
    let pos = content.find(MARKER)?;
    let after = &content[pos + MARKER.len()..];
    let brace_start = after.find('{')?;
    let json_slice = &after[brace_start..];
    // Find matching closing brace while respecting quoted strings.
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut end_idx = None;
    for (i, ch) in json_slice.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end_idx = Some(i + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let obj_str = &json_slice[..end_idx?];
    let parsed: Value = serde_json::from_str(obj_str).ok()?;
    let id = parsed.get("conversationId")?.as_str()?.trim();
    is_valid_id(id).then(|| id.to_owned())
}

fn extract_killed_ids(args: &Value) -> Vec<AgentId> {
    let Some(raw) = args.get("ConversationIds") else {
        return Vec::new();
    };
    let parsed_array: Option<Vec<Value>> = match raw {
        Value::Array(arr) => Some(arr.clone()),
        Value::String(s) => serde_json::from_str::<Vec<Value>>(s).ok(),
        _ => None,
    };
    parsed_array
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(str::trim).map(str::to_owned))
        .filter(|id| is_valid_id(id))
        .map(AgentId::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    fn t(s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 30, 8, 53, s)
            .single()
            .expect("valid date")
    }

    fn ts(s: u32) -> String {
        format!("2026-11-30T08:53:{s:02}Z")
    }

    fn ctx(is_subagent: bool) -> AntigravityContext {
        AntigravityContext {
            session: Some(SessionId::new("conv-1")),
            directory: Some("/Users/dev/proj".into()),
            is_subagent,
        }
    }

    #[test]
    fn user_input_emits_session_start_once_and_extracts_user_request() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let line = json!({
            "step_index": 0,
            "source": "USER_EXPLICIT",
            "type": "USER_INPUT",
            "status": "DONE",
            "created_at": ts(13),
            "content": "<USER_REQUEST>\nInspect the workspace\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nnow\n</ADDITIONAL_METADATA>"
        })
        .to_string();
        let out = tr.feed(&line);
        assert_eq!(out.events.len(), 2);
        assert_eq!(
            out.events[0],
            Event::SessionStart {
                timestamp: t(13),
                session: SessionId::new("conv-1"),
                directory: Some("/Users/dev/proj".into()),
                git_branch: None,
                version: None,
                platform: Some(SessionPlatform::Antigravity),
            }
        );
        assert_eq!(
            out.events[1],
            Event::UserPrompt {
                timestamp: t(13),
                summary: "Inspect the workspace".into(),
            }
        );
        assert_eq!(out.signals, vec![AntigravitySignal::TurnOpened]);
        // Feeding a second prompt does not emit SessionStart again.
        let out2 = tr.feed(&line);
        assert_eq!(out2.events.len(), 1);
    }

    #[test]
    fn planner_response_with_multiple_tool_calls_dedups_tokens_by_step_index() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let line = json!({
            "step_index": 1,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(14),
            "model": "gemini-4-neon-high",
            "input_tokens": 1000,
            "cache_read_tokens": 200,
            "output_tokens": 120,
            "tool_calls": [
                {"name": "read_file", "args": {"Path": "\"/Users/dev/Cargo.toml\""}},
                {"name": "run_command", "args": {"CommandLine": "\"git status\"", "toolSummary": "\"Check git\""}},
                {"name": "invoke_subagent", "args": {"TypeName": "\"research\"", "Role": "\"Auditor\"", "Model": "\"flash\""}}
            ]
        })
        .to_string();
        let out = tr.feed(&line);
        // SessionStart + AssistantTurn (announcing initial model) + 2 ToolUseStart + 1 SubagentStart
        assert_eq!(out.events.len(), 5);
        assert!(matches!(out.events[1], Event::AssistantTurn { .. }));
        assert!(matches!(
            &out.events[2],
            Event::ToolUseStart { name, argument: Some(arg), .. }
            if name == "read_file" && arg == "/Users/dev/Cargo.toml"
        ));
        assert!(matches!(
            &out.events[3],
            Event::ToolUseStart { name, argument: Some(arg), .. }
            if name == "run_command" && arg == "Check git"
        ));
        assert!(matches!(
            &out.events[4],
            Event::SubagentStart { kind: Some(k), description: Some(d), model: Some(m), .. }
            if k == "research" && d == "Auditor" && m == "flash"
        ));

        // Feed into SessionState: tokens must be counted ONCE across all 4 events!
        let mut state = domain::SessionState::default();
        for ev in &out.events {
            state.apply(&domain::Origin::Main, ev);
        }
        assert_eq!(
            state.tokens(),
            Tokens {
                input: 1000,
                output: 120,
                cache_read: 200,
                cache_creation: 0,
            }
        );
        assert_eq!(state.model(), Some("gemini-4-neon-high"));
        assert!(state.turn().open());
    }

    #[test]
    fn planner_response_without_tool_calls_closes_turn() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let line = json!({
            "step_index": 4,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(17),
            "model": "gemini-4-neon-high",
            "input_tokens": 500,
            "cache_read_tokens": 1100,
            "output_tokens": 80,
            "content": "All done."
        })
        .to_string();
        let out = tr.feed(&line);
        assert!(matches!(out.events.last(), Some(Event::TurnEnd { .. })));
        assert!(out.signals.contains(&AntigravitySignal::TurnClosed));
    }

    #[test]
    fn generic_extracts_subagent_creation_and_strips_timestamps_and_handles_errors() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let created_line = json!({
            "step_index": 7,
            "source": "MODEL",
            "type": "GENERIC",
            "status": "DONE",
            "created_at": ts(42),
            "content": "Created At: 2026-11-30T05:53:42-03:00\nCompleted At: 2026-11-30T05:53:42-03:00\nCreated the following subagent:\n{\n  \"conversationId\": \"22222222-2222-4222-8222-222222222222\"\n}"
        })
        .to_string();
        let out = tr.feed(&created_line);
        assert_eq!(
            out.signals,
            vec![AntigravitySignal::SubagentCreated {
                child_id: AgentId::new("22222222-2222-4222-8222-222222222222"),
                timestamp: t(42),
            }]
        );

        let err_line = json!({
            "step_index": 8,
            "source": "MODEL",
            "type": "GENERIC",
            "status": "ERROR",
            "created_at": ts(43),
            "content": "Created At: 2026-11-30T05:53:43-03:00",
            "error": "permission denied"
        })
        .to_string();
        let out_err = tr.feed(&err_line);
        assert!(matches!(
            &out_err.events[0],
            Event::ToolResult { summary, .. } if summary == "permission denied"
        ));
    }

    #[test]
    fn manage_subagents_kill_and_kill_all_emit_signals() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let kill_line = json!({
            "step_index": 4,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(50),
            "tool_calls": [{
                "name": "manage_subagents",
                "args": {
                    "Action": "\"kill\"",
                    "ConversationIds": "[\"cccccccc-cccc-4ccc-8ccc-cccccccccccc\"]"
                }
            }]
        })
        .to_string();
        let out = tr.feed(&kill_line);
        assert!(out.signals.contains(&AntigravitySignal::SubagentsKilled {
            child_ids: vec![AgentId::new("cccccccc-cccc-4ccc-8ccc-cccccccccccc")]
        }));

        let kill_all_line = json!({
            "step_index": 5,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(51),
            "tool_calls": [{
                "name": "manage_subagents",
                "args": {"Action": "\"kill_all\""}
            }]
        })
        .to_string();
        let out_all = tr.feed(&kill_all_line);
        assert!(
            out_all
                .signals
                .contains(&AntigravitySignal::SubagentsKilledAll)
        );
    }

    #[test]
    fn bad_inputs_and_unknown_types_are_counted_never_panic() {
        let mut tr = AntigravityTranslator::new(ctx(false));
        let cases = [
            ("{truncated", false),
            ("", false),
            ("[1,2]", false),
            ("{\"no\":\"type\"}", false),
            (
                "{\"type\":\"USER_INPUT\",\"created_at\":\"2026-11-30T08:53:13\",\"content\":\"no tz\"}",
                false,
            ),
            (
                "{\"type\":\"FUTURE_TYPE\",\"created_at\":\"2026-11-30T08:53:13Z\"}",
                true,
            ),
        ];
        for (line, is_unknown) in cases {
            let before = (tr.unrecognized, tr.malformed);
            let out = tr.feed(line);
            assert!(out.events.is_empty(), "{line}");
            if is_unknown {
                assert_eq!(
                    (tr.unrecognized, tr.malformed),
                    (before.0 + 1, before.1),
                    "{line}"
                );
            } else {
                assert_eq!(
                    (tr.unrecognized, tr.malformed),
                    (before.0, before.1 + 1),
                    "{line}"
                );
            }
        }
    }

    #[test]
    fn long_prompt_and_result_are_one_line_summaries() {
        let body = "a".repeat(5_000);
        let mut tr = AntigravityTranslator::new(ctx(false));
        let line = json!({
            "step_index": 0,
            "source": "USER_EXPLICIT",
            "type": "USER_INPUT",
            "status": "DONE",
            "created_at": ts(1),
            "content": format!("<USER_REQUEST>\n{body}\n</USER_REQUEST>")
        })
        .to_string();
        let out = tr.feed(&line);
        let Event::UserPrompt { summary, .. } = &out.events[1] else {
            panic!("expected UserPrompt");
        };
        assert!(!summary.contains('\n'));
        assert!(summary.contains("omitted"));
        assert!(!summary.contains(&body));
    }

    #[test]
    fn background_task_keeps_turn_open_until_task_wakeup_arrives() {
        let mut tr = AntigravityTranslator::new(ctx(true));
        let start = json!({
            "step_index": 4,
            "source": "MODEL",
            "type": "GENERIC",
            "status": "RUNNING",
            "created_at": ts(10),
            "content": "Created At: 2026-11-30T06:34:33-03:00\nTool is running as a background task with task id: conv-1/task-4\n"
        })
        .to_string();
        let out_start = tr.feed(&start);
        assert!(
            out_start
                .signals
                .contains(&AntigravitySignal::BackgroundTaskStarted(
                    "conv-1/task-4".into()
                ))
        );

        // Yielding with no tool_calls while task-4 is running must NOT emit TurnEnd/TurnClosed.
        let yield_line = json!({
            "step_index": 5,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(11),
            "model": "gemini-4-hydrogen-tiered-high",
            "content": "Waiting for timer."
        })
        .to_string();
        let out_yield = tr.feed(&yield_line);
        assert!(
            !out_yield
                .events
                .iter()
                .any(|e| matches!(e, Event::TurnEnd { .. }))
        );
        assert!(!out_yield.signals.contains(&AntigravitySignal::TurnClosed));

        // Wakeup message closes task-4.
        let wakeup = json!({
            "step_index": 6,
            "source": "SYSTEM",
            "type": "SYSTEM_MESSAGE",
            "status": "DONE",
            "created_at": ts(31),
            "content": "<SYSTEM_MESSAGE>\n[Message] timestamp=2026-11-30T09:34:53Z sender=conv-1/task-4 priority=MESSAGE_PRIORITY_HIGH content=step 2\n</SYSTEM_MESSAGE>"
        })
        .to_string();
        let out_wake = tr.feed(&wakeup);
        assert!(
            out_wake
                .signals
                .contains(&AntigravitySignal::BackgroundTaskFinished(
                    "conv-1/task-4".into()
                ))
        );

        // Now a final PLANNER_RESPONSE without tool_calls closes the turn.
        let done_line = json!({
            "step_index": 7,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts(32),
            "model": "gemini-4-hydrogen-tiered-high",
            "content": "All done."
        })
        .to_string();
        let out_done = tr.feed(&done_line);
        assert!(
            out_done
                .events
                .iter()
                .any(|e| matches!(e, Event::TurnEnd { .. }))
        );
        assert!(out_done.signals.contains(&AntigravitySignal::TurnClosed));
    }

    #[test]
    fn effort_is_extracted_from_known_model_suffixes_and_none_otherwise() {
        assert_eq!(
            extract_effort_from_model("gemini-4-neon-high").as_deref(),
            Some("high")
        );
        assert_eq!(
            extract_effort_from_model("gemini-4-neon-xhigh").as_deref(),
            Some("xhigh")
        );
        assert_eq!(
            extract_effort_from_model("gemini-4-hydrogen-tiered-medium").as_deref(),
            Some("medium")
        );
        assert_eq!(
            extract_effort_from_model("gemini-3-pro-low").as_deref(),
            Some("low")
        );
        assert_eq!(
            extract_effort_from_model("gemini-4-neon-max").as_deref(),
            Some("max")
        );
        assert_eq!(extract_effort_from_model("gemini-2.5-flash"), None);
        assert_eq!(extract_effort_from_model("gemini-2.5-pro"), None);
    }
}
