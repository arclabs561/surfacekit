//! The `surfacekit validate` command: exit status and messages.

use std::process::Command;

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_surfacekit"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/web-run.packet.json");

#[test]
fn the_example_packet_is_complete() {
    let (code, out) = run(&["validate", "--complete", EXAMPLE]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with(": valid\n"), "{out}");
}

#[test]
fn a_misspelled_key_is_invalid_and_named() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("typo.json");
    let text = std::fs::read_to_string(EXAMPLE)
        .unwrap()
        .replace("\"scenario_claims\"", "\"scenario_claim\"");
    std::fs::write(&path, text).unwrap();
    let (code, out) = run(&["validate", "--json", path.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}");
    let line: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(line["status"], "invalid");
    assert!(
        line["error"].as_str().unwrap().contains("scenario_claim"),
        "{out}"
    );
}

#[test]
fn a_packet_missing_screenshots_fails_only_the_complete_check() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("partial.json");
    let mut packet: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    packet["evidence"]
        .as_array_mut()
        .unwrap()
        .retain(|item| item["kind"] != "screenshots");
    std::fs::write(&path, packet.to_string()).unwrap();
    let path = path.to_str().unwrap();
    assert_eq!(run(&["validate", path]).0, 0);
    let (code, out) = run(&["validate", "--complete", path]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("screenshots"), "{out}");
}

#[test]
fn a_missing_file_and_bad_usage_exit_2() {
    assert_eq!(run(&["validate", "/no/such/packet.json"]).0, 2);
    assert_eq!(run(&["validate"]).0, 2);
    assert_eq!(run(&["check", EXAMPLE]).0, 2);
}
