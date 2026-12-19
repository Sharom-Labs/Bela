//! Finite scalar integrals by the fundamental theorem of calculus on
//! polynomials. Do not infer convergence or a branch of an antiderivative.
use bela_core::assume::{Fact, ask, facts};
use bela_core::build::logic::is_expr;
use bela_core::{Context, Error, Expr, Node, Number, Result};
use bela_polys::{domain::Dom, rings::PolyRing};
use bela_polytools::bridge::{expr_gen, ring_from_expr, to_sympy};

// Admit only exact scalar polynomial arithmetic. Bound the substitution and
// expansion work before passing the expression to the polynomial kernel.
fn polynomial_work(e: &Expr, depth: u8, remaining: &mut u32) -> Option<(u32, u32)> {
    if depth == 0 || *remaining == 0 {
        return None;
    }
    *remaining -= 1;
    let metric = match e.node() {
        Node::Number(Number::Integer(_) | Number::Rational(_)) => (0, 1),
        Node::Symbol(_) if ask(e, Fact::Commutative) == Some(true) => (1, 1),
        Node::Add(items) | Node::Mul(items) => {
            let add = matches!(e.node(), Node::Add(_));
            items
                .iter()
                .try_fold((0u32, u32::from(!add)), |(d, t), a| {
                    let (da, ta) = polynomial_work(a, depth - 1, remaining)?;
                    if add {
                        Some((d.max(da), t.checked_add(ta)?))
                    } else {
                        Some((d.checked_add(da)?, t.checked_mul(ta)?))
                    }
                })?
        }
        Node::Pow([base, power]) => {
            let Some(Number::Integer(n)) = power.as_number() else {
                return None;
            };
            let n = u32::try_from(n.to_i64()?).ok()?;
            let (d, t) = polynomial_work(base, depth - 1, remaining)?;
            if n > 128 {
                return None;
            }
            (d.checked_mul(n)?, t.checked_pow(n)?)
        }
        _ => return None,
    };
    (metric.0 <= 128 && metric.1 <= 256).then_some(metric)
}

/// Integrate an exact scalar polynomial along an oriented finite real
/// interval. Inputs outside this theorem or its work budget are declined.
pub fn integrate(cx: &Context, f: &Expr, x: &Expr, lo: &Expr, hi: &Expr) -> Result<Expr> {
    cx.check_all(&[f.clone(), x.clone(), lo.clone(), hi.clone()])?;
    if !is_expr(f)
        || matches!(f.node(), Node::Str(_))
        || !matches!(x.node(), Node::Symbol(_))
        || ask(x, Fact::Commutative) != Some(true)
    {
        return Err(Error::Type(
            "integral() requires a scalar expression and variable".into(),
        ));
    }
    for end in [lo, hi] {
        if !is_expr(end) || matches!(end.node(), Node::Str(_)) {
            return Err(Error::Type(
                "over= endpoints must be scalar expressions".into(),
            ));
        }
        let fs = facts(end);
        if fs.real() != Some(true) || fs.finite() != Some(true) {
            return Err(Error::NotImplemented(
                "native integral endpoints must be provably finite and real".into(),
            ));
        }
    }
    if polynomial_work(f, 64, &mut 1024).is_none() {
        return Err(Error::NotImplemented(
            "native definite integration currently supports bounded-size exact polynomials".into(),
        ));
    }
    let mut gens = vec![x.clone()];
    gens.extend(cx.free_symbols_sorted(f).into_iter().filter(|g| g != x));
    if gens[1..].iter().any(|g| facts(g).finite() == Some(false)) {
        return Err(Error::NotImplemented(
            "native polynomial integration requires finite coefficients".into(),
        ));
    }
    let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), Dom::QQ);
    let p = ring_from_expr(f, &ring).map_err(|e| Error::Polynomial(e.to_string()))?;
    let mut terms = Vec::with_capacity(p.terms.len());
    for (powers, coefficient) in p.ordered_terms() {
        let n = cx.int(powers[0] as i64 + 1);
        let delta = cx.sub(&cx.pow(hi, &n)?, &cx.pow(lo, &n)?)?;
        let scale = cx.div(&to_sympy(cx, &coefficient), &n)?;
        let mut factors = vec![scale, delta];
        for (g, &power) in gens[1..].iter().zip(&powers[1..]) {
            if power != 0 {
                factors.push(cx.pow(g, &cx.int(power as i64))?);
            }
        }
        terms.push(cx.mul(factors)?);
    }
    cx.add(terms)
}
