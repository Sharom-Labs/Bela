//! Readable Python for ordinary native expressions, with the exact
//! constructor printer as the fallback for held or unusual syntax.
use super::{Ctx, Expr, Node, Number, Result, functions, repr, same};
use bela_core::order::{ordered_terms, sympy_args};
use bela_printing::lambdify::is_safe_ident;

const ADD: u8 = 1;
const MUL: u8 = 2;
const SIGN: u8 = 3;
const POW: u8 = 4;
const ATOM: u8 = 5;

struct Source {
    text: String,
    precedence: u8,
}

impl Source {
    fn new(text: String, precedence: u8) -> Self {
        Self { text, precedence }
    }

    fn child(self, minimum: u8) -> String {
        if self.precedence < minimum {
            format!("({})", self.text)
        } else {
            self.text
        }
    }
}

pub(super) fn to_python(c: &Ctx<'_>, expression: &Expr) -> Result<String> {
    if matches!(expression.as_number(), Some(Number::Integer(_))) {
        return repr(c, expression);
    }
    text(c, expression)
}

fn text(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    Ok(render(c, e)?.text)
}

fn operand(c: &Ctx<'_>, e: &Expr, minimum: u8) -> Result<String> {
    Ok(render(c, e)?.child(minimum))
}

fn render(c: &Ctx<'_>, e: &Expr) -> Result<Source> {
    bela_core::recursion::nested(|| render_inner(c, e))?
}

fn source_identifier(name: &str) -> bool {
    // Restrict literal Unicode identifiers to the basic Greek letters; for
    // other names the constructor form avoids Python source normalization.
    name.chars()
        .all(|ch| ch.is_ascii() || matches!(ch, '\u{391}'..='\u{3a9}' | '\u{3b1}'..='\u{3c9}'))
        && is_safe_ident(name)
}

fn render_inner(c: &Ctx<'_>, e: &Expr) -> Result<Source> {
    let cx = c.core;
    if !e.needs_host() {
        if let Some(name) = e.native_symbol_name()
            && source_identifier(name)
        {
            return Ok(Source::new(name.to_owned(), ATOM));
        }
        match e.node() {
            Node::Number(Number::Integer(n)) => {
                return Ok(Source::new(
                    n.to_string(),
                    if n.is_negative() { SIGN } else { ATOM },
                ));
            }
            Node::Add(_) => {
                let args = ordered_terms(e);
                if let [first, rest @ ..] = args.as_slice()
                    && same(
                        rest.iter()
                            .try_fold(first.clone(), |a, b| cx.add([a, b.clone()])),
                        e,
                    )
                {
                    let mut parts = vec![operand(c, first, ADD)?];
                    for term in rest {
                        parts.push(operand(c, term, ADD + 1)?);
                    }
                    return Ok(Source::new(parts.join(" + "), ADD));
                }
            }
            Node::Mul(_) => {
                let (num, den) = cx.fraction(e, false);
                if !den.is_one() && num != *e && den != *e && same(cx.div(&num, &den), e) {
                    return Ok(Source::new(
                        format!("{}/{}", operand(c, &num, MUL)?, operand(c, &den, MUL + 1)?),
                        MUL,
                    ));
                }
                let args = sympy_args(e);
                if let [first, rest @ ..] = args.as_slice()
                    && same(
                        rest.iter()
                            .try_fold(first.clone(), |a, b| cx.mul([a, b.clone()])),
                        e,
                    )
                {
                    let mut parts = vec![operand(c, first, MUL)?];
                    for factor in rest {
                        parts.push(operand(c, factor, MUL + 1)?);
                    }
                    return Ok(Source::new(parts.join("*"), MUL));
                }
            }
            Node::Pow([base, exponent]) if same(cx.pow(base, exponent), e) => {
                // Two bare Python integers with a negative exponent would
                // evaluate in Python to a float, not to an exact rational.
                let wrap = base.as_number().and_then(Number::as_integer).is_some()
                    && exponent
                        .as_number()
                        .and_then(Number::as_integer)
                        .is_some_and(|n| n.is_negative());
                let base = if wrap {
                    format!("Expression({})", text(c, base)?)
                } else {
                    operand(c, base, POW + 1)?
                };
                return Ok(Source::new(
                    format!("{base}**{}", operand(c, exponent, SIGN)?),
                    POW,
                ));
            }
            Node::Apply(h, args)
                if h.native_declaration().is_some()
                    && source_identifier(h.name())
                    && same(cx.apply(h, args), e) =>
            {
                let args = args
                    .iter()
                    .map(|arg| text(c, arg))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Source::new(
                    format!("{}({})", h.name(), args.join(", ")),
                    ATOM,
                ));
            }
            Node::Func(f, args) => {
                return Ok(Source::new(
                    functions::function_with(c, e, *f, args, text)?,
                    ATOM,
                ));
            }
            _ => {}
        }
    }
    let exact = repr(c, e)?;
    let precedence = if exact.starts_with('-') { SIGN } else { ATOM };
    Ok(Source::new(exact, precedence))
}
