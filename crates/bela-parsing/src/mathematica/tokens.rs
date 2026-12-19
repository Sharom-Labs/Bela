//! Mathematica source to tokens: string literals, comments, and SymPy's
//! regular-expression tokenizer (literals, numbers, then the operator and
//! enclosure symbols longest first).
use super::{Fail, IdentifierVersion, OPS, Tok};

const ENCLOSURE_OPEN: [&str; 5] = ["(", "[", "[[", "{", "\u{2329}"];
const ENCLOSURE_CLOSE: [&str; 5] = [")", "]", "]]", "}", "\u{232a}"];

pub fn is_open(s: &str) -> bool {
    ENCLOSURE_OPEN.contains(&s)
}
pub fn close_index(s: &str) -> Option<usize> {
    ENCLOSURE_CLOSE.iter().position(|c| *c == s)
}
pub fn open_at(i: usize) -> &'static str {
    ENCLOSURE_OPEN[i]
}

/// The escaped symbols of the tokenizer, longest first (a stable sort, as
/// SymPy's `tokens_escape.sort(key=lambda x: -len(x))`).
fn escapes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = ENCLOSURE_OPEN.to_vec();
    out.extend(ENCLOSURE_CLOSE);
    for (_, _, ops) in OPS.iter() {
        for (k, _) in ops.iter() {
            // Unset needs a digit lookahead: =.5 is assignment to .5.
            if *k != "=." {
                out.push(k);
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    out
}

/// `(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)` at the start of `s`.
pub fn number_len(s: &[char]) -> usize {
    let digits = |from: usize| s[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let d = digits(0);
    if d > 0 {
        if s.get(d) == Some(&'.') {
            return d + 1 + digits(d + 1);
        }
        return d;
    }
    if s.first() == Some(&'.') {
        let f = digits(1);
        if f > 0 {
            return 1 + f;
        }
    }
    0
}

fn whitespace_sensitive(chars: &[char]) -> bool {
    matches!(
        chars,
        ['_'] | ['_', '.'] | ['_', '_'] | ['_', '_', '_'] | ['#'] | ['#', '#']
    )
}

fn emit_token(
    out: &mut Vec<Tok>,
    previous: &mut Option<(usize, usize)>,
    code: &[char],
    version: IdentifierVersion,
    start: usize,
    length: usize,
    token: Tok,
) {
    if let Some((from, end)) = *previous
        && end != start
    {
        let left = &code[from..end];
        let right = &code[start..start + length];
        let operand =
            |chars: &[char]| !super::parse::is_op_version(&Tok::S(chars.iter().collect()), version);
        if (whitespace_sensitive(right) && operand(left))
            || (whitespace_sensitive(left) && operand(right))
        {
            out.push(Tok::S("*".into()));
        }
    }
    out.push(token);
    *previous = Some((start, start + length));
}

/// `tokenizer.findall(code)`: every match, scanning left to right and
/// skipping characters no alternative matches. Preserve meaningful gaps as
/// explicit multiplication before discarding token spans.
fn findall(code: &[char], version: IdentifierVersion) -> Vec<Tok> {
    let escapes = escapes();
    let mut out = vec![];
    let mut previous = None;
    let mut i = 0;
    while i < code.len() {
        let rest = &code[i..];
        // Output references are atoms, including the no-argument Out[].
        // Count only adjacent percents; whitespace breaks a run.
        if rest[0] == '%' {
            let digits = rest[1..].iter().take_while(|c| c.is_ascii_digit()).count();
            let mut node = vec![Tok::S("Out".into())];
            let n = if digits > 0 {
                node.push(Tok::S(rest[1..=digits].iter().collect()));
                digits + 1
            } else {
                let count = rest.iter().take_while(|c| **c == '%').count();
                if count > 1 {
                    node.push(Tok::S(format!("-{count}")));
                }
                count
            };
            emit_token(&mut out, &mut previous, code, version, i, n, Tok::L(node));
            i += n;
            continue;
        }
        if rest.starts_with(&['=', '.']) && !rest.get(2).is_some_and(char::is_ascii_digit) {
            emit_token(
                &mut out,
                &mut previous,
                code,
                version,
                i,
                2,
                Tok::S("=.".into()),
            );
            i += 2;
            continue;
        }
        let mut n = version.prefix_len(rest);
        if n == 0 {
            n = number_len(rest);
        }
        if n == 0 {
            for e in &escapes {
                let ec: Vec<char> = e.chars().collect();
                if rest.starts_with(&ec) {
                    n = ec.len();
                    break;
                }
            }
        }
        if n == 0 && (rest[0] == ',' || rest[0] == '\n') {
            n = 1;
        }
        if n == 0 {
            i += 1;
            continue;
        }
        emit_token(
            &mut out,
            &mut previous,
            code,
            version,
            i,
            n,
            Tok::S(rest[..n].iter().collect()),
        );
        i += n;
    }
    out
}

fn find(hay: &[char], needle: &str) -> Option<usize> {
    let n: Vec<char> = needle.chars().collect();
    (0..=hay.len().saturating_sub(n.len()))
        .find(|&i| hay.len() >= n.len() && hay[i..i + n.len()] == n[..])
}

enum Split {
    Code(Vec<char>),
    Str(String),
}

/// `_from_mathematica_to_tokens`.
pub fn tokenize(code: &str) -> Result<Vec<Tok>, Fail> {
    tokenize_version(code, IdentifierVersion::default())
}

pub fn tokenize_version(code: &str, version: IdentifierVersion) -> Result<Vec<Tok>, Fail> {
    let mut code: Vec<char> = code.chars().collect();
    let mut splits = vec![];
    loop {
        let Some(start) = code.iter().position(|c| *c == '"') else {
            if !code.is_empty() {
                splits.push(Split::Code(code));
            }
            break;
        };
        // The first `"` after the opening one not preceded by a backslash
        // (inside the remainder).
        let rest = &code[start + 1..];
        let Some(m) = (0..rest.len()).find(|&j| rest[j] == '"' && (j == 0 || rest[j - 1] != '\\'))
        else {
            return Err(Fail::Syntax("mismatch in string \"  \" expression".into()));
        };
        let end = start + m + 1;
        if start > 0 {
            splits.push(Split::Code(code[..start].to_vec()));
        }
        let text: String = code[start + 1..end].iter().collect();
        splits.push(Split::Str(text.replace("\\\"", "\"")));
        code = code[end + 1..].to_vec();
    }
    let mut tokens = vec![];
    for split in splits {
        match split {
            Split::Str(s) => tokens.push(Tok::L(vec![Tok::S("_Str".into()), Tok::S(s)])),
            Split::Code(mut c) => {
                while let Some(start) = find(&c, "(*") {
                    let end = find(&c, "*)");
                    match end {
                        Some(end) if end >= start => {
                            c = [&c[..start], &c[end + 2..]].concat();
                        }
                        _ => return Err(Fail::Syntax("mismatch in comment (*  *) code".into())),
                    }
                }
                let matches = findall(&c, version);
                if !matches.is_empty() || c.iter().all(char::is_ascii) {
                    tokens.extend(matches);
                } else {
                    tokens.push(Tok::S(c.iter().collect()));
                }
            }
        }
    }
    while tokens.first().is_some_and(|t| t.is("\n")) {
        tokens.remove(0);
    }
    while tokens.last().is_some_and(|t| t.is("\n")) {
        tokens.pop();
    }
    // Default Mathematica contexts are aliases for unqualified names.
    // Foreign contexts remain part of the symbol's identity. Never rewrite
    // string tokens or unmatched whole-code fallbacks here.
    for token in &mut tokens {
        if let Tok::S(name) = token
            && let Some(short) = name
                .strip_prefix("System`")
                .or_else(|| name.strip_prefix("Global`"))
            && !short.is_empty()
            && version.is_literal(name)
        {
            *name = short.to_string();
        }
    }
    Ok(tokens)
}
