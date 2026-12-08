//! Discovery of the target session (6.1, 6.2, 6.3). Read-only.
//!
//! Supports both Claude Code (`~/.claude`) and Antigravity CLI (`~/.gemini/antigravity-cli`).
//! Roots are parameters so tests pass fixture trees without touching `$HOME`.

use crate::opencode::{is_sqlite_file, opencode_db_path, resolve_opencode};
use crate::translation::SourceKind;
use crate::translation::antigravity::is_valid_id;
use chrono::{DateTime, Utc};
use domain::SessionId;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Converts a working path into Claude Code's project directory name:
/// every non-alphanumeric (Unicode) character becomes `-`, one per character.
pub fn project_dir_name(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

/// Which source(s) discovery is allowed to inspect (`--source`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SourceChoice {
    #[default]
    Auto,
    Claude,
    Antigravity,
    OpenCode,
}

/// What the user asked for, in order of precedence.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub file: Option<PathBuf>,
    pub session: Option<String>,
    /// Working path of the project.
    pub project: Option<PathBuf>,
    pub current_dir: PathBuf,
}

/// Which precedence resolved the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precedence {
    ExplicitFile,
    SessionIdentifier,
    ProjectDirectory,
    CurrentDirectory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenSession {
    pub path: PathBuf,
    pub session: SessionId,
    pub precedence: Precedence,
    pub source: SourceKind,
    /// Workspace directory when known from discovery (Antigravity transcripts do
    /// not repeat `cwd` on every line).
    pub directory: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryError {
    /// Explicit target that does not exist: never falls back to another session.
    TargetNotFound {
        kind: &'static str,
        target: String,
        searched: PathBuf,
    },
    /// The target resolved, but there is no transcript in it.
    NoSession {
        searched: PathBuf,
    },
    /// It exists, but cannot be read.
    PermissionDenied {
        path: PathBuf,
    },
    Io {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetNotFound {
                kind,
                target,
                searched,
            } => write!(
                f,
                "invalid target: {kind} '{target}' does not exist (searched in {})",
                searched.display()
            ),
            Self::NoSession { searched } => write!(
                f,
                "no session to observe (searched in {})",
                searched.display()
            ),
            Self::PermissionDenied { path } => {
                write!(f, "no read permission on {}", path.display())
            }
            Self::Io { path, message } => {
                write!(f, "error reading {}: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for DiscoveryError {}

pub(crate) fn io_error(path: &Path, e: std::io::Error) -> DiscoveryError {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        DiscoveryError::PermissionDenied {
            path: path.to_path_buf(),
        }
    } else {
        DiscoveryError::Io {
            path: path.to_path_buf(),
            message: e.to_string(),
        }
    }
}

pub(crate) fn session_of_file(path: &Path) -> SessionId {
    SessionId::new(
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default(),
    )
}

/// Given `.../brain/<conv-id>/.system_generated/logs/transcript.jsonl`,
/// returns `Some((<root>, <conv-id>))`.
pub fn antigravity_parts_from_transcript(path: &Path) -> Option<(PathBuf, SessionId)> {
    let logs_dir = path.parent()?;
    if logs_dir.file_name().and_then(|n| n.to_str()) != Some("logs") {
        return None;
    }
    let sys_dir = logs_dir.parent()?;
    if sys_dir.file_name().and_then(|n| n.to_str()) != Some(".system_generated") {
        return None;
    }
    let conv_dir = sys_dir.parent()?;
    let id = conv_dir.file_name().and_then(|n| n.to_str())?;
    if !is_valid_id(id) {
        return None;
    }
    let brain_dir = conv_dir.parent()?;
    if brain_dir.file_name().and_then(|n| n.to_str()) != Some("brain") {
        return None;
    }
    let root = brain_dir.parent()?.to_path_buf();
    Some((root, SessionId::new(id)))
}

/// Detects whether a transcript file is OpenCode SQLite, Antigravity CLI, or
/// Claude Code format by inspecting its header/first line, falling back to path shape.
pub fn detect_format_of_file(path: &Path) -> SourceKind {
    if is_sqlite_file(path) {
        return SourceKind::OpenCode;
    }
    if let Ok(file) = File::open(path) {
        let reader = BufReader::new(file);
        for line in reader.lines().take(16).flatten() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if v.get("step_index").is_some() && v.get("created_at").is_some() {
                    return SourceKind::Antigravity;
                }
                if let Some(kind) = v.get("type").and_then(Value::as_str) {
                    if matches!(
                        kind,
                        "USER_INPUT" | "PLANNER_RESPONSE" | "GENERIC" | "SYSTEM_MESSAGE"
                    ) {
                        return SourceKind::Antigravity;
                    }
                    if matches!(
                        kind,
                        "user"
                            | "assistant"
                            | "system"
                            | "agent-color"
                            | "custom-title"
                            | "agent-name"
                            | "ai-title"
                    ) {
                        return SourceKind::Claude;
                    }
                }
                if v.get("timestamp").is_some() {
                    return SourceKind::Claude;
                }
            }
            break;
        }
    }
    if antigravity_parts_from_transcript(path).is_some() {
        SourceKind::Antigravity
    } else {
        SourceKind::Claude
    }
}

/// Resolves a Claude Code transcript under `root` (`~/.claude`).
pub fn resolve(root: &Path, request: &Request) -> Result<ChosenSession, DiscoveryError> {
    resolve_claude(root, request)
}

/// Resolves a session when an explicit `--root` directory was given.
/// In `Auto` mode, inspects whether `root` looks like Claude Code (`projects/`),
/// Antigravity CLI (`brain/` or `history.jsonl`), OpenCode (`opencode.db`), or any combination.
pub fn resolve_with_root(
    root: &Path,
    choice: SourceChoice,
    request: &Request,
) -> Result<ChosenSession, DiscoveryError> {
    match choice {
        SourceChoice::Claude => resolve_claude(root, request),
        SourceChoice::Antigravity => resolve_antigravity(root, request),
        SourceChoice::OpenCode => resolve_opencode(root, request),
        SourceChoice::Auto => {
            if request.file.is_some() {
                return resolve_explicit_file(request, SourceChoice::Auto, Some(root));
            }
            let has_claude = root.join("projects").is_dir();
            let has_agy = root.join("brain").is_dir() || root.join("history.jsonl").is_file();
            let has_opencode = opencode_db_path(root).is_file();
            if has_claude || has_agy || has_opencode {
                resolve_all(
                    has_claude.then_some(root),
                    has_agy.then_some(root),
                    has_opencode.then_some(root),
                    SourceChoice::Auto,
                    request,
                )
            } else {
                resolve_claude(root, request)
            }
        }
    }
}

/// Resolves a session across optional Claude Code and Antigravity CLI roots
/// according to `choice`.
pub fn resolve_multi(
    claude_root: Option<&Path>,
    antigravity_root: Option<&Path>,
    choice: SourceChoice,
    request: &Request,
) -> Result<ChosenSession, DiscoveryError> {
    resolve_all(claude_root, antigravity_root, None, choice, request)
}

/// Resolves a session across optional Claude Code, Antigravity CLI, and OpenCode
/// roots according to `choice`.
pub fn resolve_all(
    claude_root: Option<&Path>,
    antigravity_root: Option<&Path>,
    opencode_root: Option<&Path>,
    choice: SourceChoice,
    request: &Request,
) -> Result<ChosenSession, DiscoveryError> {
    if request.file.is_some() {
        return resolve_explicit_file(request, choice, antigravity_root);
    }
    match choice {
        SourceChoice::Claude => match claude_root {
            Some(r) => resolve_claude(r, request),
            None => Err(DiscoveryError::NoSession {
                searched: PathBuf::from(".claude"),
            }),
        },
        SourceChoice::Antigravity => match antigravity_root {
            Some(r) => resolve_antigravity(r, request),
            None => Err(DiscoveryError::NoSession {
                searched: PathBuf::from(".gemini/antigravity-cli"),
            }),
        },
        SourceChoice::OpenCode => match opencode_root {
            Some(r) => resolve_opencode(r, request),
            None => Err(DiscoveryError::NoSession {
                searched: PathBuf::from(".local/share/opencode/opencode.db"),
            }),
        },
        SourceChoice::Auto => {
            let results = [
                claude_root.map(|r| resolve_claude(r, request)),
                antigravity_root.map(|r| resolve_antigravity(r, request)),
                opencode_root.map(|r| resolve_opencode(r, request)),
            ];
            let mut best: Option<(ChosenSession, Option<SystemTime>)> = None;
            let mut first_perm: Option<DiscoveryError> = None;
            let mut combined_err: Option<DiscoveryError> = None;
            for res in results.into_iter().flatten() {
                match res {
                    Ok(chosen) => {
                        let mtime = file_mtime(&chosen.path);
                        let replace = match &best {
                            None => true,
                            Some((_, best_mtime)) => mtime > *best_mtime,
                        };
                        if replace {
                            best = Some((chosen, mtime));
                        }
                    }
                    Err(e @ DiscoveryError::PermissionDenied { .. }) => {
                        if first_perm.is_none() {
                            first_perm = Some(e);
                        }
                    }
                    Err(e) => {
                        combined_err = Some(match combined_err {
                            None => e,
                            Some(prev) => combine_errors(prev, e),
                        });
                    }
                }
            }
            if let Some((chosen, _)) = best {
                return Ok(chosen);
            }
            if let Some(perm) = first_perm {
                return Err(perm);
            }
            Err(combined_err.unwrap_or_else(|| DiscoveryError::NoSession {
                searched: PathBuf::from(
                    ".claude / .gemini/antigravity-cli / .local/share/opencode",
                ),
            }))
        }
    }
}

fn combine_errors(claude_err: DiscoveryError, agy_err: DiscoveryError) -> DiscoveryError {
    match (claude_err, agy_err) {
        (
            DiscoveryError::TargetNotFound {
                kind,
                target,
                searched: cs,
            },
            DiscoveryError::TargetNotFound { searched: as_, .. },
        ) => DiscoveryError::TargetNotFound {
            kind,
            target,
            searched: PathBuf::from(format!("{} and {}", cs.display(), as_.display())),
        },
        (
            DiscoveryError::NoSession { searched: cs },
            DiscoveryError::NoSession { searched: as_ },
        ) => DiscoveryError::NoSession {
            searched: PathBuf::from(format!("{} and {}", cs.display(), as_.display())),
        },
        (first, _) => first,
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn resolve_explicit_file(
    request: &Request,
    choice: SourceChoice,
    antigravity_root: Option<&Path>,
) -> Result<ChosenSession, DiscoveryError> {
    let file = request
        .file
        .as_ref()
        .expect("resolve_explicit_file called with request.file == Some");
    match fs::metadata(file) {
        Ok(m) if m.is_file() => {}
        Ok(_) => {
            return Err(DiscoveryError::TargetNotFound {
                kind: "file",
                target: file.display().to_string(),
                searched: file.clone(),
            });
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(DiscoveryError::TargetNotFound {
                kind: "file",
                target: file.display().to_string(),
                searched: file.clone(),
            });
        }
        Err(e) => return Err(io_error(file, e)),
    }
    let source = match choice {
        SourceChoice::Auto => detect_format_of_file(file),
        SourceChoice::Claude => SourceKind::Claude,
        SourceChoice::Antigravity => SourceKind::Antigravity,
        SourceChoice::OpenCode => SourceKind::OpenCode,
    };
    if source == SourceKind::OpenCode {
        let parent = file.parent().unwrap_or_else(|| Path::new("."));
        return resolve_opencode(parent, request);
    }
    let (session, directory) = if source == SourceKind::Antigravity {
        if let Some((inferred_root, id)) = antigravity_parts_from_transcript(file) {
            let dir = lookup_workspace_for_session(
                antigravity_root.unwrap_or(&inferred_root),
                id.as_str(),
            );
            (id, dir)
        } else {
            let id = session_of_file(file);
            let dir = antigravity_root.and_then(|r| lookup_workspace_for_session(r, id.as_str()));
            (id, dir)
        }
    } else {
        (session_of_file(file), None)
    };
    Ok(ChosenSession {
        path: file.clone(),
        session,
        precedence: Precedence::ExplicitFile,
        source,
        directory,
    })
}

fn resolve_claude(root: &Path, request: &Request) -> Result<ChosenSession, DiscoveryError> {
    if request.file.is_some() {
        return resolve_explicit_file(request, SourceChoice::Claude, None);
    }
    let projects = root.join("projects");
    if let Some(id) = &request.session {
        let name = format!("{id}.jsonl");
        if is_valid_id(id) {
            for dir in list_directories(&projects)? {
                let candidate = dir.join(&name);
                if candidate.is_file() {
                    return Ok(ChosenSession {
                        path: candidate,
                        session: SessionId::new(id.clone()),
                        precedence: Precedence::SessionIdentifier,
                        source: SourceKind::Claude,
                        directory: None,
                    });
                }
            }
        }
        return Err(DiscoveryError::TargetNotFound {
            kind: "session",
            target: id.clone(),
            searched: projects,
        });
    }
    if let Some(project) = &request.project {
        let dir = projects.join(project_dir_name(&project.to_string_lossy()));
        if !dir.is_dir() {
            return Err(DiscoveryError::TargetNotFound {
                kind: "project directory",
                target: project.display().to_string(),
                searched: dir,
            });
        }
        return most_recent_claude(&dir, Precedence::ProjectDirectory);
    }
    let dir = projects.join(project_dir_name(&request.current_dir.to_string_lossy()));
    most_recent_claude(&dir, Precedence::CurrentDirectory)
}

/// Resolves an Antigravity CLI transcript under `root` (`~/.gemini/antigravity-cli`).
pub fn resolve_antigravity(
    root: &Path,
    request: &Request,
) -> Result<ChosenSession, DiscoveryError> {
    if request.file.is_some() {
        return resolve_explicit_file(request, SourceChoice::Antigravity, Some(root));
    }
    let brain = root.join("brain");
    if let Some(id) = &request.session {
        if is_valid_id(id) {
            let candidate = antigravity_transcript_path(root, id);
            match fs::metadata(&candidate) {
                Ok(m) if m.is_file() => {
                    let directory = lookup_workspace_for_session(root, id);
                    return Ok(ChosenSession {
                        path: candidate,
                        session: SessionId::new(id.clone()),
                        precedence: Precedence::SessionIdentifier,
                        source: SourceKind::Antigravity,
                        directory,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(io_error(&candidate, e));
                }
                _ => {}
            }
        }
        return Err(DiscoveryError::TargetNotFound {
            kind: "session",
            target: id.clone(),
            searched: brain,
        });
    }

    let (target_dir, precedence, is_explicit_project) = match &request.project {
        Some(p) => (p.as_path(), Precedence::ProjectDirectory, true),
        None => (
            request.current_dir.as_path(),
            Precedence::CurrentDirectory,
            false,
        ),
    };
    let target_norm = normalize_workspace(&target_dir.to_string_lossy());
    let history = read_antigravity_history(root)?;

    let mut matched_ids: HashSet<String> = HashSet::new();
    let mut pending_first_turns: Vec<(i64, String)> = Vec::new();
    for entry in &history {
        if normalize_workspace(&entry.workspace) != target_norm {
            continue;
        }
        if let Some(id) = &entry.conversation_id {
            if is_valid_id(id) {
                matched_ids.insert(id.clone());
            }
        } else if entry.entry_type.as_deref() != Some("slash_command") {
            if let (Some(ts_ms), Some(display)) = (entry.timestamp_ms, &entry.display) {
                if !display.is_empty() {
                    pending_first_turns.push((ts_ms, display.clone()));
                }
            }
        }
    }

    // Correlate brand-new 1-turn conversations whose first history.jsonl line
    // omitted `conversationId` (pitfall 2 in PLATAFORMA_ANTIGRAVITY.md).
    if !pending_first_turns.is_empty() {
        for dir in list_directories(&brain)? {
            let Some(id) = dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !is_valid_id(id) || matched_ids.contains(id) {
                continue;
            }
            let transcript = antigravity_transcript_path(root, id);
            if matches_first_turn(&transcript, &pending_first_turns) {
                matched_ids.insert(id.to_owned());
            }
        }
    }

    let mut best: Option<(SystemTime, PathBuf, String)> = None;
    for id in matched_ids {
        let path = antigravity_transcript_path(root, &id);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(mtime) = meta.modified() else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(m, p, _)| (mtime, &path) > (*m, p))
        {
            best = Some((mtime, path, id));
        }
    }

    let Some((_, path, id)) = best else {
        return Err(if is_explicit_project {
            DiscoveryError::TargetNotFound {
                kind: "project directory",
                target: target_dir.display().to_string(),
                searched: brain,
            }
        } else {
            DiscoveryError::NoSession { searched: brain }
        });
    };

    Ok(ChosenSession {
        path,
        session: SessionId::new(id),
        precedence,
        source: SourceKind::Antigravity,
        directory: Some(target_norm),
    })
}

pub fn antigravity_transcript_path(root: &Path, id: &str) -> PathBuf {
    root.join("brain")
        .join(id)
        .join(".system_generated")
        .join("logs")
        .join("transcript.jsonl")
}

pub(crate) fn normalize_workspace(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() && path.starts_with('/') {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(crate) struct HistoryEntry {
    pub(crate) workspace: String,
    pub(crate) conversation_id: Option<String>,
    pub(crate) display: Option<String>,
    pub(crate) timestamp_ms: Option<i64>,
    pub(crate) entry_type: Option<String>,
}

pub(crate) fn read_antigravity_history(root: &Path) -> Result<Vec<HistoryEntry>, DiscoveryError> {
    let path = root.join("history.jsonl");
    let file = match File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_error(&path, e)),
    };
    let mut entries = Vec::new();
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(workspace) = v.get("workspace").and_then(Value::as_str) else {
            continue;
        };
        entries.push(HistoryEntry {
            workspace: workspace.to_owned(),
            conversation_id: v
                .get("conversationId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            display: v.get("display").and_then(Value::as_str).map(str::to_owned),
            timestamp_ms: v.get("timestamp").and_then(Value::as_i64),
            entry_type: v.get("type").and_then(Value::as_str).map(str::to_owned),
        });
    }
    Ok(entries)
}

fn lookup_workspace_for_session(root: &Path, session_id: &str) -> Option<String> {
    let entries = read_antigravity_history(root).ok()?;
    let mut by_id: HashMap<&str, &str> = HashMap::new();
    for e in &entries {
        if let Some(id) = e.conversation_id.as_deref() {
            by_id.insert(id, e.workspace.as_str());
        }
    }
    if let Some(ws) = by_id.get(session_id) {
        return Some(normalize_workspace(ws));
    }
    // Fallback: correlate first-turn entry without conversationId.
    let transcript = antigravity_transcript_path(root, session_id);
    for e in &entries {
        if e.conversation_id.is_none() && e.entry_type.as_deref() != Some("slash_command") {
            if let (Some(ts), Some(disp)) = (e.timestamp_ms, e.display.as_deref()) {
                if matches_first_turn(&transcript, &[(ts, disp.to_owned())]) {
                    return Some(normalize_workspace(&e.workspace));
                }
            }
        }
    }
    None
}

/// Checks whether line 0 of `transcript` (`step_index: 0`, `USER_INPUT`) matches
/// any `(timestamp_ms, display)` candidate within ±2 seconds.
pub(crate) fn matches_first_turn(transcript: &Path, candidates: &[(i64, String)]) -> bool {
    let Ok(file) = File::open(transcript) else {
        return false;
    };
    let mut first_line = String::new();
    if BufReader::new(file)
        .read_line(&mut first_line)
        .ok()
        .unwrap_or(0)
        == 0
    {
        return false;
    }
    let Ok(v) = serde_json::from_str::<Value>(&first_line) else {
        return false;
    };
    if v.get("step_index").and_then(Value::as_u64) != Some(0)
        || v.get("type").and_then(Value::as_str) != Some("USER_INPUT")
    {
        return false;
    }
    let Some(created_at) = v
        .get("created_at")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc).timestamp_millis())
    else {
        return false;
    };
    let content = v.get("content").and_then(Value::as_str).unwrap_or("");
    candidates.iter().any(|(ts_ms, display)| {
        (created_at - ts_ms).abs() <= 2_000 && content.contains(display.as_str())
    })
}

pub(crate) fn list_directories(projects: &Path) -> Result<Vec<PathBuf>, DiscoveryError> {
    let entries = match fs::read_dir(projects) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_error(projects, e)),
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs)
}

/// Most recently modified `*.jsonl` transcript (tie: greater name).
/// Only looks at the directory level: `subagents/` stays out.
fn most_recent_claude(dir: &Path, precedence: Precedence) -> Result<ChosenSession, DiscoveryError> {
    let none = || DiscoveryError::NoSession {
        searched: dir.to_path_buf(),
    };
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(none()),
        Err(e) => return Err(io_error(dir, e)),
    };
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if !path.is_file() {
            continue;
        }
        if best.as_ref().is_none_or(|(m, p)| (mtime, &path) > (*m, p)) {
            best = Some((mtime, path));
        }
    }
    let (_, path) = best.ok_or_else(none)?;
    Ok(ChosenSession {
        session: session_of_file(&path),
        path,
        precedence,
        source: SourceKind::Claude,
        directory: None,
    })
}
