//! Native expression display. Neither the formatting choice nor truncation
//! changes the engine expression or the compatibility printers' settings.
use bela_core::{Compound, Expr, Func, Node, Number, Special};
use bela_polytools::prelude::NativeRootOrderContext;

use crate::pretty::symbology::tables::{SUB, SUP, greek, lookup};

pub mod functions;
use functions::Keyword;

#[cfg(test)]
mod tests;

const TERMS_SHOWN: usize = 12;
const DISPLAY_NODES: usize = 512;

const ADD: u8 = 1;
const MUL: u8 = 2;
const POW: u8 = 3;
const ATOM: u8 = 4;

struct Line {
    text: String,
    precedence: u8,
}

impl Line {
    fn new(text: impl Into<String>, precedence: u8) -> Self {
        Self {
            text: text.into(),
            precedence,
        }
    }

    fn in_context(self, precedence: u8) -> String {
        if self.precedence < precedence {
            format!("({})", self.text)
        } else {
            self.text
        }
    }
}

fn script(s: &str, table: &'static [(&'static str, &'static str)]) -> Option<String> {
    s.chars()
        .map(|ch| lookup(table, ch.encode_utf8(&mut [0; 4])))
        .collect()
}

fn symbol(name: &str) -> String {
    let (head, suffix) = name
        .split_once('_')
        .map_or((name, None), |(head, suffix)| (head, Some(suffix)));
    let head = greek(head).unwrap_or(head);
    match suffix {
        Some(s) => script(s, SUB).map_or_else(|| format!("{head}_{s}"), |s| format!("{head}{s}")),
        None => head.into(),
    }
}

fn root(e: &Expr) -> Option<(&Expr, &'static str)> {
    let Node::Pow([base, exponent]) = e.node() else {
        return None;
    };
    let Some(Number::Rational(r)) = exponent.as_number() else {
        return None;
    };
    match (r.numer().to_i64(), r.denom().to_i64()) {
        (Some(1), Some(2)) => Some((base, "√")),
        // `∛` reads as the real cube root, which `x**(1/3)` (the principal
        // power) is only for x >= 0: `(-8)**(1/3)` is 1 + i*sqrt(3), not -2.
        (Some(1), Some(3)) if bela_core::assume::facts(base).nonnegative() == Some(true) => {
            Some((base, "∛"))
        }
        _ => None,
    }
}

fn positive_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Symbol(_) | Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit) => true,
        Node::Number(Number::Integer(n)) => !n.is_negative(),
        Node::Number(Number::Float(n)) => !n.is_negative(),
        _ => false,
    }
}

fn comparison(k: Compound) -> Option<(&'static str, bool)> {
    use Compound::*;
    Some(match k {
        Equality => (" = ", false),
        Unequality => (" ≠ ", false),
        StrictLessThan => (" < ", false),
        LessThan => (" ≤ ", false),
        StrictGreaterThan => (" < ", true),
        GreaterThan => (" ≤ ", true),
        _ => return None,
    })
}

fn bound(e: &Expr) -> Option<(&Expr, &'static str, &Expr)> {
    let Node::Compound(k, args) = e.node() else {
        return None;
    };
    let [a, b] = args.as_ref() else {
        return None;
    };
    let (operator, reversed) = comparison(*k)?;
    if operator != " < " && operator != " ≤ " {
        return None;
    }
    if reversed {
        Some((b, operator, a))
    } else {
        Some((a, operator, b))
    }
}

struct LineStyle {
    remaining: usize,
    marked_constants: bool,
}

fn line(e: &Expr, budget: &mut LineStyle) -> Line {
    let Some(remaining) = budget.remaining.checked_sub(1) else {
        return Line::new("…", ATOM);
    };
    budget.remaining = remaining;
    use bela_core::dimension::units::{offset_view, temperature_difference_value, unit_label};
    if e.has_units() {
        if let Some(name) = unit_label(e) {
            return Line::new(name, ATOM);
        }
        if let Some((unit, _, magnitude)) = offset_view(e) {
            return Line::new(
                format!(
                    "{} {}",
                    line(magnitude, budget).in_context(MUL),
                    unit_label(unit).unwrap_or("?")
                ),
                MUL,
            );
        }
        if let Some(value) = temperature_difference_value(e) {
            return line(value, budget);
        }
    }
    if let Some((base, sign)) = root(e) {
        let value = line(base, budget).text;
        return Line::new(
            if positive_atom(base) {
                format!("{sign}{value}")
            } else {
                format!("{sign}({value})")
            },
            POW,
        );
    }
    match e.node() {
        Node::Symbol(s) if let Some(name) = s.scripted_name() => {
            Line::new(name.unicode().unwrap_or_else(|| name.source(None)), ATOM)
        }
        // A declared Greek name keeps the typed spelling, even though
        // the ASCII and Greek spellings have one mathematical identity.
        Node::Symbol(s) if s.declared_domain().is_some() && greek(s.name()).is_some() => {
            Line::new(s.name(), ATOM)
        }
        Node::Symbol(s) => {
            let mut text = symbol(s.name());
            if s.declared_domain().is_some() {
                let name = s.name();
                let literal_script =
                    !name.is_ascii() && name.chars().any(bela_core::symbol_scripts::is_script);
                let ambiguous_short_spelling = name.split_once('_').is_some_and(|(base, _)| {
                    // Bare glyphs denote scripts in math text. A short name
                    // with a noncanonical Greek base is still a literal name.
                    (text != name && bela_core::native_names::canonical_name(base) != base)
                        || (text == name
                            && !text.chars().all(|ch| ch == '_' || ch.is_alphanumeric()))
                });
                if literal_script || ambiguous_short_spelling {
                    text = format!("Symbol({})", crate::py_str_repr(name));
                }
            }
            Line::new(text, ATOM)
        }

        Node::Special(s) => Line::new(
            match s {
                Special::E if budget.marked_constants => "ℯ",
                Special::ImaginaryUnit if budget.marked_constants => "ⅈ",
                Special::Pi => "π",
                Special::Infinity => "∞",
                Special::NegativeInfinity => "−∞",
                Special::True | Special::False => s.name(),
                _ => bela_core::native_names::CONSTANTS
                    .iter()
                    .find_map(|(constant, name)| (constant == s).then_some(*name))
                    .unwrap_or_else(|| s.name()),
            },
            ATOM,
        ),
        Node::Number(_) => {
            let text = crate::to_str(e);
            let precedence = if text.contains('/') || text.starts_with('-') {
                MUL
            } else {
                ATOM
            };
            Line::new(text.replace('-', "−"), precedence)
        }
        Node::Add(terms) => {
            // Avoid asking the dialect printer to sort a sum we will not show.
            let ordered;
            let terms = if terms.len() > TERMS_SHOWN {
                terms.as_ref()
            } else {
                ordered = crate::terms_in_order(e, crate::PrintOrder::Default);
                &ordered
            };
            let mut text = String::new();
            let mut shown = 0;
            for term in terms.iter().take(TERMS_SHOWN) {
                if budget.remaining == 0 {
                    break;
                }
                let rendered = line(term, budget).in_context(ADD);
                if text.is_empty() {
                    text = rendered;
                } else if let Some(rest) = rendered.strip_prefix('−') {
                    text.push_str(" − ");
                    text.push_str(rest);
                } else {
                    text.push_str(" + ");
                    text.push_str(&rendered);
                }
                shown += 1;
            }
            if shown < terms.len() {
                if shown > 0 {
                    text.push_str(" + ");
                }
                text.push_str(&format!("… {} more terms", terms.len() - shown));
            }
            Line::new(text, ADD)
        }
        Node::Mul(factors) => {
            let negative = factors
                .first()
                .is_some_and(|e| e.as_number().is_some_and(Number::is_negative));
            let mut rendered = Vec::new();
            let mut units = Vec::new();
            let mut roots = Vec::new();
            let mut denom = Vec::new();
            // A rational coefficient splits around the other factors:
            // π/9 and 2·x/3, not 1/9·π.
            let fraction = match factors.first().and_then(Expr::as_number) {
                Some(Number::Rational(r)) => Some((r.numer().to_string(), r.denom().to_string())),
                _ => None,
            };
            if let Some((numerator, denominator)) = &fraction {
                let numerator = numerator.trim_start_matches('-');
                if numerator != "1" {
                    rendered.push(numerator.to_owned());
                }
                denom.push(denominator.clone());
            }
            for (i, factor) in factors.iter().enumerate() {
                if i == 0 && fraction.is_some() {
                    continue;
                }
                if budget.remaining == 0 {
                    rendered.push("…".into());
                    break;
                }
                if let Node::Pow([base, power]) = factor.node()
                    && power
                        .as_number()
                        .and_then(Number::as_integer)
                        .and_then(|n| n.to_i64())
                        == Some(-1)
                {
                    denom.push(line(base, budget).in_context(POW));
                } else if root(factor).is_some() {
                    roots.push(line(factor, budget).in_context(MUL));
                } else {
                    let mut part = line(factor, budget).in_context(MUL);
                    if i == 0 && negative {
                        part = part.trim_start_matches('−').to_owned();
                        if part == "1" {
                            continue;
                        }
                    }
                    if e.has_units()
                        && (unit_label(factor).is_some()
                            || matches!(factor.node(), Node::Pow([base, _]) if unit_label(base).is_some()))
                    {
                        units.push(part);
                    } else {
                        rendered.push(part);
                    }
                }
            }
            rendered.extend(roots);
            let mut text = if negative {
                "−".to_owned()
            } else {
                String::new()
            };
            if rendered.is_empty() && units.is_empty() {
                text.push('1');
            } else {
                text.push_str(&rendered.join("·"));
                if !units.is_empty() {
                    if !rendered.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&units.join("·"));
                }
            }
            match denom.len() {
                0 => (),
                1 => {
                    text.push('/');
                    text.push_str(&denom[0]);
                }
                _ => {
                    text.push_str("/(");
                    text.push_str(&denom.join("·"));
                    text.push(')');
                }
            }
            Line::new(text, MUL)
        }
        Node::Pow([base, exp]) => {
            let base = line(base, budget).in_context(ATOM);
            let shown = line(exp, budget);
            if exp.as_number().and_then(Number::as_integer).is_some()
                && let Some(sup) = script(&shown.text.replace('−', "-"), SUP)
            {
                return Line::new(format!("{base}{sup}"), POW);
            }
            Line::new(format!("{base}^{}", shown.in_context(ATOM)), POW)
        }
        Node::Compound(k, args)
            if let Some((sign, flip)) = comparison(*k)
                && let [a, b] = args.as_ref() =>
        {
            let (a, b) = if flip { (b, a) } else { (a, b) };
            Line::new(
                format!("{}{sign}{}", line(a, budget).text, line(b, budget).text),
                0,
            )
        }
        Node::Compound(Compound::And, args) if let [a, b] = args.as_ref() => {
            if let (Some((lo, lower, mid)), Some((other, upper, hi))) = (bound(a), bound(b)) {
                if mid == other {
                    return Line::new(
                        format!(
                            "{}{lower}{}{upper}{}",
                            line(lo, budget).text,
                            line(mid, budget).text,
                            line(hi, budget).text
                        ),
                        0,
                    );
                }
                if hi == lo {
                    return Line::new(
                        format!(
                            "{}{upper}{}{lower}{}",
                            line(other, budget).text,
                            line(hi, budget).text,
                            line(mid, budget).text
                        ),
                        0,
                    );
                }
            }
            Line::new(
                format!("({}) ∧ ({})", line(a, budget).text, line(b, budget).text),
                0,
            )
        }
        Node::Compound(Compound::CRootOf, args)
            if let [polynomial, _] = args.as_ref()
                && let Ok(index) = e.context().rootof_native_index(e) =>
        {
            Line::new(
                format!(
                    "PolynomialRoot({}, index={index})",
                    line(polynomial, budget).text
                ),
                ATOM,
            )
        }
        Node::Func(Func::Piecewise, args) => {
            let mut parts = Vec::new();
            for branch in args.iter().take(TERMS_SHOWN) {
                if budget.remaining == 0 {
                    break;
                }
                let [value, guard] = branch.args() else {
                    return Line::new(crate::to_str(e), ATOM);
                };
                let value = line(value, budget).text;
                let part = if matches!(guard.node(), Node::Special(Special::True)) {
                    format!("otherwise={value}")
                } else {
                    format!("({value}, {})", line(guard, budget).text)
                };
                parts.push(part);
            }
            if parts.len() < args.len() {
                parts.push(format!("… {} more branches", args.len() - parts.len()));
            }
            Line::new(format!("Piecewise({})", parts.join(", ")), ATOM)
        }
        Node::Func(f, args) => function_line(*f, args, budget),
        // Sets print as native Python, as native set objects do.
        Node::Compound(Compound::Interval, _) if let Some(iv) = e.context().iv(e) => {
            let infinite = |x: &Expr, s: Special| matches!(x.node(), Node::Special(k) if *k == s);
            let named = if iv.start.is_zero() && infinite(&iv.end, Special::Infinity) && iv.ro {
                Some(if iv.lo {
                    "PositiveReals"
                } else {
                    "NonNegativeReals"
                })
            } else if iv.end.is_zero() && infinite(&iv.start, Special::NegativeInfinity) && iv.lo {
                Some(if iv.ro {
                    "NegativeReals"
                } else {
                    "NonPositiveReals"
                })
            } else {
                None
            };
            if let Some(name) = named {
                return Line::new(name, ATOM);
            }
            let mut text = format!(
                "Interval({}, {}",
                line(&iv.start, budget).text,
                line(&iv.end, budget).text
            );
            if iv.lo {
                text.push_str(", left_open=True");
            }
            if iv.ro {
                text.push_str(", right_open=True");
            }
            text.push(')');
            Line::new(text, ATOM)
        }
        Node::Compound(Compound::Or, args) if args.len() >= 2 => {
            let parts = args
                .iter()
                .map(|a| format!("({})", line(a, budget).text))
                .collect::<Vec<_>>();
            Line::new(parts.join(" ∨ "), 0)
        }
        Node::Compound(Compound::Derivative, args) => match derivative(args, budget) {
            Some(text) => Line::new(text, ATOM),
            None => Line::new(crate::to_str(e).replace(['\n', '\r'], " "), ATOM),
        },
        Node::Compound(Compound::Subs, args)
            if let [d, old, new] = args.as_ref()
                && let Node::Compound(Compound::Derivative, dargs) = d.node()
                && let Some((name, variable, order)) = prime_form(dargs)
                && matches!(old.args(), [v] if v == variable)
                && let [point] = new.args() =>
        {
            Line::new(
                format!("{name}{}({})", primes(order), line(point, budget).text),
                ATOM,
            )
        }
        // A huge opaque or generic subtree is not sent to an unbounded
        // fallback printer. Normal-sized ones reuse their existing display.
        _ if display_is_large(e) => Line::new("…", ATOM),
        _ => Line::new(crate::to_str(e).replace(['\n', '\r'], " "), ATOM),
    }
}

/// The primes of an order-n derivative: f′, f″, f‴, f⁽⁴⁾.
fn primes(order: i64) -> String {
    match order {
        1 => "′".into(),
        2 => "″".into(),
        3 => "‴".into(),
        n => script(&format!("({n})"), SUP).unwrap_or_else(|| format!("^({n})")),
    }
}

/// `Derivative(f(x), x, x)` of a one-argument function application in its
/// own argument: the name, the argument and the total order, for f″(x).
fn prime_form(args: &[Expr]) -> Option<(String, &Expr, i64)> {
    let (body, counts) = args.split_first()?;
    let Node::Apply(head, fargs) = body.node() else {
        return None;
    };
    let [variable] = &fargs[..] else {
        return None;
    };
    let mut order = 0i64;
    for pair in counts {
        let [v, n] = pair.args() else {
            return None;
        };
        if v != variable {
            return None;
        }
        order = order.checked_add(
            n.as_number()
                .and_then(Number::as_integer)
                .and_then(|n| n.to_i64())
                .filter(|n| *n > 0)?,
        )?;
    }
    (order > 0).then(|| (symbol(head.name()), variable, order))
}

/// Native display of a derivative: f′(x), or `Derivative(e, x, order=2)`
/// (the native placeholder) when primes would not say which variable.
fn derivative(args: &[Expr], budget: &mut LineStyle) -> Option<String> {
    if let Some((name, variable, order)) = prime_form(args) {
        return Some(format!(
            "{name}{}({})",
            primes(order),
            line(variable, budget).text
        ));
    }
    let (body, counts) = args.split_first()?;
    let mut variables = Vec::new();
    let mut orders = Vec::new();
    for pair in counts {
        let [v, n] = pair.args() else {
            return None;
        };
        variables.push(line(v, budget).text);
        orders.push((n.is_one(), line(n, budget).text));
    }
    let mut text = format!(
        "Derivative({}, {}",
        line(body, budget).text,
        variables.join(", ")
    );
    if orders.iter().any(|(one, _)| !one) {
        let orders = orders.into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        if let [order] = orders.as_slice() {
            text.push_str(&format!(", order={order}"));
        } else {
            text.push_str(&format!(", order=({})", orders.join(", ")));
        }
    }
    text.push(')');
    Some(text)
}

/// A built-in function in native spelling: `ln(x)`, `|x|`,
/// `bessel_first_kind(x, order=2)`, `heaviside(x)`.
fn function_line(f: Func, args: &[Expr], budget: &mut LineStyle) -> Line {
    match (f, args) {
        (Func::Abs, [x]) => return Line::new(format!("|{}|", line(x, budget).text), ATOM),
        (Func::Heaviside, [x]) => {
            return Line::new(
                format!("heaviside({}, at_zero=1/2)", line(x, budget).text),
                ATOM,
            );
        }
        (Func::Airyaiprime | Func::Airybiprime, [x]) => {
            let name = if f == Func::Airyaiprime {
                "airy_ai"
            } else {
                "airy_bi"
            };
            return Line::new(format!("{name}′({})", line(x, budget).text), ATOM);
        }
        _ => (),
    }
    if args.len() <= TERMS_SHOWN
        && let Some(spelled) = functions::spelling(f, args)
    {
        let mut fields = spelled
            .positional
            .iter()
            .map(|x| line(x, budget).text)
            .collect::<Vec<_>>();
        for (name, value) in spelled.keywords {
            let text = match value {
                Keyword::Expr(x) => line(x, budget).text,
                Keyword::List(items) => format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|x| line(x, budget).text)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Keyword::SplitLists(l, r) => {
                    let mut list = |items: &[Expr]| {
                        items
                            .iter()
                            .map(|x| line(x, budget).text)
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    format!("([{}], [{}])", list(l), list(r))
                }
                Keyword::Pair(l, r) => {
                    format!("({}, {})", line(l, budget).text, line(r, budget).text)
                }
                Keyword::Bool(b) => (if b { "True" } else { "False" }).to_owned(),
                Keyword::Text(text) => format!("'{text}'"),
            };
            fields.push(format!("{name}={text}"));
        }
        return Line::new(format!("{}({})", spelled.name, fields.join(", ")), ATOM);
    }
    let name = functions::display_only(f)
        .or_else(|| functions::unary(f))
        .unwrap_or_else(|| bela_core::ext::func_name(f));
    let mut shown = Vec::new();
    for arg in args.iter().take(TERMS_SHOWN) {
        if budget.remaining == 0 {
            break;
        }
        shown.push(line(arg, budget).text);
    }
    if shown.len() < args.len() {
        shown.push(format!("… {} more arguments", args.len() - shown.len()));
    }
    Line::new(format!("{name}({})", shown.join(", ")), ATOM)
}

pub fn unicode(e: &Expr) -> String {
    unicode_line(e, false)
}

/// Single-line fallback when a two-dimensional pretty layout is too large.
pub fn abbreviated_pretty(e: &Expr) -> String {
    unicode_line(e, true)
}

fn unicode_line(e: &Expr, marked_constants: bool) -> String {
    line(
        e,
        &mut LineStyle {
            remaining: DISPLAY_NODES,
            marked_constants,
        },
    )
    .text
    .replace(['\n', '\r'], " ")
}

/// Count visits, not unique nodes: displayed occurrences in a shared DAG
/// still occupy space. Stop early before allocating a large layout.
pub fn display_is_large(e: &Expr) -> bool {
    let mut stack = vec![e];
    let mut remaining = DISPLAY_NODES;
    while let Some(node) = stack.pop() {
        if remaining == 0
            || node.args().len() + stack.len() >= remaining
            || matches!(node.node(), Node::Add(terms) if terms.len() > TERMS_SHOWN)
        {
            return true;
        }
        remaining -= 1;
        stack.extend(node.args());
    }
    false
}
