//! `surfacekit validate [--complete] [--json] PACKET...`
//!
//! Checks surface packets written by any language against the Rust contract:
//! unknown keys, the schema's shape rules and, with `--complete`, that every
//! required evidence kind is attached. Exit status: 0 all valid, 1 at least
//! one invalid packet, 2 a usage or read error.

use std::process::ExitCode;

use surfacekit::contract::SurfacePacket;

const USAGE: &str = "usage: surfacekit validate [--complete] [--json] PACKET...";

enum Outcome {
    Valid,
    Invalid(String),
    Unreadable(String),
}

fn check(path: &str, complete: bool) -> Outcome {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => return Outcome::Unreadable(err.to_string()),
    };
    let packet: SurfacePacket = match serde_json::from_str(&text) {
        Ok(packet) => packet,
        Err(err) => return Outcome::Invalid(err.to_string()),
    };
    let result = if complete {
        packet.validate_complete()
    } else {
        packet.validate_shape()
    };
    match result {
        Ok(()) => Outcome::Valid,
        Err(err) => Outcome::Invalid(err.to_string()),
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("validate") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let (mut complete, mut json, mut paths) = (false, false, Vec::new());
    for arg in args {
        match arg.as_str() {
            "--complete" => complete = true,
            "--json" => json = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown option {flag}\n{USAGE}");
                return ExitCode::from(2);
            }
            _ => paths.push(arg),
        }
    }
    if paths.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }

    let (mut invalid, mut unreadable) = (false, false);
    for path in &paths {
        let outcome = check(path, complete);
        let (status, detail) = match &outcome {
            Outcome::Valid => ("valid", None),
            Outcome::Invalid(why) => {
                invalid = true;
                ("invalid", Some(why.as_str()))
            }
            Outcome::Unreadable(why) => {
                unreadable = true;
                ("unreadable", Some(why.as_str()))
            }
        };
        if json {
            let line = serde_json::json!({"path": path, "status": status, "error": detail});
            println!("{line}");
        } else {
            match detail {
                None => println!("{path}: {status}"),
                Some(why) => println!("{path}: {status}: {why}"),
            }
        }
    }
    if unreadable {
        ExitCode::from(2)
    } else if invalid {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
