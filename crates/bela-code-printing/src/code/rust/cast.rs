//! The casts of `RustCodePrinter`: a product or sum with a float in it
//! has its integers cast to floats, and a comparison of an integer with
//! a non-integer casts both sides.
//!
//! SymPy rebuilds the expression with `TypeCast` wrappers (each
//! non-number argument, printed as itself, with ` as f64` for an
//! integer) and integer numbers as Floats, and prints the rebuilt
//! expression with `CodePrinter._print_Mul` or `StrPrinter._print_Add`.
//! An explicit cast binds above arithmetic; a transparent wrapper keeps
//! its expression's precedence. Wrappers sort as their expressions and do
//! not participate in power/sum decomposition. They are followed here
//! without building synthetic expression nodes.

use super::super::{CodePrinter, R};
use crate::assume::{Fact, ask};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Expr, Node};
use crate::number::Number;
use crate::order::{SortKeys, sympy_args};

/// An argument of the rebuilt expression.
enum Arg {
    /// A number (an integer one already a Float).
    Num(Expr),
    /// `TypeCast(e, real)`; `explicit` for an integer `e`.
    Cast(Expr, bool),
}

impl Arg {
    /// `_cast_to_float(e)`.
    fn of(e: &Expr) -> R<Arg> {
        if !crate::assume::is_number(e) {
            return Ok(Arg::Cast(e.clone(), ask(e, Fact::Integer) == Some(true)));
        }
        if ask(e, Fact::Integer) == Some(true) {
            return Ok(Arg::Num(super::function::float_of(e)?));
        }
        Ok(Arg::Num(e.clone()))
    }

    fn expr(&self) -> &Expr {
        match self {
            Arg::Num(e) | Arg::Cast(e, _) => e,
        }
    }

    /// Whether the argument is known commutative. A `TypeCast` shares
    /// its expression's assumptions as cached when it is made (after
    /// `is_real` and `is_integer`): a power's commutativity is only known
    /// when it is (extended) real or complex.
    fn commutes(&self) -> bool {
        match self {
            Arg::Cast(e, _) if matches!(e.node(), Node::Pow(_)) => {
                ask(e, Fact::ExtendedReal) == Some(true) || ask(e, Fact::Complex) == Some(true)
            }
            _ => true,
        }
    }
}

/// `any(arg.is_real and not arg.is_integer for arg in expr.args)`.
fn contains_floats(args: &[Expr]) -> bool {
    args.iter().any(|a| {
        (ask(a, Fact::Real) == Some(true) && ask(a, Fact::Integer) != Some(true))
            // In emitted Rust these powers use a floating-point method
            // even if symbolic assumptions do not prove a real result.
            || matches!(a.node(), Node::Pow([_, exponent])
                if matches!(exponent.as_number(), Some(Number::Rational(_)|Number::Float(_)))
                    && ask(exponent, Fact::Integer) != Some(true))
    })
}

/// The printed cast: `_print_TypeCast`.
fn print_cast(p: &mut CodePrinter, e: &Expr, explicit: bool, level: u32) -> R<String> {
    p.level += 1;
    // `as` must apply to the entire integer expression, not its last term.
    let s = if explicit {
        // Rust method calls/powers already bind tightly; sums and products
        // must be grouped before `as`.
        p.parenthesize(e, precedence::MUL + 1)
    } else if level == precedence::ADD {
        // Add's sign handling needs a leading minus, not `(-term)`.
        p.parenthesize_strict(e, level)
    } else {
        p.parenthesize(e, level)
    };
    p.level -= 1;
    let s = s?;
    Ok(if explicit { format!("{s} as f64") } else { s })
}

fn print_arg(p: &mut CodePrinter, a: &Arg, level: u32) -> R<String> {
    match a {
        Arg::Num(e) => p.parenthesize(e, level),
        Arg::Cast(e, explicit) => print_cast(p, e, *explicit, level),
    }
}

/// `_print_Mul`.
pub(super) fn mul(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let args = sympy_args(e);
    if !p.rust_float_arithmetic && !contains_floats(&args) {
        return super::super::base::mul(p, e);
    }
    let c = e.context();
    // `reduce(operator.mul, ...)`: the numbers multiplied together (a
    // Float times a power of the same base combines), the casts kept.
    let mut items: Vec<Arg> = Vec::with_capacity(args.len());
    let mut product: Option<Expr> = None;
    for a in &args {
        let minus_one = matches!(a.as_number(), Some(n) if n.is_minus_one());
        match if minus_one {
            Arg::Num(a.clone())
        } else {
            Arg::of(a)?
        } {
            Arg::Num(x) => {
                product = Some(match product {
                    Some(acc) => c.mul([acc, x])?,
                    None => x,
                })
            }
            cast => items.push(cast),
        }
    }
    if let Some(prod) = product.filter(|x| !matches!(x.as_number(), Some(n) if n.is_one())) {
        let factors = c.make_mul_args(&prod);
        items.splice(0..0, factors.into_iter().map(Arg::Num));
    }
    let prec = precedence::MUL;
    // `c, e = expr.as_coeff_Mul()`; a negative coefficient is negated.
    let mut sign = "";
    if let Some(i) = items
        .iter()
        .position(|a| matches!(a, Arg::Num(x) if x.as_number().is_some()))
        && let Some(n) = items[i].expr().as_number().cloned()
        && n.is_negative()
    {
        sign = "-";
        let neg = n.neg();
        if neg.is_one() {
            items.remove(i);
        } else {
            items[i] = Arg::Num(c.number(neg));
        }
    }
    if !p.s.order.args_factors() {
        // `as_ordered_factors`: the commutative part sorted, then the
        // others in order
        let (mut cpart, ncpart): (Vec<Arg>, Vec<Arg>) = items.into_iter().partition(Arg::commutes);
        let mut keys = SortKeys;
        cpart.sort_by_cached_key(|a| keys.key(a.expr()));
        cpart.extend(ncpart);
        items = cpart;
    }
    let mut num: Vec<Arg> = Vec::new();
    let mut den: Vec<Expr> = Vec::new();
    for item in items {
        if let Arg::Num(x) = &item
            && let Node::Pow([base, ex]) = x.node()
            && crate::assume::commutes(x)
            && let Some(n) = ex.as_number().filter(|n| n.is_exact() && n.is_negative())
        {
            if !n.is_minus_one() {
                den.push(c.raw_pow(base, &c.neg_(ex)));
            } else {
                den.push(c.pow_(base, &c.neg_(ex)));
            }
            continue;
        }
        num.push(item);
    }
    if num.is_empty() {
        num.push(Arg::Num(c.one()));
    }
    let num_str: Vec<String> = if num.len() == 1 && sign == "-" {
        vec![print_arg(
            p,
            &num[0],
            (precedence::POW + precedence::MUL) / 2,
        )?]
    } else {
        num.iter()
            .map(|a| print_arg(p, a, prec))
            .collect::<R<_>>()?
    };
    let den_str: Vec<String> = den
        .iter()
        .map(|x| p.parenthesize(x, prec))
        .collect::<R<_>>()?;
    Ok(match den.len() {
        0 => format!("{sign}{}", num_str.join("*")),
        1 => format!("{sign}{}/{}", num_str.join("*"), den_str[0]),
        _ => format!("{sign}{}/({})", num_str.join("*"), den_str.join("*")),
    })
}

/// `_print_Add`: the commutative casts first, in sort-key order (each is
/// a generator of its own), then the numbers, then the other casts (in
/// sort-key order of their non-commutative parts).
pub(super) fn add(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let args = sympy_args(e);
    if !p.rust_float_arithmetic && !contains_floats(&args) {
        return p.str_method("Add", e);
    }
    let mut casts: Vec<Arg> = Vec::new();
    let mut nc: Vec<Arg> = Vec::new();
    let mut nums: Vec<Expr> = Vec::new();
    for a in &args {
        match Arg::of(a)? {
            Arg::Num(x) => nums.push(x),
            cast if cast.commutes() => casts.push(cast),
            cast => nc.push(cast),
        }
    }
    let mut keys = SortKeys;
    casts.sort_by_cached_key(|a| keys.key(a.expr()));
    nc.sort_by_cached_key(|a| keys.key(a.expr()));
    if nums.len() > 1 {
        // their order among the other terms: no `1 - x` special case
        let c = e.context();
        let order = if casts.is_empty() && nc.is_empty() {
            None
        } else {
            Some((crate::order::MonomialOrder::Lex, false))
        };
        nums = crate::order::ordered_terms_with(&c.add(nums)?, order);
    }
    let terms = casts
        .into_iter()
        .chain(nums.into_iter().map(Arg::Num))
        .chain(nc);
    let mut l: Vec<String> = Vec::new();
    for term in terms {
        let mut t = match &term {
            Arg::Num(x) => p.print(x)?,
            Arg::Cast(x, explicit) => print_cast(p, x, *explicit, precedence::ADD)?,
        };
        let is_add = matches!(term.expr().node(), Node::Add(_)) && matches!(term, Arg::Num(_));
        let sign = if t.starts_with('-') && !is_add {
            t.remove(0);
            "-"
        } else {
            "+"
        };
        l.push(sign.into());
        let low = matches!(&term, Arg::Num(x) if precedence(x) < precedence::ADD);
        l.push(if low || is_add { format!("({t})") } else { t });
    }
    let first = l.remove(0);
    let sign = if first == "+" { "" } else { first.as_str() };
    Ok(format!("{sign}{}", l.join(" ")))
}

/// `_print_Relational`: both sides cast when exactly one is an integer.
pub(super) fn relational(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let (li, ri) = (
        ask(&a[0], Fact::Integer) == Some(true),
        ask(&a[1], Fact::Integer) == Some(true),
    );
    let op = super::super::python::rel_op(e);
    if li != ri {
        let (l, r) = (Arg::of(&a[0])?, Arg::of(&a[1])?);
        let side = |p: &mut CodePrinter, x: &Arg| match x {
            Arg::Num(x) => p.print(x),
            Arg::Cast(x, explicit) => print_cast(p, x, *explicit, precedence::RELATIONAL),
        };
        let explicit_left = matches!(l, Arg::Cast(_, true));
        let (mut l, r) = (side(p, &l)?, side(p, &r)?);
        // `n as f64 < x` is parsed as generic type arguments in Rust.
        if explicit_left && op == "<" {
            l = format!("({l})");
        }
        return Ok(format!("{l} {op} {r}"));
    }
    let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
    Ok(format!("{l} {op} {r}"))
}
