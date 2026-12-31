//! Charpit's method: a second relation `g(x, y, u, p, q) = C1` that is
//! constant along the characteristics makes `du = p*dx + q*dy` integrable.

use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use super::Equation;
use super::forms::{branches, relation};
use crate::algebra::ratio;
use crate::check::Candidate;
use crate::first::pair::integral_of;

pub(super) fn charpit(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    let ([x, y], [p, q]) = (e.variables.as_slice(), e.slopes.as_slice()) else {
        return Ok(vec![]);
    };
    let u = &e.value;
    let form = expand(c, &numer_denom(c, &together(c, &e.form)?).0)?;
    let part = |v: &Expr| diff(c, &form, v);
    let (fp, fq, fu) = (part(p)?, part(q)?, part(u)?);
    let rates = [
        (x, fp.clone()),
        (y, fq.clone()),
        (u, a2(c, &m2(c, p, &fp), &m2(c, q, &fq))),
        (p, neg(c, &a2(c, &part(x)?, &m2(c, p, &fu)))),
        (q, neg(c, &a2(c, &part(y)?, &m2(c, q, &fu)))),
    ];
    // Along the characteristics form = 0: write one symbol through the rest.
    let mut on_surface = None;
    for v in [u, x, y, q, p] {
        if let [one] = branches(c, &form, v)?.as_slice()
            && !has_where(one, |n| {
                is_pow(n) && !is_integer_lit(&n.args()[1]) && has(n, p) | has(n, q)
            })
        {
            on_surface = Some((v.clone(), one.clone()));
            break;
        }
    }
    let k = &e.constants[0];
    for g in candidates(c, e) {
        let mut parts = vec![];
        for (v, r) in &rates {
            parts.push(m2(c, &diff(c, &g, v)?, r));
        }
        let mut along = add(c, parts);
        if let Some((v, value)) = &on_surface {
            along = subs(c, &along, v, value)?;
        }
        if !cancel(c, &expand(c, &along)?)?.is_zero() {
            continue;
        }
        let mut out = vec![];
        for (ps, qs) in slopes(c, &form, &sub(c, &g, k), p, q)? {
            out.extend(integrate_slopes(c, e, &ps, &qs)?);
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }
    Ok(vec![])
}

/// Relations to try, simple ones first.
fn candidates(c: &Context, e: &Equation) -> Vec<Expr> {
    let ([x, y], [p, q], u) = (e.variables.as_slice(), e.slopes.as_slice(), &e.value) else {
        return vec![];
    };
    let mut out = vec![
        p.clone(),
        q.clone(),
        div(c, p, q),
        a2(c, p, q),
        sub(c, p, q),
        m2(c, p, q),
        a2(c, &powi(c, p, 2), &powi(c, q, 2)),
        sub(c, &m2(c, x, q), &m2(c, y, p)),
        a2(c, &m2(c, x, p), &m2(c, y, q)),
    ];
    for s in [p, q] {
        for w in [x, y, u] {
            for k in [1i64, -1, 2, -2, 3, -3] {
                out.push(m2(c, s, &powi(c, w, k)));
                if k % 2 != 0 {
                    out.push(m2(c, &powi(c, s, 2), &powi(c, w, k)));
                }
            }
        }
        for w in [x, y] {
            for (j, k) in [
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
                (2, -1),
                (-2, -1),
                (1, -2),
            ] {
                out.push(mul(c, vec![s.clone(), powi(c, w, j), powi(c, u, k)]));
            }
        }
        for w in [x, y] {
            out.push(a2(c, s, w));
            out.push(sub(c, s, w));
            out.push(sub(c, &powi(c, s, 2), &powi(c, w, 2)));
            out.push(a2(c, &powi(c, s, 2), &powi(c, w, 2)));
            out.push(sub(c, &powi(c, s, 2), w));
            out.push(a2(c, &powi(c, s, 2), w));
            out.push(sub(c, u, &m2(c, s, w)));
        }
    }
    let quotient = div(c, p, q);
    for w in [
        div(c, x, y),
        div(c, y, x),
        powi(c, x, 1),
        powi(c, y, 1),
        powi(c, u, 1),
    ] {
        out.push(m2(c, &quotient, &w));
    }
    out
}

/// `(p, q)` from both relations.
fn slopes(c: &Context, form: &Expr, other: &Expr, p: &Expr, q: &Expr) -> Result<Vec<(Expr, Expr)>> {
    let mut out = vec![];
    let (first, second) = if has(other, p) { (p, q) } else { (q, p) };
    for a in branches(c, other, first)? {
        let rest = subs(c, form, first, &a)?;
        for b in branches(c, &rest, second)? {
            let a = ratio(c, &subs(c, &a, second, &b)?, &c.one())?;
            out.push(if first == p { (a, b) } else { (b, a) });
        }
    }
    Ok(out)
}

/// `u` from `u_x = ps(x, y, u)` and `u_y = qs(x, y, u)`.
fn integrate_slopes(c: &Context, e: &Equation, ps: &Expr, qs: &Expr) -> Result<Vec<Candidate>> {
    let (x, y, u) = (&e.variables[0], &e.variables[1], &e.value);
    for (x, y, ps, qs) in [(x, y, ps, qs), (y, x, qs, ps)] {
        // m(x, u; y) is constant in x, so a function of y only.
        let Some(m) = integral_of(c, ps, x, u, std::slice::from_ref(y))? else {
            continue;
        };
        let rate = a2(c, &diff(c, &m, y)?, &m2(c, &diff(c, &m, u)?, qs));
        let rate = simplify(c, &rate)?;
        let name = dummy(c, "m");
        let rate = if has(&rate, u) || has(&rate, x) {
            let Some(inverse) = crate::algebra::isolate(c, &m, &name, u)? else {
                continue;
            };
            simplify(c, &subs(c, &rate, u, &inverse)?)?
        } else {
            rate
        };
        if has(&rate, x) || has(&rate, u) {
            continue;
        }
        let Some(last) = integral_of(c, &rate, y, &name, &[])? else {
            continue;
        };
        let whole = subs(c, &last, &name, &m)?;
        return relation(c, &whole, &e.constants[1], u);
    }
    Ok(vec![])
}
