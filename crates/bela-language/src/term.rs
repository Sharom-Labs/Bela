//! The intermediate representation: Wolfram Language FullForm terms.
//!
//! `just/rubi/rubi_parse.py` translates Rubi's Mathematica sources into FullForm
//! text (`Head[arg, ...]`, numbers, symbols, strings), one rule per line.
//! This module reads that text back. Terms are plain trees; the rule
//! compiler turns them into patterns and evaluable right-hand sides.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Term {
    /// An integer or decimal literal, as written (`-3`, `12`, `1.5`).
    Num(String),
    Sym(String),
    /// A native symbol whose identity cannot be represented by a language name.
    NativeSymbol(bela_core::Expr),
    Str(String),
    App(Box<Term>, Vec<Term>),
}

impl Term {
    pub fn app(head: &str, args: Vec<Term>) -> Term {
        Term::App(Box::new(Term::Sym(head.into())), args)
    }

    /// The head's name when it is a symbol.
    pub fn head(&self) -> Option<&str> {
        match self {
            Term::App(h, _) => match &**h {
                Term::Sym(s) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn args(&self) -> &[Term] {
        match self {
            Term::App(_, a) => a,
            _ => &[],
        }
    }

    pub fn is(&self, head: &str) -> bool {
        self.head() == Some(head)
    }

    pub fn sym(&self) -> Option<&str> {
        match self {
            Term::Sym(s) => Some(s),
            _ => None,
        }
    }

    /// Pre-order walk.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Term)) {
        f(self);
        if let Term::App(h, a) = self {
            h.walk(f);
            for x in a {
                x.walk(f);
            }
        }
    }

    /// The three operands in a unary Wolfram derivative application.
    pub fn unary_derivative(&self) -> Option<(&Term, &Term, &Term)> {
        let Self::App(head, args) = self else {
            return None;
        };
        let Self::App(d, functions) = head.as_ref() else {
            return None;
        };
        match (
            d.is("Derivative"),
            d.args(),
            functions.as_slice(),
            args.as_slice(),
        ) {
            (true, [order], [function], [argument]) => Some((order, function, argument)),
            _ => None,
        }
    }

    pub fn contains_pattern(&self) -> bool {
        match self {
            Term::App(h, a) => {
                matches!(self.head(), Some("Pattern" | "Blank" | "Optional"))
                    || a.iter().any(Term::contains_pattern)
                    || h.contains_pattern()
            }
            _ => false,
        }
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Num(s) | Term::Sym(s) => f.write_str(s),
            Term::NativeSymbol(e) => write!(f, "{e}"),
            Term::Str(s) => write!(f, "{s:?}"),
            Term::App(h, a) => super::with_stack(|| {
                write!(f, "{h}[")?;
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{x}")?;
                }
                f.write_str("]")
            }),
        }
    }
}

/// Parse one FullForm term.
pub fn parse(s: &str) -> Result<Term, String> {
    let b = s.as_bytes();
    let mut i = 0;
    let t = parse_at(b, &mut i)?;
    skip_ws(b, &mut i);
    if i != b.len() {
        return Err(format!("trailing input at {i}: {}", &s[i..]));
    }
    Ok(t)
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b[*i].is_ascii_whitespace() {
        *i += 1;
    }
}

fn parse_at(b: &[u8], i: &mut usize) -> Result<Term, String> {
    skip_ws(b, i);
    let start = *i;
    let mut t = if *i < b.len() && b[*i] == b'"' {
        *i += 1;
        let s = *i;
        while *i < b.len() && b[*i] != b'"' {
            *i += if b[*i] == b'\\' { 2 } else { 1 };
        }
        if *i >= b.len() {
            return Err("unclosed string".into());
        }
        let text = String::from_utf8_lossy(&b[s..*i]).into_owned();
        *i += 1;
        Term::Str(text)
    } else if *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'-' || b[*i] == b'.') {
        *i += 1;
        while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.') {
            *i += 1;
        }
        Term::Num(String::from_utf8_lossy(&b[start..*i]).into_owned())
    } else {
        while *i < b.len() && (b[*i].is_ascii_alphanumeric() || b[*i] == b'$' || b[*i] == b'`') {
            *i += 1;
        }
        if *i == start {
            return Err(format!("unexpected input at {start}"));
        }
        Term::Sym(String::from_utf8_lossy(&b[start..*i]).into_owned())
    };
    while *i < b.len() && b[*i] == b'[' {
        *i += 1;
        let mut args = Vec::new();
        skip_ws(b, i);
        if *i < b.len() && b[*i] == b']' {
            *i += 1;
        } else {
            loop {
                args.push(parse_at(b, i)?);
                skip_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b']') => {
                        *i += 1;
                        break;
                    }
                    _ => return Err(format!("expected , or ] at {}", *i)),
                }
            }
        }
        t = Term::App(Box::new(t), args);
    }
    Ok(t)
}

/// The left-hand side of a definition `SetDelayed[lhs,rhs]`, and the text of
/// its right-hand side.
pub fn parse_definition(s: &str) -> Result<(Term, &str), String> {
    let inner = s
        .trim()
        .strip_prefix("SetDelayed[")
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("no definition: {s}"))?;
    let b = inner.as_bytes();
    let mut i = 0;
    let lhs = parse_at(b, &mut i)?;
    skip_ws(b, &mut i);
    match b.get(i) {
        Some(b',') => Ok((lhs, &inner[i + 1..])),
        _ => Err(format!("expected , at {i}")),
    }
}

/// Parse a generated file: one term per line, `(* ... *)` lines skipped.
pub fn parse_lines(src: &str) -> Result<Vec<Term>, String> {
    src.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("(*"))
        .map(parse)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let s =
            "SetDelayed[Int[Times[Optional[Pattern[u,Blank[]]],x],Pattern[x,Blank[Symbol]]],-1]";
        assert_eq!(parse(s).unwrap().to_string(), s);
        let (lhs, rhs) = parse_definition(s).unwrap();
        assert_eq!(format!("SetDelayed[{lhs},{rhs}]"), s);
        assert!(lhs.contains_pattern() && !parse(rhs).unwrap().contains_pattern());
    }
}
