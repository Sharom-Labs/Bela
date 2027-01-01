//! First integrals of one equation `dv/dt = rate(t, v)`.

use bela_core::{Context, Expr, Result};
use bela_ode::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
use bela_ode::ode::util::*;

use super::riccati::riccati;
use crate::algebra::{antiderivative, exponential, ratio, without_logarithms};
use crate::work::attempt;

/// A function of `t` and `v` that is constant along the solutions, by
/// separation, or a linear, Bernoulli, or homogeneous form in either
/// direction; at last from `dsolve`.
pub fn integral_of(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    if let Some(r) = separable(c, rate, t, v, constants)? {
        return Ok(Some(r));
    }
    if let Some(r) = linear(c, rate, t, v, constants)? {
        return Ok(Some(r));
    }
    let inverse = ratio(c, &c.one(), rate)?;
    if let Some(r) = linear(c, &inverse, v, t, constants)? {
        return Ok(Some(r));
    }
    if let Some(r) = homogeneous(c, rate, t, v, constants)? {
        return Ok(Some(r));
    }
    if let Some(r) = shifted(c, rate, t, v, constants)? {
        return Ok(Some(r));
    }
    if let Some(r) = attempt(riccati(c, rate, t, v, constants))? {
        return Ok(Some(r));
    }
    by_dsolve(c, rate, t, v)
}

fn separable(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    let (of_t, of_v) = if !has(rate, v) {
        (rate.clone(), c.one())
    } else if !has(rate, t) {
        (c.one(), rate.clone())
    } else {
        let symbols = [t.clone(), v.clone()];
        let mut parts = separatevars_dict(c, rate, &symbols)?;
        if parts.is_none() {
            parts = separatevars_dict(c, &factor(c, rate)?, &symbols)?;
        }
        let Some(p) = parts else {
            return Ok(None);
        };
        let rest = p[2..].to_vec();
        (m2(c, &p[0], &mul(c, rest)), p[1].clone())
    };
    let left = antiderivative(c, &powi(c, &of_v, -1), v, constants)?;
    let right = antiderivative(c, &of_t, t, constants)?;
    Ok(Some(without_logarithms(
        c,
        &sub(c, &left, &right),
        Some(v),
    )?))
}

/// `v' = p*w(v) + q*z(v)` that is linear in a function of `v`: in `v`
/// itself, in a power of it (Bernoulli), or in an exponential.
fn linear(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    let mut parts: Vec<(Expr, Expr)> = vec![];
    for term in c.make_add_args(&expand(c, rate)?) {
        let (k, key) = as_independent(c, &term, std::slice::from_ref(v), Some(false));
        match parts.iter_mut().find(|(have, _)| *have == key) {
            Some((_, sum)) => *sum = a2(c, sum, &k),
            None => parts.push((key, k)),
        }
        if parts.len() > 2 {
            return Ok(None);
        }
    }
    let one = c.one();
    let find = |key: &Expr| parts.iter().find(|(k, _)| k == key).map(|(_, e)| e.clone());
    let other = |key: &Expr| parts.iter().find(|(k, _)| k != key).cloned();
    // (w(v), p, q) with w' = p*w + q
    let (w, p, q) = if parts.iter().all(|(k, _)| *k == one || k == v) {
        let zero = || c.zero();
        (
            v.clone(),
            find(v).unwrap_or_else(zero),
            find(&one).unwrap_or_else(zero),
        )
    } else if let (Some(p), Some((key, q))) = (find(v), other(v)) {
        let (base, k) = base_exp(c, &key);
        if base != *v || has(&k, v) || has(&k, t) {
            return Ok(None);
        }
        let m = sub(c, &one, &k);
        (pow(c, v, &m), m2(c, &m, &p), m2(c, &m, &q))
    } else if let (Some(p), Some((key, q))) = (find(&one), other(&one)) {
        if !is_func(&key, bela_core::Func::Exp) {
            return Ok(None);
        }
        let k = ratio(c, &key.args()[0], v)?;
        if has(&k, v) || has(&k, t) {
            return Ok(None);
        }
        let k = neg(c, &k);
        (exp(c, &m2(c, &k, v))?, m2(c, &k, &p), m2(c, &k, &q))
    } else {
        return Ok(None);
    };
    let growth = antiderivative(c, &p, t, constants)?;
    let factor = exponential(c, &neg(c, &growth))?;
    let rest = antiderivative(c, &m2(c, &q, &factor), t, constants)?;
    Ok(Some(sub(c, &m2(c, &w, &factor), &rest)))
}

/// `v' = h(v/t)`.
fn homogeneous(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    let w = dummy_like(c, v, "w")?;
    let r = cancel(c, &subs(c, rate, v, &m2(c, &w, t))?)?;
    let r = if has(&r, t) { simplify(c, &r)? } else { r };
    if has(&r, t) {
        return Ok(None);
    }
    let whole = sub(c, &r, &w);
    if whole.is_zero() {
        return Ok(Some(div(c, v, t)));
    }
    let left = antiderivative(c, &ratio(c, &c.one(), &whole)?, &w, constants)?;
    let e = without_logarithms(c, &sub(c, &left, &log(c, t)?), Some(&w))?;
    Ok(Some(subs(c, &e, &w, &div(c, v, t))?))
}

/// `v' = h(v + k*t)`, and `v' = h((a*t + b*v + d)/(e*t + f*v + g))` that is
/// homogeneous about another point.
fn shifted(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    let k = ratio(c, &diff(c, rate, t)?, &diff(c, rate, v)?)?;
    let k = if has(&k, t) || has(&k, v) {
        simplify(c, &k)?
    } else {
        k
    };
    if !has(&k, t) && !has(&k, v) {
        let w = dummy_like(c, v, "w")?;
        let r = simplify(c, &subs(c, rate, v, &sub(c, &w, &m2(c, &k, t)))?)?;
        if has(&r, t) {
            return Ok(None);
        }
        let left = antiderivative(c, &ratio(c, &c.one(), &a2(c, &r, &k))?, &w, constants)?;
        let e = without_logarithms(c, &sub(c, &left, t), Some(&w))?;
        return Ok(Some(subs(c, &e, &w, &a2(c, v, &m2(c, &k, t)))?));
    }
    let (n, d) = numer_denom(c, &together(c, rate)?);
    let zero = c.zero();
    let plane = |e: &Expr| -> Result<Option<[Expr; 3]>> {
        let e = expand(c, e)?;
        let (a, b) = (diff(c, &e, t)?, diff(c, &e, v)?);
        if [&a, &b].iter().any(|k| has(k, t) || has(k, v)) {
            return Ok(None);
        }
        let at = subs(c, &subs(c, &e, t, &zero)?, v, &zero)?;
        Ok(Some([a, b, at]))
    };
    let (Some([a, b, p]), Some([e, f, q])) = (plane(&n)?, plane(&d)?) else {
        return Ok(None);
    };
    let whole = sub(c, &m2(c, &a, &f), &m2(c, &b, &e));
    if whole.is_zero() || p.is_zero() && q.is_zero() {
        return Ok(None);
    }
    let t0 = ratio(c, &sub(c, &m2(c, &b, &q), &m2(c, &p, &f)), &whole)?;
    let v0 = ratio(c, &sub(c, &m2(c, &p, &e), &m2(c, &a, &q)), &whole)?;
    let moved = div(
        c,
        &a2(c, &m2(c, &a, t), &m2(c, &b, v)),
        &a2(c, &m2(c, &e, t), &m2(c, &f, v)),
    );
    let Some(r) = homogeneous(c, &moved, t, v, constants)? else {
        return Ok(None);
    };
    Ok(Some(c.subs_dict(
        &r,
        &[(t.clone(), sub(c, t, &t0)), (v.clone(), sub(c, v, &v0))],
    )?))
}

/// The constant in the answer of `dsolve`, in terms of `t` and `v`.
fn by_dsolve(c: &Context, rate: &Expr, t: &Expr, v: &Expr) -> Result<Option<Expr>> {
    const LARGE: i64 = 60;
    if c.count_ops(rate) > LARGE {
        return Ok(None);
    }
    let head = bela_core::function::FunctionHead::undefined("d", &[])?;
    let d = apply(c, &head, std::slice::from_ref(t))?;
    let equation = sub(c, &diff(c, &d, t)?, &subs(c, rate, v, &d)?);
    let options = OdeOpts {
        n: Some(6),
        ..OdeOpts::default()
    };
    let solutions = match dsolve(c, &equation, Some(&d), true, &options) {
        Ok(DsolveOut::Sols(s)) => s,
        Ok(_) | Err(_) => return Ok(None),
    };
    for s in solutions {
        if has_order(&s) || !is_eq(&s) {
            continue;
        }
        let taken = c.free_symbols(&equation);
        let mut new: Vec<Expr> = c
            .free_symbols(&s)
            .into_iter()
            .filter(|k| !taken.contains(k))
            .collect();
        let (Some(k), true) = (new.pop(), new.is_empty()) else {
            continue;
        };
        let relation = subs(c, &sub(c, &lhs(&s), &rhs(&s)), &d, v)?;
        let name = dummy(c, "K");
        let relation = subs(c, &relation, &k, &name)?;
        // The relation is zero at the constant: solve it as an inverse.
        let zero = dummy(c, "o");
        if let Some(r) = crate::algebra::isolate(c, &relation, &zero, &name)? {
            let r = subs(c, &r, &zero, &c.zero())?;
            if has(&r, v) && !has_infinity(&r) {
                return Ok(Some(r));
            }
        }
    }
    Ok(None)
}

/// A new symbol with the sign of `v`.
fn dummy_like(c: &Context, v: &Expr, name: &str) -> Result<Expr> {
    if bela_core::assume::facts(v).positive() == Some(true) {
        c.dummy(
            Some(name),
            &[(bela_core::assume::Fact::Positive, true)],
            None,
        )
    } else {
        Ok(dummy(c, name))
    }
}
