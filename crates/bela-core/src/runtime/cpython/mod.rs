//! The CPython version whose behavior bela reproduces where CPython itself
//! changed between the supported versions (3.12 and later): `list.sort`'s
//! run detection and built-in error messages. SymPy inherits these from
//! the interpreter it runs on, so bela follows the interpreter too. The
//! Python binding sets the minor version at import; other users (the C
//! API) get the newest behavior.
//!
//! Engine code writes the spelling of a built-in message that maps to every
//! version without losing information: 3.12/3.13's per-operation
//! zero-division messages and `"<repr> is not in list"`, which 3.14
//! collapses, 3.14's unpacking count and math-domain messages, which
//! 3.12/3.13 drop, and 3.15's `%`-formatting argument counts. The binding
//! rewords them on the way out (`zero_division_message`, `value_message`,
//! `type_message`).

use std::sync::atomic::{AtomicU8, Ordering};

#[path = "suggestions.rs"]
mod suggestions;

/// Python-function keyword diagnostics, including 3.14's bounded typo hints.
pub fn unexpected_keyword(function: &str, keyword: &str, candidates: &[&str]) -> String {
    let mut message = format!("{function}() got an unexpected keyword argument '{keyword}'");
    if minor() >= 14
        && let Some(candidate) = suggestions::suggestion(keyword, candidates)
    {
        message.push_str(&format!(". Did you mean '{candidate}'?"));
    }
    message
}

static MINOR: AtomicU8 = AtomicU8::new(14);

/// Follow CPython `3.minor`.
pub fn set_minor(minor: u8) {
    MINOR.store(minor, Ordering::Relaxed);
}

/// The CPython minor version being followed.
pub fn minor() -> u8 {
    MINOR.load(Ordering::Relaxed)
}

/// 3.12/3.13 messages that 3.14 replaced by `division by zero`.
const OPERATION_ZERO_DIVISION: &[&str] = &[
    "integer division or modulo by zero",
    "integer modulo by zero",
    "float division by zero",
    "float floor division by zero",
    "float modulo",
    "float modulo by zero",
    "float divmod()",
    "complex division by zero",
];
const ZERO_POWER_313: &str = "0.0 cannot be raised to a negative power";
const ZERO_POWER_314: &str = "zero to a negative power";

/// 3.14's `math` domain messages; earlier versions say `math domain error`.
const MATH_DOMAIN_314: &[&str] = &[
    "expected a positive input",
    "expected a nonnegative input",
    "expected a number in range from -1 up to 1",
    "expected a number between -1 and 1",
    "expected a noninteger or positive integer",
];

/// CPython `3.minor`'s wording of a built-in `ZeroDivisionError` message.
pub fn zero_division_message_for(minor: u8, message: &str) -> String {
    if minor >= 14 {
        if OPERATION_ZERO_DIVISION.contains(&message) {
            return "division by zero".into();
        }
        if message == ZERO_POWER_313 {
            return ZERO_POWER_314.into();
        }
    } else if message == ZERO_POWER_314 {
        return ZERO_POWER_313.into();
    } else if minor < 13 && message == "float modulo by zero" {
        return "float modulo".into();
    }
    message.into()
}

/// CPython `3.minor`'s wording of a built-in `ValueError` message.
pub fn value_message_for(minor: u8, message: &str) -> String {
    if minor >= 14 {
        // `list.index`: 3.14 no longer shows the value.
        if message.ends_with(" is not in list") {
            return "list.index(x): x not in list".into();
        }
    } else {
        // Unpacking: 3.14 added how many values there were.
        if let Some(rest) = message.strip_prefix("too many values to unpack (expected ")
            && let Some((expected, _)) = rest.split_once(", got ")
        {
            return format!("too many values to unpack (expected {expected})");
        }
        if MATH_DOMAIN_314.iter().any(|m| message.starts_with(m)) {
            return "math domain error".into();
        }
    }
    message.into()
}

/// The error for a sequence subscript with a non-index slice bound.
/// `slice.indices()` still uses the older spelling even on 3.15.
pub fn slice_subscript_type_message() -> &'static str {
    if minor() >= 15 {
        "slice indices must be integers or have an __index__ method"
    } else {
        "slice indices must be integers or None or have an __index__ method"
    }
}

/// CPython `3.minor`'s wording of a built-in `TypeError` message.
pub fn type_message_for(minor: u8, message: &str) -> String {
    if minor >= 15
        && let Some((_, kind)) = message.split_once(" argument after * must be an iterable, not ")
    {
        return format!("Value after * must be an iterable, not {kind}");
    }
    if minor <= 12
        && message
            == "The only supported seed types are:\nNone, int, float, str, bytes, and bytearray."
    {
        return "The only supported seed types are: None,\nint, float, str, bytes, and bytearray."
            .into();
    }
    if minor < 14
        && message.starts_with("argument of type '")
        && let Some(prefix) = message.strip_suffix(" is not a container or iterable")
    {
        return format!("{prefix} is not iterable");
    }
    if minor < 15 {
        // `%`-formatting: 3.15 added the argument counts.
        for (older, counts) in [
            ("not enough arguments for format string", " (got "),
            (
                "not all arguments converted during string formatting",
                " (required ",
            ),
        ] {
            if message
                .strip_prefix(older)
                .is_some_and(|rest| rest.starts_with(counts) && rest.ends_with(')'))
            {
                return older.into();
            }
        }
    }
    message.into()
}

/// `zero_division_message_for` the followed version.
pub fn zero_division_message(message: &str) -> String {
    zero_division_message_for(minor(), message)
}

/// `value_message_for` the followed version.
pub fn value_message(message: &str) -> String {
    value_message_for(minor(), message)
}

/// `type_message_for` the followed version.
pub fn type_message(message: &str) -> String {
    type_message_for(minor(), message)
}

#[cfg(test)]
mod tests;
