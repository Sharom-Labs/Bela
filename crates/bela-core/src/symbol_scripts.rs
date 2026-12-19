//! Identity and lossless text for the four display scripts of a native name.

use std::fmt::Write;

pub const OPTIONS: [&str; 4] = [
    "left_superscript",
    "left_subscript",
    "superscript",
    "subscript",
];

/// The order is left super/sub, then right super/sub (see [`OPTIONS`]).
pub type Scripts = [Option<String>; 4];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScriptedName {
    pub base: String,
    pub scripts: Scripts,
}

impl ScriptedName {
    /// An exact constructor, also usable in native mathematical text.
    pub fn source(&self, domain: Option<&str>) -> String {
        let mut text = format!("Symbol({}", repr(&self.base));
        for (key, value) in OPTIONS.iter().zip(&self.scripts) {
            if let Some(value) = value {
                write!(text, ", {key}={}", repr(value)).unwrap();
            }
        }
        if let Some(domain) = domain {
            write!(text, ", domain={domain}").unwrap();
        }
        text.push(')');
        text
    }

    /// Only emit glyphs if all four scripts and the base can be read back.
    pub fn unicode(&self) -> Option<String> {
        let mut chars = self.base.chars();
        if !chars
            .next()
            .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
            || !self
                .base
                .chars()
                .all(|ch| (ch == '_' || ch.is_alphanumeric()) && !is_script(ch))
        {
            return None;
        }
        let mut text = String::new();
        for (index, script) in self.scripts.iter().enumerate() {
            if index == 2 {
                text.push_str(&self.base);
            }
            if let Some(script) = script {
                let (plain, glyphs) = alphabet(index % 2 == 0);
                for ch in script.chars() {
                    let pos = plain.chars().position(|value| value == ch)?;
                    text.push(glyphs.chars().nth(pos)?);
                }
            }
        }
        Some(text)
    }
}

// A context-independent spelling: unlike the dialect's repr this does not
// depend on the host Python version's Unicode printability table.
fn repr(value: &str) -> String {
    let mut out = String::from("'");
    for ch in value.chars() {
        match ch {
            '\\' | '\'' => {
                out.push('\\');
                out.push(ch);
            }
            ch if ch.is_control() => {
                let n = ch as u32;
                write!(out, "\\u{n:04x}").unwrap();
            }
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

fn alphabet(superscript: bool) -> (&'static str, &'static str) {
    if superscript {
        (
            "0123456789+-=()abcdefghijklmnoprstuvwxyz",
            "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ",
        )
    } else {
        (
            "0123456789+-=()aehijklmnoprstuvx",
            "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ",
        )
    }
}

/// Decode a glyph belonging to one of the two script alphabets.
pub fn decode(ch: char, superscript: bool) -> Option<char> {
    if ch.is_ascii() {
        return None;
    }
    let (plain, glyphs) = alphabet(superscript);
    plain
        .chars()
        .nth(glyphs.chars().position(|glyph| glyph == ch)?)
}

pub fn is_script(ch: char) -> bool {
    decode(ch, true).is_some() || decode(ch, false).is_some()
}
