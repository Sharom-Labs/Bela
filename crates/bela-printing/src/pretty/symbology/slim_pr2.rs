//! Checked public symbology operations, shared by every native adapter.
use bela_core::{Error, Result};

use super::{XObj, text};

pub fn xobj(symbol: &str, length: i64) -> Result<XObj> {
    positive(length)?;
    super::xobj(symbol, length).ok_or_else(|| Error::Key(symbol.into()))
}

pub fn vobj(symbol: &str, height: i64) -> Result<String> {
    positive(height)?;
    super::vobj(symbol, height).ok_or_else(|| Error::Key(symbol.into()))
}

pub fn hobj(symbol: &str, width: i64) -> Result<String> {
    positive(width)?;
    if super::shape(symbol).is_none() {
        return Err(Error::Key(symbol.into()));
    }
    Ok(super::hobj(symbol, width))
}

fn positive(length: i64) -> Result<()> {
    if length <= 0 {
        Err(Error::InvalidArgument(
            "Length should be greater than 0".into(),
        ))
    } else {
        Ok(())
    }
}

pub fn xsym(symbol: &str) -> Result<&'static str> {
    super::xsym(symbol).ok_or_else(|| Error::Key(symbol.into()))
}

pub fn pretty_atom(name: &str, default: Option<&str>, j: bool) -> Result<String> {
    super::pretty_atom(name, default, j).ok_or_else(|| {
        Error::Key(if super::use_unicode() {
            name.into()
        } else {
            "only unicode".into()
        })
    })
}

pub fn annotated(letter: &str) -> Result<(i64, i64, i64, i64, &'static str)> {
    let mut chars = letter.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => super::annotated(c),
        _ => None,
    }
    .ok_or_else(|| Error::Key(letter.into()))
}

pub fn is_combining(string: &str) -> Result<bool> {
    let mut chars = string.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(text::is_combining(c)),
        _ => Err(Error::Type(format!(
            "ord() expected a character, but string of length {} found",
            string.chars().count()
        ))),
    }
}

/// Unlike the internal usize/char helper, the public Python contract allows
/// negative widths and an arbitrary (possibly empty) string as the fill.
pub fn center_pad(width: i64, target: i64, fill: &str) -> Result<(String, String)> {
    if width > target {
        return Err(Error::InvalidArgument("not enough space for string".into()));
    }
    let delta = target - width;
    let left = delta / 2;
    Ok((
        fill.repeat(left as usize),
        fill.repeat((delta - left) as usize),
    ))
}

pub fn center(string: &str, width: i64, fill: &str) -> Result<String> {
    let (left, right) = center_pad(text::line_width(string) as i64, width, fill)?;
    Ok(format!("{left}{string}{right}"))
}

pub fn modify(name: &str, string: &str) -> Result<String> {
    super::modify(name, string).ok_or_else(|| Error::Key(name.into()))
}

/// The exact text the runtime probes against stdout's encoding, in table order.
pub fn encoding_probe() -> String {
    let mut text = String::new();
    for (_, value) in super::tables::GREEK.iter().chain(super::tables::ATOMS) {
        text.push_str(value);
    }
    text
}
