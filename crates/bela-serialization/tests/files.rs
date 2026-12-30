//! Files of a model of the format that shares no code with this crate, and
//! files made by hand, one for every rule.

use bela_core::Context;
use bela_serialization::{Error, read, write};

/// The lines of a file of examples: a name, a file, and what there is to say
/// about it.
fn files(text: &str) -> Vec<(&str, Vec<u8>, &str)> {
    let bytes = |hex: &str| {
        let digit = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(digit).collect()
    };
    text.lines()
        .map(|line| {
            let (name, rest) = line.split_once('\t').unwrap();
            let (hex, about) = rest.split_once('\t').unwrap_or((rest, ""));
            (name, bytes(hex), about)
        })
        .collect()
}

fn model() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    files(include_str!("files/model.txt"))
}

/// Files that say the same as ours in other bytes.
const OTHER_BYTES: [&str; 6] = [
    // The model orders the elements of sets by another fingerprint.
    "set",
    "frozenset",
    "set of functions",
    // It takes zoo*x for held, which has the standard order here.
    "constants",
    // Two functions of one name have no order but that of their creation.
    "f both",
    "two functions",
];

#[test]
fn files_of_the_model_are_read_and_written_again() {
    let mut wrong = Vec::new();
    for (name, file, _) in model() {
        // A context of its own: nothing is found that was there before.
        let values = match read(&Context::new(), &file) {
            Ok(values) => values,
            Err(error) => {
                wrong.push(format!("{name}: {error}"));
                continue;
            }
        };
        match write(&values) {
            Ok(again) if again == file => {}
            Ok(again) if OTHER_BYTES.contains(&name) => {
                let values = read(&Context::new(), &again).unwrap();
                assert_eq!(write(&values).unwrap(), again, "{name}");
            }
            Ok(_) => wrong.push(format!("{name}: other bytes")),
            Err(error) => wrong.push(format!("{name}: not written: {error}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The files of each release, which are never changed. What they hold is
/// checked from Python (`tests/py/core/files`).
#[test]
fn files_of_every_release_are_read() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files/releases");
    for entry in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for (name, file, _) in files(&text) {
            if let Err(error) = read(&Context::new(), &file) {
                // The special functions are installed in Python only.
                if error.to_string().contains("uninstalled kernel hook") {
                    continue;
                }
                panic!("{name}: {error}");
            }
        }
    }
}

#[test]
fn unusual_files_are_read() {
    for (name, file, _) in files(include_str!("files/valid.txt")) {
        if let Err(error) = read(&Context::new(), &file) {
            panic!("{name}: {error}");
        }
    }
}

/// Each breaks one rule, goes beyond one limit, or uses something that a
/// later release may add.
#[test]
fn every_broken_rule_is_noticed() {
    let mut wrong = Vec::new();
    for (name, file, about) in files(include_str!("files/invalid.txt")) {
        let error = match read(&Context::new(), &file) {
            Ok(_) => {
                wrong.push(format!("{name}: accepted"));
                continue;
            }
            Err(error) => error,
        };
        let right = match about.split_once(": ").unwrap().0 {
            "later" => matches!(error, Error::TooNew { .. }),
            // A later release may hold more in a `Subs`.
            "limit" => matches!(error, Error::Limit(_) | Error::TooNew { .. }),
            "invalid" => !matches!(error, Error::Limit(_) | Error::TooNew { .. }),
            _ => false,
        };
        if !right {
            wrong.push(format!("{name}: {about}: {error}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_ends_early_is_refused() {
    let context = Context::new();
    for (name, file, _) in model().iter().step_by(4) {
        for end in 0..file.len() {
            assert!(read(&context, &file[..end]).is_err(), "{name} up to {end}");
        }
    }
}
