//! Functions of Rubi (IntegrationUtilityFunctions.m) that only a few rules ask
//! for. A rule with a function that isn't known here never applies.
use bela_core::{Context, Expr, Func, Node};
use bela_language::term::Term;

use crate::Fail;
use crate::eval::{Ev, Val, coefficient, free_of, int_of, is_zero, poly_degree, rat_of, rt, subst};

/// The largest degree and power that is expanded.
const LARGEST: i64 = 64;

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

/// The value of `head[args]`, `None` where it isn't one of these functions.
pub(crate) fn apply(ev: &mut Ev, head: &str, args: &[Term]) -> Result<Option<Val>, Fail> {
    let c = ev.c;
    let value = |e: Expr| Ok(Some(Val::E(e)));
    let yes = |v: bool| Ok(Some(Val::B(v)));
    match (head, args.len()) {
        ("ExpandLinearProduct", 5) => {
            let us = ev.exprs(args)?;
            match linear_product(c, &us[0], &us[1], [&us[2], &us[3]], &us[4])? {
                Some(e) => value(e),
                None => Err(Fail::Unsupported(head.into())),
            }
        }
        ("ExpandTrigExpand", 6) => {
            let us = ev.exprs(args)?;
            match multiple_angle(c, &us)? {
                Some(e) => value(e),
                None => Err(Fail::Unsupported(head.into())),
            }
        }
        ("Divides", 3) => {
            let us = ev.exprs(args)?;
            let ratio = c.div(&us[1], &us[0]).map_err(eng)?;
            let ratio = if free_of(&ratio, &us[2]) {
                ratio
            } else {
                c.simplify(&ratio, Default::default()).map_err(eng)?
            };
            let free = free_of(&ratio, &us[2]);
            Ok(Some(if free { Val::E(ratio) } else { Val::B(false) }))
        }
        ("PseudoBinomialPairQ", 3) => {
            let us = ev.exprs(args)?;
            let Some(u) = pseudo_binomial(c, &us[0], &us[2])? else {
                return yes(false);
            };
            let Some(v) = pseudo_binomial(c, &us[1], &us[2])? else {
                return yes(false);
            };
            yes(u.linear == v.linear && u.degree == v.degree)
        }
        ("NormalizePseudoBinomial", 2) => {
            let us = ev.exprs(args)?;
            match pseudo_binomial(c, &us[0], &us[1])? {
                Some(PseudoBinomial {
                    constant,
                    linear,
                    degree,
                }) => {
                    let power = c.pow(&linear, &c.integer(degree)).map_err(eng)?;
                    value(c.add(vec![constant, power]).map_err(eng)?)
                }
                None => Err(Fail::Unsupported(head.into())),
            }
        }
        ("SubstForFractionalPowerQ", 3) => {
            let us = ev.exprs(args)?;
            yes(roots_are_of(c, &us[0], &us[1], &us[2])?)
        }
        _ => Ok(None),
    }
}

/// `v*u` for a polynomial `u` in `x` as a sum of terms `k*v*(a + b*x)^n`.
fn linear_product(
    c: &Context,
    v: &Expr,
    u: &Expr,
    [a, b]: [&Expr; 2],
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    if !free_of(a, x) || !free_of(b, x) || is_zero(c, b)? {
        return Ok(None);
    }
    let Some(degree) = poly_degree(u, x).filter(|n| (0..=LARGEST).contains(n)) else {
        return Ok(None);
    };
    let back = c.div(&c.sub(x, a).map_err(eng)?, b).map_err(eng)?;
    let moved = c.expand(&subst(c, u, x, &back)?).map_err(eng)?;
    let linear = c
        .add(vec![
            a.clone(),
            c.mul(vec![b.clone(), x.clone()]).map_err(eng)?,
        ])
        .map_err(eng)?;
    let mut terms = vec![];
    for n in 0..=degree {
        let k = coefficient(c, &moved, x, n)?;
        if !k.is_zero() {
            let power = c.pow(&linear, &c.integer(n)).map_err(eng)?;
            terms.push(c.mul(vec![k, v.clone(), power]).map_err(eng)?);
        }
    }
    Ok(Some(c.add(terms).map_err(eng)?))
}

/// `u*F(n*v)^m` with `F(n*v)` in powers of functions of `v`.
fn multiple_angle(c: &Context, us: &[Expr]) -> Result<Option<Expr>, Fail> {
    let [u, function, v, m, n, x] = us else {
        return Ok(None);
    };
    let Node::Symbol(name) = function.node() else {
        return Ok(None);
    };
    let function = match name.name() {
        "Sin" => Func::Sin,
        "Cos" => Func::Cos,
        "Sinh" => Func::Sinh,
        "Cosh" => Func::Cosh,
        _ => return Ok(None),
    };
    let small = |e: &Expr| int_of(e).is_some_and(|k| k > 0.into() && k <= LARGEST.into());
    if !small(m) || !small(n) {
        return Ok(None);
    }
    let angle = c.mul(vec![n.clone(), x.clone()]).map_err(eng)?;
    let hints = bela_core::Hints {
        trig: true,
        ..Default::default()
    };
    let single = c.func(function, &[angle]).map_err(eng)?;
    let expanded = c.expand_hints(&single, &hints).map_err(eng)?;
    let power = c.expand(&c.pow(&expanded, m).map_err(eng)?).map_err(eng)?;
    let power = subst(c, &power, x, v)?;
    let terms = match power.node() {
        Node::Add(terms) => terms.to_vec(),
        _ => vec![power],
    };
    let terms: Vec<Expr> = terms
        .into_iter()
        .map(|t| c.mul(vec![u.clone(), t]))
        .collect::<bela_core::Result<_>>()
        .map_err(eng)?;
    Ok(Some(c.add(terms).map_err(eng)?))
}

/// `constant + linear^degree`.
struct PseudoBinomial {
    constant: Expr,
    linear: Expr,
    degree: i64,
}

/// A polynomial in `x` of degree 3 or more as a constant, not zero, plus a power
/// of a linear polynomial.
fn pseudo_binomial(c: &Context, u: &Expr, x: &Expr) -> Result<Option<PseudoBinomial>, Fail> {
    let Some(degree) = poly_degree(u, x).filter(|n| (3..=LARGEST).contains(n)) else {
        return Ok(None);
    };
    let n = c.integer(degree);
    let d = rt(c, &coefficient(c, u, x, degree)?, &n)?;
    let below = c
        .mul(vec![
            n.clone(),
            c.pow(&d, &c.integer(degree - 1)).map_err(eng)?,
        ])
        .map_err(eng)?;
    let k = c
        .div(&coefficient(c, u, x, degree - 1)?, &below)
        .map_err(eng)?;
    let linear = c
        .add(vec![k, c.mul(vec![d, x.clone()]).map_err(eng)?])
        .map_err(eng)?;
    let power = c.pow(&linear, &n).map_err(eng)?;
    let rest = c.expand(&c.sub(u, &power).map_err(eng)?).map_err(eng)?;
    let constant = coefficient(c, &rest, x, 0)?;
    for k in 1..=degree {
        if !is_zero(c, &coefficient(c, &rest, x, k)?)? {
            return Ok(None);
        }
    }
    Ok((!is_zero(c, &constant)?).then_some(PseudoBinomial {
        constant,
        linear,
        degree,
    }))
}

fn has_fractional_exponent(u: &Expr) -> bool {
    matches!(u.node(), Node::Pow([_, n]) if rat_of(n).is_some_and(|r| !r.is_integer()))
}

/// Whether every root in `u` that depends on `x` has a root of `v` in it, so
/// that a root of `v` for `x` doesn't make `u` more complicated.
fn roots_are_of(c: &Context, u: &Expr, v: &Expr, x: &Expr) -> Result<bool, Fail> {
    fn has_root_of(c: &Context, u: &Expr, v: &Expr) -> Result<bool, Fail> {
        if has_fractional_exponent(u) && is_zero(c, &c.sub(&u.args()[0], v).map_err(eng)?)? {
            return Ok(true);
        }
        for e in u.args().iter() {
            if has_root_of(c, e, v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    if free_of(u, x) {
        return Ok(true);
    }
    if has_fractional_exponent(u) {
        return has_root_of(c, u, v);
    }
    for e in u.args().iter() {
        if !roots_are_of(c, e, v, x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use bela_core::{Context, Expr};

    /// Integrals that need one of these functions, each checked by `integrate`
    /// itself. They were left as they are while the function was missing.
    #[test]
    fn rules_with_a_rare_function_apply() {
        bela_engine::install_all();
        crate::integrator::install();
        let c = Context::new();
        let x = c.symbol("x");
        for f in [
            "log(c*(b*x**n)**p)**2",
            "(a + b*log(c*(d*(e + f*x)**m)**n))**2",
            "x*F**(c/(a + b*x)**2)",
        ] {
            let f = bela_parsing::sympy::parse_expr(&c, f).unwrap();
            let found: Expr = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
            assert!(!found.to_string().contains("Integral"), "{f}: {found}");
        }
    }
}
