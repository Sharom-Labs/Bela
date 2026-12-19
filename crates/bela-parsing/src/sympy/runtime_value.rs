//! Python literal containers around SymPy-syntax scalar expressions.
//! The expression-only parser retains its existing return contract.
use super::{
    Fail, ParsedValue,
    lexer::{self, Tok},
    parser,
};
use crate::{Context, Expr};

#[derive(Debug)]
pub enum RuntimeValue {
    Expr(Expr),
    Bool(bool),
    None,
    Str(String),
    List(Vec<Self>),
    Tuple(Vec<Self>),
    Set(Vec<Self>),
    Dict(Vec<(Self, Self)>),
}

pub fn parse_runtime_value(c: &Context, source: &str) -> Result<RuntimeValue, Fail> {
    parse_runtime_value_for(c, source, bela_core::cpython::minor())
}

fn parse_runtime_value_for(c: &Context, source: &str, minor: u8) -> Result<RuntimeValue, Fail> {
    let tokens = lexer::tokenize(&source.replace('\n', ""))?;
    super::check_sympy_tokens(&tokens)?;
    // 3.11's Python tokenizer counts nesting without matching delimiter
    // kinds, and even an extra closer leaves it in a multi-line statement.
    if minor == 11 && tokens.iter().map(depth_change).sum::<i32>() != 0 {
        return Err(token_eof(source, "EOF in multi-line statement", 2));
    }
    let mut delimiters = Vec::new();
    for token in &tokens {
        match token {
            Tok::Op(open @ ("(" | "[" | "{")) => delimiters.push(*open),
            Tok::Op(close @ (")" | "]" | "}")) => {
                let Some(open) = delimiters.pop() else {
                    return Err(Fail::Syntax(format!("unmatched '{close}'")));
                };
                if !matches!((open, *close), ("(", ")") | ("[", "]") | ("{", "}")) {
                    return Err(Fail::Syntax("invalid syntax".into()));
                }
            }
            _ => {}
        }
    }
    if !delimiters.is_empty() {
        return Err(token_eof(
            source,
            "unexpected EOF in multi-line statement",
            1,
        ));
    }
    parse(c, &tokens, 0)
}

fn token_eof(source: &str, message: &str, line: usize) -> Fail {
    Fail::Core(crate::Error::Sympify(format!(
        "Sympify of expression 'could not parse '{source}'' failed, because of exception being raised:\nTokenError: ('{message}', ({line}, 0))"
    )))
}

fn depth_change(tok: &Tok) -> i32 {
    match tok {
        Tok::Op("(" | "[" | "{") => 1,
        Tok::Op(")" | "]" | "}") => -1,
        _ => 0,
    }
}
fn split<'a>(tokens: &'a [Tok], separator: &str) -> (Vec<&'a [Tok]>, bool) {
    let (mut depth, mut start) = (0, 0);
    let mut pieces = vec![];
    for (i, tok) in tokens.iter().enumerate() {
        if depth == 0 && matches!(tok, Tok::Op(op) if *op == separator) {
            pieces.push(&tokens[start..i]);
            start = i + 1;
        } else {
            depth += depth_change(tok);
        }
    }
    let separated = !pieces.is_empty();
    if start < tokens.len() {
        pieces.push(&tokens[start..]);
    }
    (pieces, separated)
}
fn enclosed(tokens: &[Tok]) -> bool {
    let mut depth = 0;
    for (i, tok) in tokens.iter().enumerate() {
        depth += depth_change(tok);
        if depth == 0 {
            return i + 1 == tokens.len();
        }
    }
    false
}
fn parse(c: &Context, tokens: &[Tok], nesting: usize) -> Result<RuntimeValue, Fail> {
    if nesting > 200 {
        return Err(Fail::Syntax("too many nested parentheses".into()));
    }
    if let [Tok::Str(s)] = tokens {
        return Ok(RuntimeValue::Str(s.clone()));
    }
    if let [Tok::Name(s)] = tokens {
        match s.as_str() {
            "True" => return Ok(RuntimeValue::Bool(true)),
            "False" => return Ok(RuntimeValue::Bool(false)),
            "None" => return Ok(RuntimeValue::None),
            _ => {}
        }
    }
    if let [
        Tok::Op(open @ ("[" | "(" | "{")),
        inner @ ..,
        Tok::Op(close),
    ] = tokens
        && matches!((*open, *close), ("[", "]") | ("(", ")") | ("{", "}"))
        && enclosed(tokens)
    {
        let (parts, comma) = split(inner, ",");
        if *open == "(" && !comma && !inner.is_empty() {
            return parse(c, inner, nesting + 1);
        }
        if *open == "{" && (inner.is_empty() || parts.iter().any(|p| split(p, ":").1)) {
            let mut pairs = vec![];
            for part in parts {
                let (kv, colon) = split(part, ":");
                if !colon || kv.len() != 2 {
                    return Err(Fail::Syntax("invalid syntax".into()));
                }
                pairs.push((parse(c, kv[0], nesting + 1)?, parse(c, kv[1], nesting + 1)?));
            }
            return Ok(RuntimeValue::Dict(pairs));
        }
        let values = parts
            .into_iter()
            .map(|p| parse(c, p, nesting + 1))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(match *open {
            "[" => RuntimeValue::List(values),
            "(" => RuntimeValue::Tuple(values),
            _ => RuntimeValue::Set(values),
        });
    }
    let (parts, comma) = split(tokens, ",");
    if comma {
        return Ok(RuntimeValue::Tuple(
            parts
                .into_iter()
                .map(|p| parse(c, p, nesting + 1))
                .collect::<Result<Vec<_>, _>>()?,
        ));
    }
    parser::Parser::new(c, tokens.to_vec())
        .parse()
        .map(RuntimeValue::Expr)
}

/// Literal support is additive: scalar consumers can retain ParsedValue.
impl From<ParsedValue> for RuntimeValue {
    fn from(value: ParsedValue) -> Self {
        match value {
            ParsedValue::Expr(e) => Self::Expr(e),
            ParsedValue::Bool(b) => Self::Bool(b),
            ParsedValue::None => Self::None,
        }
    }
}

#[cfg(test)]
#[path = "runtime_value/tests.rs"]
mod tests;
