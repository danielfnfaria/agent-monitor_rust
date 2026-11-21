//! Discovery of the target session (6.1, 6.2, 6.3). Read-only.
//!
//! The `~/.claude` root is a parameter: tests pass the fixture tree.

use domain::SessionId;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Converts a working path into the project directory name:
/// every non-alphanumeric (Unicode) character becomes `-`, one per character.
pub fn project_dir_name(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

/// What the user asked for, in order of precedence.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub file: Option<PathBuf>,
    pub session: Option<String>,
    /// Working path of the project (converted by [`project_dir_name`]).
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

fn io_error(path: &Path, e: std::io::Error) -> DiscoveryError {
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

fn session_of_file(path: &Path) -> SessionId {
    SessionId::new(
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default(),
    )
}

/// Resolves exactly one transcript. `root` is the equivalent of `~/.claude`.
pub fn resolve(root: &Path, request: &Request) -> Result<ChosenSession, DiscoveryError> {
    let projects = root.join("projects");
    if let Some(file) = &request.file {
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
        return Ok(ChosenSession {
            path: file.clone(),
            session: session_of_file(file),
            precedence: Precedence::ExplicitFile,
        });
    }
    if let Some(id) = &request.session {
        let name = format!("{id}.jsonl");
        // An identifier never contains a separator: avoids escaping from `projects/`.
        let valid = !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != "..";
        if valid {
            for dir in list_directories(&projects)? {
                let candidate = dir.join(&name);
                if candidate.is_file() {
                    return Ok(ChosenSession {
                        path: candidate,
                        session: SessionId::new(id.clone()),
                        precedence: Precedence::SessionIdentifier,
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
        return most_recent(&dir, Precedence::ProjectDirectory);
    }
    let dir = projects.join(project_dir_name(&request.current_dir.to_string_lossy()));
    most_recent(&dir, Precedence::CurrentDirectory)
}

fn list_directories(projects: &Path) -> Result<Vec<PathBuf>, DiscoveryError> {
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
fn most_recent(dir: &Path, precedence: Precedence) -> Result<ChosenSession, DiscoveryError> {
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
    })
}
