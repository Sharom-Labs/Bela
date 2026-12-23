//! `ctx.hypercomb` (`mpmath/functions/hypergeometric.py`): a sum of
//! products of powers, gamma functions and hypergeometric series, with
//! automatic perturbation of parameters at poles and precision increases
//! on cancellation.

use super::ctx::{Kw, PrecGuard, R, add_prec, prec, set_prec, value_err};
use super::elem::{fprod, fsum, gamma, ldexp, power, rgamma};
use super::hyper::hyper;
use super::hypsum::{VKey, default_maxprec, vkey};
use super::value::V;

/// One term `(w_s, c_s, alpha_s, beta_s, a_s, b_s, z)`:
/// `prod(w**c) * prod(gamma(alpha)) / prod(gamma(beta)) * pFq(a; b; z)`.
#[derive(Clone, Debug)]
pub(crate) struct Term {
    pub w: Vec<V>,
    pub c: Vec<V>,
    pub alpha: Vec<V>,
    pub beta: Vec<V>,
    pub a: Vec<V>,
    pub b: Vec<V>,
    pub z: V,
}

/// Shorthand for building a [`Term`].
pub(crate) fn term(
    w: Vec<V>,
    c: Vec<V>,
    alpha: Vec<V>,
    beta: Vec<V>,
    a: Vec<V>,
    b: Vec<V>,
    z: V,
) -> Term {
    Term {
        w,
        c,
        alpha,
        beta,
        a,
        b,
        z,
    }
}

struct Need {
    perturb: bool,
    recompute: bool,
    extraprec: i64,
    discard: Vec<usize>,
}

/// `_check_need_perturb(ctx, terms, prec, discard_known_zeros)`.
fn check_need_perturb(terms: &[Term], discard_known_zeros: bool) -> R<Need> {
    let mut need = Need {
        perturb: false,
        recompute: false,
        extraprec: 0,
        discard: Vec::new(),
    };
    for (ti, t) in terms.iter().enumerate() {
        let mut singular_weight = false;
        for (k, w) in t.w.iter().enumerate() {
            if w.is_zero() && t.c[k].re().lei(0) && t.c[k].truthy() {
                need.perturb = true;
                need.recompute = true;
                singular_weight = true;
            }
        }
        let mut poles = [0usize; 3];
        for (di, data) in [&t.alpha, &t.beta, &t.b].into_iter().enumerate() {
            for x in data {
                let (n, d) = x.nint_distance()?;
                if n > 0.into() {
                    continue;
                }
                match d {
                    None => {
                        let ok =
                            di == 2 && t.a.iter().any(|u| u.isnpint() && u.ge(&V::Z(n.clone())));
                        if !ok {
                            poles[di] += 1;
                        }
                    }
                    Some(d) if d < -4 => {
                        need.extraprec += crate::mpf::precision(&-d)?;
                        need.recompute = true;
                    }
                    _ => {}
                }
            }
        }
        if discard_known_zeros && poles[1] > poles[0] + poles[2] && !singular_weight {
            need.discard.push(ti);
        } else if poles.iter().sum::<usize>() > 0 {
            need.perturb = true;
            need.recompute = true;
        }
    }
    Ok(need)
}

/// Evaluates one term at the current precision.
fn eval_term(t: &Term, kw: &Kw) -> R<V> {
    // The gamma functions and powers.
    bela_par::work::charge(64);
    let mut f = vec![hyper(&t.a, &t.b, &t.z, kw)?];
    for a in &t.alpha {
        f.push(gamma_factor(a, false)?);
    }
    for b in &t.beta {
        f.push(gamma_factor(b, true)?);
    }
    for (w, c) in t.w.iter().zip(&t.c) {
        f.push(power(w, c)?);
    }
    Ok(fprod(&f))
}

/// `gamma(a)`, or `rgamma(a)` with `reciprocal`, at the working precision,
/// kept for a while (per thread, about a thousand): the terms of a
/// combination evaluated at many arguments `z` with the same parameters
/// repeat the same gamma factors. A value is a pure function of its key: the
/// argument, the precision and the fixed rounding.
fn gamma_factor(a: &V, reciprocal: bool) -> R<V> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static GAMMAS: RefCell<HashMap<(VKey, bool, i64), V>> = RefCell::new(HashMap::new());
    }
    let key = (vkey(a), reciprocal, prec());
    if let Some(v) = GAMMAS.with(|g| g.borrow().get(&key).cloned()) {
        return Ok(v);
    }
    let v = if reciprocal { rgamma(a)? } else { gamma(a)? };
    GAMMAS.with(|g| {
        let mut g = g.borrow_mut();
        if g.len() >= 1024 {
            g.clear();
        }
        g.insert(key, v.clone());
    });
    Ok(v)
}

/// `ctx.hypercomb(function, params, discard_known_zeros=True, **kwargs)`.
pub(crate) fn hypercomb<F>(function: F, params: &[V], kw: &Kw) -> R<V>
where
    F: Fn(&[V]) -> R<Vec<Term>>,
{
    let guard = PrecGuard::new();
    let orig = guard.orig();
    let discard_known_zeros = true;
    let maxprec = kw.maxprec.unwrap_or_else(|| default_maxprec(orig));
    let mut kw = kw.clone();
    kw.maxprec = Some(maxprec);
    let mut perturbed_reference: Option<V> = None;
    let mut hextra: i64 = 0;
    let sumvalue;
    loop {
        add_prec(10);
        if prec() > maxprec {
            return value_err("hypercomb() failed to converge to the requested accuracy");
        }
        let orig2 = prec();
        let mut params = params.to_vec();
        let mut terms = function(&params)?;
        let need = check_need_perturb(&terms, discard_known_zeros)?;
        // Near-pole distances can request trillions of bits. Recomputing
        // the terms at that precision would reach an infallible allocator.
        if need.extraprec > (1_i64 << 40) - prec() {
            return Err(super::ctx::Er::Mp(super::MEMORY_ERROR));
        }
        add_prec(need.extraprec);
        if need.perturb {
            let hmag = kw.hmag.unwrap_or(orig + 10 + hextra);
            let mut h = ldexp(&V::one(), -hmag);
            set_prec(orig2 + 10 + hmag + 10);
            for (k, p) in params.iter_mut().enumerate() {
                *p = &*p + &h;
                h = &h + h.div(&V::int(k as i64 + 1))?;
            }
        }
        if need.recompute {
            terms = function(&params)?;
        }
        if discard_known_zeros {
            terms = terms
                .into_iter()
                .enumerate()
                .filter(|(i, _)| !need.discard.contains(i))
                .map(|(_, t)| t)
                .collect();
        }
        if terms.is_empty() {
            return Ok(V::zero());
        }
        let mut evaluated = Vec::with_capacity(terms.len());
        for t in &terms {
            evaluated.push(eval_term(t, &kw)?);
        }
        if terms.len() == 1 && !need.perturb {
            sumvalue = evaluated.pop().unwrap();
            break;
        }
        let sv = fsum(&evaluated);
        let max_term = evaluated
            .iter()
            .reduce(|a, b| if b.magf_difference(a) > 0.0 { b } else { a })
            .expect("nonempty terms");
        let max_magnitude = max_term.magf();
        let cancellation = max_term.magf_difference(&sv);
        let precision_ok = cancellation < (prec() - orig) as f64;
        let zero_ok = kw
            .zeroprec
            .is_some_and(|zp| max_magnitude - (prec() as f64) < -(zp as f64));
        let inf_ok = kw.infprec.is_some_and(|ip| max_magnitude > ip as f64);
        if precision_ok && !need.perturb || cancellation.is_nan() {
            sumvalue = sv;
            break;
        } else if precision_ok {
            match &perturbed_reference {
                None => {
                    hextra += 20;
                    perturbed_reference = Some(sv);
                    continue;
                }
                Some(r) => {
                    if (&sv - r).mag_le_shifted(&sv, -orig) {
                        sumvalue = sv;
                        break;
                    } else if zero_ok {
                        sumvalue = V::zero();
                        break;
                    } else if inf_ok {
                        sumvalue = V::inf();
                        break;
                    } else if kw.hmag.is_some() {
                        sumvalue = sv;
                        break;
                    }
                    hextra *= 2;
                    perturbed_reference = Some(sv);
                }
            }
        } else {
            let half = orig.div_euclid(2) as f64;
            let ep = need.extraprec.max(orig) as f64;
            let inc = cancellation.max(half).min(ep);
            add_prec(inc as i64);
            continue;
        }
    }
    drop(guard);
    Ok(sumvalue.pos())
}
