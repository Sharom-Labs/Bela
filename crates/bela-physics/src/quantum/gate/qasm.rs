//! Reading QASM (`qasm.py`): the line helpers that split a program into
//! commands and their arguments, and the qubit indices of wire labels.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::error::Error;

/// Python's `str.isspace()`: non-empty and all whitespace.
fn is_space(s: &str) -> bool {
    !s.is_empty() && s.chars().all(char::is_whitespace)
}

/// `trim(line)`: everything before a `#` comment.
pub fn trim(line: &str) -> &str {
    match line.find('#') {
        Some(i) => &line[..i],
        None => line,
    }
}

/// `fixcommand(c)`: lower case, without `-`, `def` as `qdef`.
pub fn fixcommand(c: &str) -> String {
    let c = c.to_lowercase().replace('-', "");
    if c == "def" { "qdef".into() } else { c }
}

/// `stripquotes(s)`.
pub fn stripquotes(s: &str) -> String {
    s.replace(['"', '\''], "")
}

/// `fullsplit(line)`: the command and its comma-separated arguments.
pub fn fullsplit(line: &str) -> Result<(String, Vec<String>)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(first) = words.first() else {
        return Err(Error::Index("list index out of range".into()));
    };
    let rest = words[1..].join(" ");
    let args = rest.split(',').map(|s| s.trim().to_string()).collect();
    Ok((fixcommand(first), args))
}

/// `nonblank(lines)`: the lines, comments trimmed, that aren't blank.
pub fn nonblank(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|l| trim(l))
        .filter(|l| !is_space(l))
        .map(str::to_string)
        .collect()
}

/// `flip_index(i, n)`: qubit indices from largest to smallest.
pub fn flip_index(i: i64, n: i64) -> i64 {
    n - i - 1
}

/// `get_index(target, labels)`.
pub fn get_index(target: &str, labels: &[String]) -> Result<i64> {
    let i = labels
        .iter()
        .position(|l| l == target)
        // `labels.index(target)`, worded for the followed Python by the binding.
        .ok_or_else(|| Error::InvalidArgument(format!("'{target}' is not in list")))?;
    Ok(flip_index(i as i64, labels.len() as i64))
}
