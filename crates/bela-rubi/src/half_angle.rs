//! Rational functions of the circular or hyperbolic functions of one argument
//! with a denominator of the third degree or more, for which there are no
//! rules. They are rational in `t = tan(z/2)` or `t = tanh(z/2)`.
use bela_core::hash::ExprMap;
use bela_core::{Compound, Context, Expr, Func, Node};
use bela_integrals::rationaltools::{RatintFlags, RationaltoolsContext};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::Fail;
use crate::eval::{coefficient, free_of, int_of, poly_degree, rational_in, subst};

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

/// The degree of `u` in the functions of `x`, as a polynomial in them.
fn degree(u: &Expr, x: &Expr) -> i64 {
    match u.node() {
        _ if free_of(u, x) => 0,
        Node::Add(terms) => terms.iter().map(|t| degree(t, x)).max().unwrap_or(0),
        Node::Mul(factors) => factors.iter().map(|f| degree(f, x)).sum(),
        Node::Pow([base, n]) => {
            let n = int_of(n).and_then(|n| i64::try_from(n).ok()).unwrap_or(0);
            degree(base, x) * n.clamp(0, 64)
        }
        _ => 1,
    }
}

/// Whether a sum of the third degree or more is in the denominator.
fn has_high_denominator(u: &Expr, x: &Expr) -> bool {
    match u.node() {
        Node::Mul(factors) => factors.iter().any(|f| has_high_denominator(f, x)),
        Node::Pow([base, n]) => {
            int_of(n).is_some_and(|n| n < 0.into())
                && matches!(base.node(), Node::Add(_))
                && degree(base, x) > 2
        }
        _ => false,
    }
}

pub(crate) fn integrate(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    if !has_high_denominator(u, x) {
        return Ok(None);
    }
    // Parameters would need the roots of a polynomial with letters.
    if bela_core::traverse::post_order(std::slice::from_ref(u))
        .iter()
        .any(|n| matches!(n.node(), Node::Symbol(_)) && n != x)
    {
        return Ok(None);
    }
    let u = crate::trig::activate(c, u)?;
    let t = c.dummy(Some("t"), &[], None).map_err(eng)?;
    let square = c.pow(&t, &c.integer(2)).map_err(eng)?;
    let mut found: Option<(Expr, bool)> = None;
    let mut map: ExprMap<Expr> = ExprMap::default();
    for e in bela_core::traverse::post_order(std::slice::from_ref(&u)) {
        let Node::Func(f, args) = e.node() else {
            continue;
        };
        use Func::{Cos, Cosh, Cot, Coth, Csc, Csch, Sec, Sech, Sin, Sinh, Tan, Tanh};
        let hyperbolic = match f {
            Sin | Cos | Tan | Cot | Sec | Csc => false,
            Sinh | Cosh | Tanh | Coth | Sech | Csch => true,
            _ if free_of(&e, x) => continue,
            _ => return Ok(None),
        };
        let this = (args[0].clone(), hyperbolic);
        if poly_degree(&args[0], x) != Some(1) || *found.get_or_insert_with(|| this.clone()) != this
        {
            return Ok(None);
        }
        let sign = c.integer(if hyperbolic { 1 } else { -1 });
        let signed = c.mul(vec![sign, square.clone()]).map_err(eng)?;
        let cosine = c.add(vec![c.one(), signed.clone()]).map_err(eng)?;
        let one = c.sub(&c.one(), &signed).map_err(eng)?;
        let sine = c.mul(vec![c.integer(2), t.clone()]).map_err(eng)?;
        let (above, below) = match f {
            Sin | Sinh => (&sine, &one),
            Cos | Cosh => (&cosine, &one),
            Tan | Tanh => (&sine, &cosine),
            Cot | Coth => (&cosine, &sine),
            Sec | Sech => (&one, &cosine),
            _ => (&one, &sine),
        };
        map.insert(e.clone(), c.div(above, below).map_err(eng)?);
    }
    let Some((argument, hyperbolic)) = found else {
        return Ok(None);
    };
    let mut replaced = bela_core::subs::xreplace(&[u], &map).map_err(eng)?;
    let Some(g) = replaced
        .pop()
        .filter(|g| rational_in(g, &t) && free_of(g, x))
    else {
        return Ok(None);
    };
    // `dx = 2*dt/(slope*(1 + t**2))`, and `1 - t**2` for the hyperbolic ones.
    let sign = c.integer(if hyperbolic { -1 } else { 1 });
    let width = c
        .add(vec![c.one(), c.mul(vec![sign, square]).map_err(eng)?])
        .map_err(eng)?;
    let slope = coefficient(c, &argument, x, 1)?;
    let factor = c.div(&c.integer(2), &c.mul(vec![slope, width]).map_err(eng)?);
    let g = c.mul(vec![g, factor.map_err(eng)?]).map_err(eng)?;
    let g = c.cancel(&c.together(&g).map_err(eng)?, &[]).map_err(eng)?;
    let primitive = c.ratint(&g, &t, &RatintFlags::default()).map_err(eng)?;
    let sum_over_roots = |n: &Expr| {
        matches!(
            n.node(),
            Node::Compound(
                Compound::RootSum | Compound::Integral | Compound::NonElementaryIntegral,
                _
            )
        )
    };
    if bela_core::traverse::post_order(std::slice::from_ref(&primitive))
        .iter()
        .any(sum_over_roots)
    {
        return Ok(None);
    }
    let half = c.div(&argument, &c.integer(2)).map_err(eng)?;
    let tangent = if hyperbolic { Func::Tanh } else { Func::Tan };
    let tangent = c.func(tangent, &[half]).map_err(eng)?;
    subst(c, &primitive, &t, &tangent).map(Some)
}
