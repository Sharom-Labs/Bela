//! Files of a model of the format that shares no code with this crate, and
//! files made by hand, one for every rule.

use bela_core::Context;
use bela_serialization::{Error, read, write};

fn files(text: &str) -> Vec<(&str, Vec<u8>)> {
    let bytes = |hex: &str| {
        let digit = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(digit).collect()
    };
    text.lines()
        .map(|line| line.split_once('\t').unwrap())
        .map(|(name, hex)| (name, bytes(hex)))
        .collect()
}

fn model() -> Vec<(&'static str, Vec<u8>)> {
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
    for (name, file) in model() {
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
        let files: String = text
            .lines()
            .map(|line| line.rsplit_once('\t').unwrap().0.to_owned() + "\n")
            .collect();
        for (name, file) in self::files(&files) {
            if let Err(error) = read(&Context::new(), &file) {
                panic!("{name}: {error}");
            }
        }
    }
}

#[test]
fn unusual_files_are_read() {
    for (name, file) in files(include_str!("files/valid.txt")) {
        if let Err(error) = read(&Context::new(), &file) {
            panic!("{name}: {error}");
        }
    }
}

/// Files of what the format has room for and this release leaves out.
#[test]
fn what_a_later_release_may_hold_is_named() {
    for (name, file) in files(include_str!("files/later.txt")) {
        let error = read(&Context::new(), &file).unwrap_err();
        assert!(matches!(error, Error::TooNew { .. }), "{name}: {error}");
    }
}

#[test]
fn every_broken_rule_is_noticed() {
    let accepted: Vec<_> = files(include_str!("files/invalid.txt"))
        .into_iter()
        .filter(|(_, file)| read(&Context::new(), file).is_ok())
        .map(|(name, _)| name)
        .collect();
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn a_file_that_ends_early_is_refused() {
    let context = Context::new();
    for (name, file) in model().iter().step_by(4) {
        for end in 0..file.len() {
            assert!(read(&context, &file[..end]).is_err(), "{name} up to {end}");
        }
    }
}
