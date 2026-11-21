//! Tasks 14.1 and 14.2: the `agent-monitor` command line, as a process.

mod common;

use common::*;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_agent-monitor"))
}

#[test]
fn help_exits_with_zero_and_documents_the_configuration() {
    for flag in ["--help", "-h"] {
        let output = binary().arg(flag).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{flag}");
        let text = String::from_utf8_lossy(&output.stdout);
        for expected in [
            "frame_rate",
            "default 4",
            "config.toml",
            "XDG_CONFIG_HOME",
            "--headless",
            "--file",
            "q, Esc, Ctrl+C",
            // 18.7: the unit of the CPU indicator in the title bar.
            "cpu N.N%",
            "percentage of one",
            "core",
        ] {
            assert!(text.contains(expected), "{flag}: missing {expected:?}");
        }
    }
}

#[test]
fn version_prints_name_and_version() {
    let output = binary().arg("--version").output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with("agent-monitor "), "{text}");
}

#[test]
fn unknown_argument_exits_with_two_and_shows_the_usage() {
    let output = binary().arg("--does-not-exist").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("unknown argument: --does-not-exist"),
        "{error}"
    );
    assert!(error.contains("usage: agent-monitor"), "{error}");
    assert!(output.stdout.is_empty());
}

#[test]
fn panel_without_a_terminal_refuses_with_one_line_and_no_escape() {
    let tmp = TempDir::new();
    let transcript = copy_session(&tmp, "session_basic");
    // Input and output redirected (pipes): there is no interactive terminal.
    let output = binary()
        .arg("--file")
        .arg(&transcript)
        .env("HOME", tmp.path())
        .env("XDG_CONFIG_HOME", tmp.path().join("config"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert!(!output.stdout.contains(&0x1b), "escape no stdout");
    assert!(!output.stderr.contains(&0x1b), "escape no stderr");
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(error.trim_end().lines().count(), 1, "{error}");
    assert!(error.contains("interactive terminal"), "{error}");
}

#[test]
fn headless_redirected_keeps_working() {
    let tmp = TempDir::new();
    let transcript = copy_session(&tmp, "session_basic");
    let output = binary()
        .args(["--headless", "--duration", "0.3", "--interval", "100"])
        .arg(&transcript)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("round 0:") && text.contains("measurement:"),
        "{text}"
    );
}
