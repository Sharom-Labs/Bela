//! Rust frontend using the Rubi translator's Pratt grammar and FullForm IR.
use crate::term::Term as T;
fn app(h: &str, a: Vec<T>) -> T {
    T::app(h, a)
}
#[derive(Clone, Debug)]
struct Tok {
    s: String,
    kind: u8,
}

fn decode_string(contents: &str) -> String {
    let mut chars = contents.chars();
    let mut decoded = String::with_capacity(contents.len());
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            decoded.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => decoded.push('"'),
            Some('\\') => decoded.push('\\'),
            Some('n') => decoded.push('\n'),
            Some(other) => {
                decoded.push('\\');
                decoded.push(other);
            }
            None => decoded.push('\\'),
        }
    }
    decoded
}

pub fn parse(s: &str) -> Result<T, String> {
    parse_with_chains(s, false)
}

/// Preserve mixed comparisons as `Inequality` for notebook transcription.
/// Unlike reconstructing a chain from a nested AST, this does not conflate
/// an explicitly parenthesized comparison with a neighbouring edge.
pub fn parse_notebook(s: &str) -> Result<T, String> {
    parse_with_chains(s, true)
}

fn comparison(op: &str) -> Option<&'static str> {
    Some(match op {
        "<" => "Less",
        "<=" => "LessEqual",
        ">" => "Greater",
        ">=" => "GreaterEqual",
        "==" => "Equal",
        "!=" => "Unequal",
        _ => return None,
    })
}

/// Letter-like constant glyphs. They are aliases only as whole symbol names;
/// within an identifier their spelling is significant.
pub fn constant_letter(ch: char) -> Option<&'static str> {
    match ch {
        'π' => Some("Pi"),
        '\u{f74d}' => Some("E"),
        '\u{f74e}' | '\u{f74f}' => Some("I"),
        _ => None,
    }
}

fn parse_with_chains(s: &str, chains: bool) -> Result<T, String> {
    if s.len() > 1_000_000 {
        return Err("source size limit".into());
    }
    let b = s.as_bytes();
    let mut i = 0;
    let mut ts = Vec::new();
    while i < b.len() {
        if s[i..].chars().next().unwrap().is_whitespace() {
            i += s[i..].chars().next().unwrap().len_utf8();
            continue;
        }
        if s[i..].starts_with("(*") {
            let mut d = 1;
            i += 2;
            while i < b.len() && d > 0 {
                if s[i..].starts_with("(*") {
                    d += 1;
                    i += 2;
                } else if s[i..].starts_with("*)") {
                    d -= 1;
                    i += 2;
                } else {
                    i += s[i..].chars().next().unwrap().len_utf8();
                }
            }
            if d > 0 {
                return Err("unclosed comment".into());
            }
            continue;
        }
        let start = i;
        let mut kind = 0;
        if b[i] == b'"' {
            kind = 3;
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            if i >= b.len() {
                return Err("unclosed string".into());
            }
            i += 1;
        } else if b[i].is_ascii_digit()
            || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit))
        {
            kind = 1;
            i += 1;
            while i < b.len()
                && (b[i].is_ascii_digit() || (b[i] == b'.' && !s[i..].starts_with("..")))
            {
                i += 1;
            }
            if i < b.len() && b[i] == b'`' {
                i += 1;
                if i < b.len() && b[i] == b'`' {
                    i += 1;
                }
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
            }
            if s[i..].starts_with("*^") {
                i += 2;
                if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
        } else if s[i..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || ch == '$' || constant_letter(ch).is_some())
        {
            kind = 2;
            i += s[i..].chars().next().unwrap().len_utf8();
            while i < b.len() {
                let ch = s[i..].chars().next().unwrap();
                if !(ch.is_alphanumeric()
                    || ch == '$'
                    || ch == '`'
                    || constant_letter(ch).is_some())
                {
                    break;
                }
                i += ch.len_utf8();
            }
        } else {
            let op = [
                "<>", "===", "=!=", "...", "..", "::", "^:=", "/:", "//.", "//@", "//", "___",
                "[[", ":=", ":>", "->", "/;", "/.", "/@", "@@@", "@@", "@*", "==", "!=", "<=",
                ">=", "&&", "||", "__", "++", "+=", "^=",
            ]
            .into_iter()
            .find(|o| s[i..].starts_with(o));
            i += op.map_or_else(|| s[i..].chars().next().unwrap().len_utf8(), str::len);
        }
        let text = &s[start..i];
        let text = if kind == 2 {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => constant_letter(ch).unwrap_or(text),
                _ => text,
            }
        } else {
            text
        };
        ts.push(Tok {
            s: text.into(),
            kind,
        });
    }
    ts.push(Tok {
        s: String::new(),
        kind: 0,
    });
    if ts.len() == 1 {
        return Ok(T::Sym("Null".into()));
    }
    let mut depth = 0i32;
    for t in &ts {
        if t.kind == 0 {
            match t.s.as_str() {
                "[" | "{" | "(" => depth += 1,
                "[[" => depth += 2,
                "]" | "}" | ")" => depth -= 1,
                _ => {}
            }
            if depth > 128 {
                return Err("parser nesting limit".into());
            }
        }
    }
    let mut p = Parser { ts, i: 0, chains };
    let t = p.expr(0)?;
    if !p.peek().is_empty() {
        return Err(format!("unexpected {}", p.peek()));
    }
    Ok(t)
}
struct Parser {
    ts: Vec<Tok>,
    i: usize,
    chains: bool,
}
impl Parser {
    fn peek(&self) -> &str {
        &self.ts[self.i].s
    }
    fn next(&mut self) -> Tok {
        let t = self.ts[self.i].clone();
        if self.i + 1 < self.ts.len() {
            self.i += 1;
        }
        t
    }
    fn expect(&mut self, s: &str) -> Result<(), String> {
        if self.peek() != s {
            return Err(format!("expected {s}, got {}", self.peek()));
        }
        self.next();
        Ok(())
    }
    fn args(&mut self, end: &str) -> Result<Vec<T>, String> {
        let mut a = vec![];
        if self.peek() == end {
            self.next();
            return Ok(a);
        }
        loop {
            a.push(self.expr(0)?);
            if self.peek() == end {
                self.next();
                return Ok(a);
            }
            self.expect(",")?;
        }
    }
    fn expr(&mut self, min: u16) -> Result<T, String> {
        let tok = self.next();
        let mut left = match tok.kind {
            1 => T::Num(tok.s),
            2 => T::Sym(tok.s),
            3 => T::Str(decode_string(&tok.s[1..tok.s.len() - 1])),
            _ => match tok.s.as_str() {
                "(" => {
                    let e = self.expr(0)?;
                    self.expect(")")?;
                    e
                }
                "{" => app("List", self.args("}")?),
                "-" => app("Times", vec![T::Num("-1".into()), self.expr(480)?]),
                "+" => self.expr(480)?,
                "!" => app("Not", vec![self.expr(230)?]),
                "#" => {
                    let n = if self.ts[self.i].kind == 1 {
                        self.next().s
                    } else {
                        "1".into()
                    };
                    app("Slot", vec![T::Num(n)])
                }
                "_" | "__" | "___" => self.blank(&tok.s)?,
                _ => return Err(format!("unexpected token {}", tok.s)),
            },
        };
        loop {
            let op = self.peek().to_owned();
            if op == "'" && min <= 1000 {
                let mut n = 0;
                while self.peek() == "'" {
                    self.next();
                    n += 1;
                }
                left = T::App(
                    Box::new(app("Derivative", vec![T::Num(n.to_string())])),
                    vec![left],
                );
                continue;
            }
            if op == "!" && min <= 610 {
                self.next();
                left = app("Factorial", vec![left]);
                continue;
            }
            if op == "[" && min <= 1000 {
                self.next();
                left = T::App(Box::new(left), self.args("]")?);
                continue;
            }
            if op == "[[" && min <= 1000 {
                self.next();
                let mut a = vec![left];
                a.extend(self.args("]")?);
                self.expect("]")?;
                left = app("Part", a);
                continue;
            }
            if ["_", "__", "___"].contains(&op.as_str()) && min <= 700 {
                self.next();
                left = app("Pattern", vec![left, self.blank(&op)?]);
                continue;
            }
            if op == "." && left.contains_pattern() {
                self.next();
                left = app("Optional", vec![left]);
                continue;
            }
            if op == "&" && min <= 90 {
                self.next();
                left = app("Function", vec![left]);
                continue;
            }
            if op == "++" && min <= 660 {
                self.next();
                let add = app("Plus", vec![left.clone(), T::Num("1".into())]);
                left = app("Set", vec![left, add]);
                continue;
            }
            if ["..", "..."].contains(&op.as_str()) && min <= 170 {
                self.next();
                left = app(
                    if op == ".." {
                        "Repeated"
                    } else {
                        "RepeatedNull"
                    },
                    vec![left],
                );
                continue;
            }
            if op == "::" && min <= 750 {
                self.next();
                let tag = self.next();
                left = app("MessageName", vec![left, T::Str(tag.s)]);
                continue;
            }
            // Tilde application binds between prefix application (@) and
            // Map (/@). Parse the head and RHS above that precedence so
            // repeated tilde applications associate to the left.
            if op == "~" {
                const TILDE: u16 = 630;
                if min > TILDE {
                    break;
                }
                self.next();
                let head = self.expr(TILDE + 1)?;
                self.expect("~")?;
                let rhs = self.expr(TILDE + 1)?;
                left = T::App(Box::new(head), vec![left, rhs]);
                continue;
            }
            let (prec, h, right) = match op.as_str() {
                ";" => (10, "CompoundExpression", false),
                "=" => (40, "Set", true),
                ":=" => (40, "SetDelayed", true),
                "^=" => (40, "UpSet", true),
                "^:=" => (40, "UpSetDelayed", true),
                "/:" => (40, "TagSet", true),
                "+=" => (40, "AddTo", true),
                "//" => (70, "PostfixApply", false),
                "->" => (120, "Rule", true),
                ":>" => (120, "RuleDelayed", true),
                "/;" => (130, "Condition", false),
                ":" => (150, "PatternOrOptional", true),
                "/." => (110, "ReplaceAll", false),
                "//." => (110, "ReplaceRepeated", false),
                "<>" => (600, "StringJoin", false),
                "|" => (160, "Alternatives", false),
                "?" => (680, "PatternTest", false),
                "===" => (290, "SameQ", false),
                "=!=" => (290, "UnsameQ", false),
                "||" => (213, "Or", false),
                "&&" => (216, "And", false),
                "==" => (290, "Equal", false),
                "!=" => (290, "Unequal", false),
                "<" => (290, "Less", false),
                ">" => (290, "Greater", false),
                "<=" => (290, "LessEqual", false),
                ">=" => (290, "GreaterEqual", false),
                "+" => (310, "Plus", false),
                "-" => (310, "Subtract", false),
                "*" => (400, "Times", false),
                "/" => (470, "Divide", false),
                "^" => (590, "Power", true),
                "/@" => (620, "Map", true),
                "//@" => (620, "MapAll", true),
                "@@@" => (620, "MapApply", true),
                "@*" => (625, "Composition", false),
                "@@" => (620, "Apply", true),
                "@" => (640, "Prefix", true),
                "." => (490, "Dot", false),
                _ => {
                    if self.ts[self.i].kind > 0 || ["(", "{", "#"].contains(&op.as_str()) {
                        (400, "ImplicitTimes", false)
                    } else {
                        break;
                    }
                }
            };
            if prec < min {
                break;
            }
            if h != "ImplicitTimes" {
                self.next();
            }
            let rhs =
                if h == "CompoundExpression" && ["", "]", "}", ")", ","].contains(&self.peek()) {
                    T::Sym("Null".into())
                } else {
                    self.expr(if right { prec } else { prec + 1 })?
                };
            if self.chains && comparison(&op).is_some() {
                let mut edges = vec![T::Sym(h.into())];
                let mut values = vec![left, rhs];
                while let Some(next) = comparison(self.peek()) {
                    self.next();
                    edges.push(T::Sym(next.into()));
                    values.push(self.expr(prec + 1)?);
                }
                left = if edges.iter().all(|edge| edge.sym() == Some(h)) {
                    app(h, values)
                } else {
                    let first = values.remove(0);
                    let mut args = vec![first];
                    for (edge, value) in edges.into_iter().zip(values) {
                        args.extend([edge, value]);
                    }
                    app("Inequality", args)
                };
                continue;
            }
            left = match h {
                "Subtract" => app(
                    "Plus",
                    vec![left, app("Times", vec![T::Num("-1".into()), rhs])],
                ),
                "Divide" => app(
                    "Times",
                    vec![left, app("Power", vec![rhs, T::Num("-1".into())])],
                ),
                "PatternOrOptional" => app(
                    if left.sym().is_some() {
                        "Pattern"
                    } else {
                        "Optional"
                    },
                    vec![left, rhs],
                ),
                "TagSet" if rhs.is("Set") || rhs.is("SetDelayed") => app(
                    if rhs.is("Set") {
                        "TagSet"
                    } else {
                        "TagSetDelayed"
                    },
                    vec![left, rhs.args()[0].clone(), rhs.args()[1].clone()],
                ),
                "MapApply" => app(
                    "Apply",
                    vec![left, rhs, app("List", vec![T::Num("1".into())])],
                ),
                "Prefix" => T::App(Box::new(left), vec![rhs]),
                "PostfixApply" => T::App(Box::new(rhs), vec![left]),
                "ImplicitTimes" => app("Times", vec![left, rhs]),
                "AddTo" => app("Set", vec![left.clone(), app("Plus", vec![left, rhs])]),
                _ if [
                    "Alternatives",
                    "And",
                    "Or",
                    "SameQ",
                    "UnsameQ",
                    "Equal",
                    "Less",
                    "Greater",
                    "LessEqual",
                    "GreaterEqual",
                ]
                .contains(&h)
                    && left.is(h) =>
                {
                    let mut xs = left.args().to_vec();
                    xs.push(rhs);
                    app(h, xs)
                }
                _ => app(h, vec![left, rhs]),
            };
        }
        Ok(left)
    }
    fn blank(&mut self, op: &str) -> Result<T, String> {
        let a = if self.ts[self.i].kind == 2 {
            vec![T::Sym(self.next().s)]
        } else {
            vec![]
        };
        Ok(app(
            match op {
                "__" => "BlankSequence",
                "___" => "BlankNullSequence",
                _ => "Blank",
            },
            a,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{T, parse, parse_notebook};

    #[test]
    fn incomplete_fullform_strings_are_also_rejected() {
        for source in ["\"abc", "\"abc\\", "\"abc\\\""] {
            assert_eq!(crate::term::parse(source), Err("unclosed string".into()));
        }
    }

    #[test]
    fn strings_need_a_closing_quote_even_after_an_escape() {
        for reader in [parse, parse_notebook] {
            for source in ["\"abc", "\"abc\\", "\"abc\\\""] {
                assert_eq!(reader(source), Err("unclosed string".into()));
            }
            assert_eq!(reader(r#""a\"b\\""#), Ok(T::Str("a\"b\\".into())));
            assert_eq!(reader(r#""a\nb""#), Ok(T::Str("a\nb".into())));
            assert_eq!(reader(r#""a\\nb""#), Ok(T::Str(r"a\nb".into())));
        }
    }
}

#[cfg(test)]
mod postfix_tests {
    use super::parse_notebook;

    #[test]
    fn postfix_application_is_left_associated_with_low_precedence() {
        for (source, expected) in [
            (
                "a = 2 + 3 // f // g; b",
                "CompoundExpression[Set[a,g[f[Plus[2,3]]]],b]",
            ),
            ("2 // #^2 &", "Function[Power[Slot[1],2]][2]"),
            ("a /. r // f", "f[ReplaceAll[a,r]]"),
            ("a //. r", "ReplaceRepeated[a,r]"),
            ("f //@ a + b", "Plus[MapAll[f,a],b]"),
        ] {
            assert_eq!(parse_notebook(source).unwrap().to_string(), expected);
        }
    }
}
