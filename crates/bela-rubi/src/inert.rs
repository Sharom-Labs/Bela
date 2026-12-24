//! Canonical forms of inert trig integrands: which of the six functions the
//! sine, tangent, and cosecant rules expect, and the quarter-period shift
//! that turns cosine, cotangent, and secant integrands into them.
use bela_core::{Context, Expr, Func, Node};

use crate::Fail;
use crate::eval::{free_of, int_of};
use crate::trig::inert;

const SIN: &str = "Rubi`sin";
const COS: &str = "Rubi`cos";
const TAN: &str = "Rubi`tan";
const COT: &str = "Rubi`cot";
const SEC: &str = "Rubi`sec";
const CSC: &str = "Rubi`csc";

/// The inert head of `u`, if `u` is one application of it.
pub(crate) fn inert_head(u: &Expr) -> Option<(&'static str, &Expr)> {
    let Node::Apply(head, args) = u.node() else {
        return None;
    };
    let name = [SIN, COS, TAN, COT, SEC, CSC]
        .into_iter()
        .find(|name| *name == head.name())?;
    (args.len() == 1).then(|| (name, &args[0]))
}

fn map(
    c: &Context,
    u: &Expr,
    x: &Expr,
    f: &impl Fn(&str, &Expr) -> Result<Option<Expr>, Fail>,
) -> Result<Expr, Fail> {
    if free_of(u, x) {
        return Ok(u.clone());
    }
    if let Some((name, arg)) = inert_head(u)
        && let Some(new) = f(name, arg)?
    {
        return Ok(new);
    }
    let args = u
        .args()
        .iter()
        .map(|a| map(c, a, x, f))
        .collect::<Result<Vec<_>, _>>()?;
    if args.as_slice() == u.args() {
        Ok(u.clone())
    } else {
        c.rebuild(u.node(), args).map_err(Fail::Engine)
    }
}

/// Moves every argument by a quarter period. All six identities, such as
/// `cos(z) = sin(z + pi/2)`, hold for complex `z`, so the value of every
/// subexpression, and with it every branch, stays the same.
pub(crate) fn quarter_shift(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    let half_pi = c
        .mul(vec![
            c.special(bela_core::Special::Pi),
            c.rational(1, 2).map_err(Fail::Engine)?,
        ])
        .map_err(Fail::Engine)?;
    map(c, u, x, &|name, arg| {
        let arg = c
            .add(vec![arg.clone(), half_pi.clone()])
            .map_err(Fail::Engine)?;
        let (name, negative) = match name {
            COS => (SIN, false),
            SIN => (COS, true),
            COT => (TAN, true),
            TAN => (COT, true),
            SEC => (CSC, false),
            _ => (SEC, true),
        };
        let new = inert(c, name, &arg)?;
        Ok(Some(if negative {
            crate::eval::neg(c, &new)?
        } else {
            new
        }))
    })
}

fn heads(u: &Expr, x: &Expr, found: &mut Vec<&'static str>) {
    if free_of(u, x) {
        return;
    }
    if let Some((name, _)) = inert_head(u) {
        if !found.contains(&name) {
            found.push(name);
        }
        return;
    }
    for a in u.args() {
        heads(a, x, found);
    }
}

/// The function that the other factors should be expressed around: the one
/// inside a sum, or else the one under a power that isn't an integer.
fn principal_head(factors: &[Expr], x: &Expr) -> Option<&'static str> {
    let mut in_sum = Vec::new();
    let mut in_power = Vec::new();
    for factor in factors {
        let (base, exponent) = match factor.node() {
            Node::Pow([b, e]) => (b, Some(e)),
            _ => (factor, None),
        };
        if inert_head(base).is_some() {
            if exponent.is_some_and(|e| int_of(e).is_none()) {
                heads(base, x, &mut in_power);
            }
        } else if matches!(base.node(), Node::Add(_)) {
            heads(base, x, &mut in_sum);
        } else if exponent.is_some_and(|e| int_of(e).is_none()) {
            heads(base, x, &mut in_power);
        }
    }
    match (in_sum.as_slice(), in_power.as_slice()) {
        ([one], _) | ([], [one]) => Some(one),
        ([a, b], _) if [*a, *b].contains(&SIN) && [*a, *b].contains(&COS) => None,
        _ => None,
    }
}

/// The reciprocal by which an integer power of `head` is written when the
/// rest of the integrand is built around `principal`.
fn preferred(principal: &str, head: &str) -> Option<&'static str> {
    match (principal, head) {
        (SIN | COS, SEC) => Some(COS),
        (SIN | COS, CSC) => Some(SIN),
        (SIN, COT) => Some(TAN),
        (COS, TAN) => Some(COT),
        (TAN, COT) => Some(TAN),
        (TAN, COS) => Some(SEC),
        (TAN, CSC) => Some(SIN),
        (COT, TAN) => Some(COT),
        (COT, SIN) => Some(CSC),
        (COT, SEC) => Some(COS),
        (SEC, COS) => Some(SEC),
        (SEC, COT) => Some(TAN),
        (SEC, CSC) => Some(SIN),
        (CSC, SIN) => Some(CSC),
        (CSC, TAN) => Some(COT),
        (CSC, SEC) => Some(COS),
        _ => None,
    }
}

/// Integer powers of the tangent and the cotangent as quotients of sine and
/// cosine, where the rest is built around one of these two and has another
/// factor with one of them: the rules know such a product by its powers of
/// the sine and the cosine.
fn quotients(c: &Context, factors: Vec<Expr>, x: &Expr) -> Result<Vec<Expr>, Fail> {
    if !matches!(principal_head(&factors, x), Some(SIN | COS)) {
        return Ok(factors);
    }
    let power = |factor: &Expr| -> Option<(&'static str, Expr, num_bigint::BigInt)> {
        let (base, exponent) = match factor.node() {
            Node::Pow([b, e]) => (b, int_of(e)?),
            _ => (factor, 1.into()),
        };
        let (head, arg) = inert_head(base)?;
        (!free_of(arg, x)).then(|| (head, arg.clone(), exponent))
    };
    let powers: Vec<_> = factors.iter().map(power).collect();
    let has = |heads: &[&str]| powers.iter().flatten().any(|(h, ..)| heads.contains(h));
    if !has(&[TAN, COT]) || !has(&[SIN, COS, SEC, CSC]) {
        return Ok(factors);
    }
    let mut out = Vec::with_capacity(factors.len() + 1);
    for (factor, power) in factors.into_iter().zip(powers) {
        match power {
            Some((head @ (TAN | COT), arg, exponent)) => {
                let sine = if head == TAN { exponent } else { -exponent };
                for (name, exponent) in [(SIN, sine.clone()), (COS, -sine)] {
                    let exponent = c.integer(bela_core::Integer::from(exponent));
                    out.push(
                        c.pow(&inert(c, name, &arg)?, &exponent)
                            .map_err(Fail::Engine)?,
                    );
                }
            }
            _ => out.push(factor),
        }
    }
    Ok(out)
}

/// Rewrites a product of inert trig factors in the form its rules are
/// stated for. Only integer powers are inverted, and only whole arguments
/// are shifted, so the result equals `u` everywhere.
pub(crate) fn canonical(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    let factors: Vec<Expr> = match u.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![u.clone()],
    };
    let factors = quotients(c, factors, x)?;
    let principal = principal_head(&factors, x);
    let mut out = Vec::with_capacity(factors.len());
    for factor in &factors {
        let (base, exponent) = match factor.node() {
            Node::Pow([b, e]) => (b, int_of(e)),
            _ => (factor, Some(1.into())),
        };
        if let (Some(principal), Some((head, arg)), Some(exponent)) =
            (principal, inert_head(base), exponent)
            && !free_of(arg, x)
            && let Some(head) = preferred(principal, head)
        {
            let exponent = c.integer(bela_core::Integer::from(-exponent));
            out.push(
                c.pow(&inert(c, head, arg)?, &exponent)
                    .map_err(Fail::Engine)?,
            );
        } else {
            out.push(factor.clone());
        }
    }
    let u = c.mul(out).map_err(Fail::Engine)?;
    let mut present = Vec::new();
    heads(&u, x, &mut present);
    let shift = match principal {
        Some(head) => matches!(head, COS | COT | SEC),
        None => match present.as_slice() {
            [one] => matches!(*one, COS | COT | SEC),
            [a, b] => [*a, *b].contains(&CSC) && [*a, *b].contains(&COT),
            _ => false,
        },
    };
    if shift {
        quarter_shift(c, &u, x)
    } else {
        Ok(u)
    }
}

/// The form in terms of the secant, for an integrand built around a power of
/// the cosecant in a sum, such as `(a + b*csc(z)**2)**p`. Rules for powers
/// other than the first in the sum are stated for the secant, those for the
/// first power (the canonical form) for the cosecant.
pub(crate) fn secant_form(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    fn power_in_sum(u: &Expr, x: &Expr) -> bool {
        match u.node() {
            Node::Add(terms) => terms.iter().any(|term| {
                let factors = match term.node() {
                    Node::Mul(factors) => factors.as_ref(),
                    _ => std::slice::from_ref(term),
                };
                factors.iter().any(|f| {
                    matches!(f.node(), Node::Pow([b, _])
                        if inert_head(b).is_some_and(|(h, arg)| h == CSC && !free_of(arg, x)))
                })
            }),
            Node::Mul(factors) => factors.iter().any(|f| power_in_sum(f, x)),
            Node::Pow([base, _]) => power_in_sum(base, x),
            _ => false,
        }
    }
    if power_in_sum(u, x) {
        quarter_shift(c, u, x).map(Some)
    } else {
        Ok(None)
    }
}

/// The form in terms of the secant of `(b*csc(z)**2)**p`. The rule for it
/// gives a function of the tangent, one for any function would pull the power
/// out of the root.
pub(crate) fn root_of_secant_square(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let Node::Pow([base, _]) = u.node() else {
        return Ok(None);
    };
    let factors = match base.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(base),
    };
    let mut others = factors.iter().filter(|f| !free_of(f, x));
    match (others.next().map(Expr::node), others.next()) {
        (Some(Node::Pow([b, n])), None)
            if inert_head(b).is_some_and(|(h, _)| h == CSC)
                && int_of(n).is_some_and(|n| n == 2.into()) =>
        {
            quarter_shift(c, u, x).map(Some)
        }
        _ => Ok(None),
    }
}

/// Circular and hyperbolic functions of `x` replaced by inert ones, with
/// `sinh(z) = -I sin(I z)` and its companions for the hyperbolic ones.
pub(crate) fn deactivate_all(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if free_of(u, x) {
        return Ok(u.clone());
    }
    if let Node::Func(f, args) = u.node() {
        let found = match f {
            Func::Sinh => Some((SIN, -1)),
            Func::Cosh => Some((COS, 0)),
            Func::Tanh => Some((TAN, -1)),
            Func::Coth => Some((COT, 1)),
            Func::Sech => Some((SEC, 0)),
            Func::Csch => Some((CSC, 1)),
            _ => None,
        };
        if let Some((name, sign)) = found {
            let i = c.special(bela_core::Special::ImaginaryUnit);
            let arg = c
                .expand(
                    &c.mul(vec![i.clone(), args[0].clone()])
                        .map_err(Fail::Engine)?,
                )
                .map_err(Fail::Engine)?;
            let new = inert(c, name, &arg)?;
            return if sign == 0 {
                Ok(new)
            } else {
                c.mul(vec![c.integer(sign), i, new]).map_err(Fail::Engine)
            };
        }
    }
    let shallow = matches!(u.node(), Node::Func(..));
    if shallow {
        return crate::trig::deactivate_heads(c, u, x);
    }
    let args = u
        .args()
        .iter()
        .map(|a| deactivate_all(c, a, x))
        .collect::<Result<Vec<_>, _>>()?;
    if args.as_slice() == u.args() {
        Ok(u.clone())
    } else {
        c.rebuild(u.node(), args).map_err(Fail::Engine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The canonical form has the same value, and its principal function is
    /// one that the rules are stated for.
    #[test]
    fn canonical_forms_preserve_the_value() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for u in [
            "cos(x)**(1/3)",
            "sin(x)**2/(2+cos(x))**(1/2)",
            "tan(x)*(2+3*cos(x))**(3/2)",
            "sin(x)*tan(x)**2/(1+cos(x))",
            "cot(x)*sec(x)/(2+sin(x))",
            "sec(x)**3/(1+2*sec(x))",
            "cot(x)**(5/2)*csc(x)",
            "cos(x)**2*(3+cot(x))**2",
            "sinh(x)**2/(3+cosh(x))",
            "x*tanh(x)",
        ] {
            let u = parse(u);
            let inert = deactivate_all(&c, &u, &x).unwrap();
            let form = canonical(&c, &inert, &x).unwrap();
            let mut found = Vec::new();
            heads(&form, &x, &mut found);
            assert!(!found.is_empty());
            let factors = match form.node() {
                Node::Mul(factors) => factors.to_vec(),
                _ => vec![form.clone()],
            };
            assert!(!matches!(
                principal_head(&factors, &x),
                Some(COS | COT | SEC)
            ));
            let active = crate::trig::activate(&c, &form).unwrap();
            let difference = c
                .subs(&c.sub(&active, &u).unwrap(), &x, &parse("5/9"))
                .unwrap();
            let (re, im) = crate::eval::numeric(&c, &difference).unwrap();
            assert!(re.abs() + im.abs() < 1e-9, "{u} -> {form}");
        }
    }
}
