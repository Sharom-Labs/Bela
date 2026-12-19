//! Text measurement: the width of a line as a terminal shows it (combining
//! marks take no column), centering, and Python's `str.splitlines`.

/// Whether `c` is one of the combining marks the pretty printer knows:
/// the combining diacritical marks (U+0300 to U+036E) and the combining
/// marks for symbols (U+20D0 to U+20EF).
pub fn is_combining(c: char) -> bool {
    let u = c as u32;
    (0x300..0x36F).contains(&u) || (0x20D0..0x20F0).contains(&u)
}

/// The number of columns `line` takes: its characters, without the
/// combining marks.
pub fn line_width(line: &str) -> usize {
    line.chars().filter(|&c| !is_combining(c)).count()
}

/// The padding before and after a string `width` columns wide to center
/// it in `target` columns, the extra column going after; None when the
/// string doesn't fit.
pub fn center_pad(width: usize, target: usize) -> Option<(usize, usize)> {
    let delta = target.checked_sub(width)?;
    let left = delta / 2;
    Some((left, delta - left))
}

/// `s` centered in `width` columns with `fill` (unchanged when it is
/// wider).
pub fn center_with(s: &str, width: usize, fill: char) -> String {
    let (l, r) = center_pad(line_width(s), width).unwrap_or((0, 0));
    let mut out = String::with_capacity(s.len() + l + r);
    out.extend(std::iter::repeat_n(fill, l));
    out.push_str(s);
    out.extend(std::iter::repeat_n(fill, r));
    out
}

/// `s` centered in `width` columns with spaces.
pub fn center(s: &str, width: usize) -> String {
    center_with(s, width, ' ')
}

/// `s` with the combining `accent` after its middle character (so that a
/// terminal draws it over that character).
pub fn center_accent(s: &str, accent: &str) -> String {
    let n = s.chars().count();
    let mid = n / 2 + 1;
    let mut out: String = s.chars().take(mid).collect();
    out.push_str(accent);
    out.extend(s.chars().skip(mid));
    out
}

/// Whether `c` ends a line for Python's `str.splitlines`.
fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\x0b'
            | '\x0c'
            | '\x1c'
            | '\x1d'
            | '\x1e'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Python's `s.splitlines()`: the lines of `s` without their line breaks
/// (`\r\n` is one break), and no empty line after a final break.
pub fn splitlines(s: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if is_line_break(c) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
