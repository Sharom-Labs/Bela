//! Symbol names in Unicode: Greek letters, bold letters, the name
//! modifiers (`xdot`, `xhat`, `xprime`, ...) and sub- and superscripts.

use super::tables::{self, SUB, SUP};
use super::text::center_accent;
use super::use_unicode;
use crate::conventions::split_super_sub;

/// The name modifiers, longest first (in SymPy's order among names of the
/// same length).
const MODIFIERS: &[&str] = &[
    "mathring", "ddddot", "dddot", "check", "breve", "acute", "grave", "tilde", "prime", "ddot",
    "norm", "dot", "hat", "bar", "vec", "prm", "avg", "abs", "mag",
];

/// The modifier `name` applied to `s`, if it is one.
pub fn modify(name: &str, s: &str) -> Option<String> {
    let accent = |a: &str| Some(center_accent(s, a));
    match name {
        "mathring" => accent("\u{30a}"),
        "ddddot" => accent("\u{20dc}"),
        "dddot" => accent("\u{20db}"),
        "ddot" => accent("\u{308}"),
        "dot" => accent("\u{307}"),
        "check" => accent("\u{30c}"),
        "breve" => accent("\u{306}"),
        "acute" => accent("\u{301}"),
        "grave" => accent("\u{300}"),
        "tilde" => accent("\u{303}"),
        "hat" => accent("\u{302}"),
        "bar" => accent("\u{305}"),
        "vec" => accent("\u{20d7}"),
        "prime" | "prm" => Some(format!("{s}\u{2032}")),
        "norm" => Some(format!("\u{2016}{s}\u{2016}")),
        "avg" => Some(format!("\u{27e8}{s}\u{27e9}")),
        "abs" | "mag" => Some(format!("|{s}|")),
        _ => None,
    }
}

/// The modifier names, in the order they are tried.
pub fn modifier_names() -> &'static [&'static str] {
    MODIFIERS
}

/// A name part in Unicode: a Greek letter, a modified name, the bold
/// letters, or the part itself.
fn translate(s: &str, bold: bool) -> String {
    let greek = if bold {
        tables::greek_bold(s)
    } else {
        tables::greek(s)
    };
    if let Some(g) = greek {
        return g.to_string();
    }
    let lower = s.to_lowercase();
    let n = s.chars().count();
    for key in MODIFIERS {
        if lower.ends_with(key) && n > key.len() {
            let rest: String = s.chars().take(n - key.len()).collect();
            return modify(key, &translate(&rest, bold)).unwrap_or_default();
        }
    }
    if bold {
        return s.chars().map(|c| tables::bold(c).unwrap_or(c)).collect();
    }
    s.to_string()
}

/// The sub- or superscripts `parts` in Unicode, each as a whole or
/// character by character; None if one can't be.
fn pretty_list(parts: &[String], table: &[(&str, &'static str)]) -> Option<Vec<String>> {
    parts
        .iter()
        .map(|s| {
            tables::lookup(table, s).map(String::from).or_else(|| {
                s.chars()
                    .map(|c| tables::lookup(table, c.encode_utf8(&mut [0; 4])))
                    .collect::<Option<String>>()
            })
        })
        .collect()
}

/// `pretty_symbol(name, bold_name)`: a symbol's name as the pretty printer
/// shows it (unchanged in ASCII).
pub fn pretty_symbol(symb_name: &str, bold: bool) -> String {
    if !use_unicode() {
        return symb_name.to_string();
    }
    let (name, sups, subs) = split_super_sub(symb_name);
    let mut name = translate(&name, bold);
    let pretty_sups = pretty_list(&sups, SUP);
    let pretty_subs = pretty_sups.as_ref().and_then(|_| pretty_list(&subs, SUB));
    match (pretty_sups, pretty_subs) {
        (Some(sp), Some(sb)) => format!("{name}{}{}", sp.join(" "), sb.join(" ")),
        _ => {
            let tr =
                |v: &[String]| -> Vec<String> { v.iter().map(|s| translate(s, bold)).collect() };
            if !subs.is_empty() {
                name += &format!("_{}", tr(&subs).join("_"));
            }
            if !sups.is_empty() {
                name += &format!("__{}", tr(&sups).join("__"));
            }
            name
        }
    }
}

/// Whether each of `items` has a Unicode subscript (SymPy's
/// `is_subscriptable_in_unicode`, which iterates over a string's
/// characters or a picture's lines).
pub fn is_subscriptable_in_unicode<'a>(items: impl IntoIterator<Item = &'a str>) -> bool {
    items.into_iter().all(|s| tables::lookup(SUB, s).is_some())
}
