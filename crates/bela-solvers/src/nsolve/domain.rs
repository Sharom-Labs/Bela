//! Check declared domains independently of the numerical convergence check.
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::{FindRootOpts, MpN, NsolveContextInternal, findroot, mpnum};
use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::number::Integer;
use crate::solve::SolveContextInternal as _;

fn declared(x: &Expr) -> bool {
    matches!(x.node(), Node::Symbol(s) if s.given().iter().any(|(fact, _)| *fact != Fact::Commutative))
}

fn real_part(v: &MpN) -> &Mpf {
    match v {
        MpN::R(r) | MpN::C((r, _)) => r,
    }
}

fn numeric_witness(c: &Context, v: &MpN, wp: i64) -> Result<Expr> {
    let r = real_part(v);
    if (matches!(v, MpN::R(_)) || matches!(v, MpN::C((_, im)) if im.is_zero()))
        && !r.is_special()
        && let Ok(n) = mp::to_int(r, Some(Rnd::Nearest))
        && mp::mpf_cmp(r, &mp::from_int(n.clone(), wp, Rnd::Nearest)) == 0
    {
        return Ok(c.integer(Integer::from_big(n)));
    }
    c.mp_to_expr(v, wp)
}

fn permits(c: &Context, v: &MpN, x: &Expr, wp: i64) -> Result<bool> {
    if !declared(x) {
        return Ok(true);
    }
    if real_part(v).is_special() || matches!(v, MpN::C((_, im)) if im.is_special()) {
        return Ok(false);
    }
    let value = numeric_witness(c, v, wp)?;
    Ok(c.check_assumptions_of(&value, x) != Some(false)
        && (ask(x, Fact::Integer) != Some(true) || ask(&value, Fact::Integer) == Some(true)))
}

fn validated(
    c: &Context,
    mut root: Vec<MpN>,
    vars: &[Expr],
    f: &[Expr],
    opts: &FindRootOpts,
    wp: i64,
) -> Result<Option<Vec<MpN>>> {
    let mut projected = false;
    for (v, x) in root.iter_mut().zip(vars) {
        if declared(x) && ask(x, Fact::Integer) == Some(true) {
            let r = real_part(v);
            if r.is_special() || matches!(&*v, MpN::C((_, im)) if !im.is_zero()) {
                return Ok(None);
            }
            let Ok(n) = mp::to_int(r, Some(Rnd::Nearest)) else {
                return Ok(None);
            };
            let rounded = MpN::R(mp::from_int(n, wp, Rnd::Nearest));
            if !mp::mpf_lt(&v.sub(&rounded, wp).abs(wp), &mpnum::pow2(-2)) {
                return Ok(None);
            }
            projected |= v != &rounded;
            *v = rounded;
        }
        if !permits(c, v, x, wp)? {
            // The iteration may stop a little off the real axis, or beyond
            // the end of the domain at zero.
            let close = mpnum::pow2(-wp / 3);
            let on_the_edge = [MpN::R(real_part(v).clone()), MpN::from_int(0, wp)];
            let mut found = None;
            for candidate in on_the_edge {
                if mp::mpf_lt(&v.sub(&candidate, wp).abs(wp), &close)
                    && permits(c, &candidate, x, wp)?
                {
                    found = Some(candidate);
                    break;
                }
            }
            let Some(candidate) = found else {
                return Ok(None);
            };
            projected = true;
            *v = candidate;
        }
    }
    if vars.iter().all(|x| ask(x, Fact::Integer) == Some(true)) {
        // When the candidate is entirely discrete, check the exact equations:
        // a tiny but nonzero residual does not make an integer root.
        let values = root
            .iter()
            .map(|v| numeric_witness(c, v, wp))
            .collect::<Result<Vec<_>>>()?;
        let assignment = vars.iter().cloned().zip(values).collect::<Vec<_>>();
        for equation in f {
            let residual = c.subs_dict(equation, &assignment)?;
            if residual.is_zero() {
                continue;
            }
            // A rounded equation holds within the tolerance of the search,
            // an exact one (`3*log(2) - log(8)`) at any precision.
            let (precision, tol) = if crate::traverse::has_float(equation) {
                let tol = opts.tol.clone().unwrap_or_else(|| mpnum::pow2(11 - wp));
                (wp, tol)
            } else {
                (4 * wp, mpnum::pow2(-4 * wp))
            };
            let size = c.mp_eval(&residual, &[], &[], precision)?.abs(precision);
            if findroot::verify(&size, &tol, precision).is_err() {
                return Ok(None);
            }
        }
    } else if projected {
        let tol = opts.tol.clone().unwrap_or_else(|| mpnum::pow2(11 - wp));
        for equation in f {
            if findroot::verify(&c.mp_eval(equation, vars, &root, wp)?.abs(wp), &tol, wp).is_err() {
                return Ok(None);
            }
        }
    }
    Ok(Some(root))
}

/// Make a bounded collection of local (reflected/projected) and small
/// interior starting points. Without `retry`, as for an interval that has to
/// contain the root, only the given ones are tried. A failed search is not a
/// proof of nonexistence.
pub(super) fn solve(
    c: &Context,
    initial: &[MpN],
    vars: &[Expr],
    equations: &[Expr],
    opts: &FindRootOpts,
    wp: i64,
    retry: bool,
    attempt: impl Fn(&[MpN]) -> Result<Vec<MpN>>,
) -> Result<Vec<MpN>> {
    if !vars.iter().any(declared) {
        return attempt(initial);
    }
    let original = attempt(initial);
    let failure = original.as_ref().err().cloned();
    match original {
        Ok(root) => {
            if let Some(root) = validated(c, root, vars, equations, opts, wp)? {
                return Ok(root);
            }
        }
        Err(Error::ZeroDivision(_)) => {}
        Err(Error::InvalidArgument(ref message)) if message.starts_with("Could not find root") => {}
        Err(e) => return Err(e),
    }
    let mut choices = Vec::with_capacity(initial.len());
    for (i, start) in initial.iter().enumerate().filter(|_| retry) {
        let x = &vars[i % vars.len()];
        let real = MpN::R(real_part(start).clone());
        let mut seeds = vec![start.clone(), real.clone(), real.neg(wp)];
        seeds.extend([1, -1, 2, -2, 0, 4, -4, 8, -8].map(|n| MpN::from_int(n, wp)));
        let mut allowed = Vec::new();
        for seed in seeds {
            if !allowed.contains(&seed) && permits(c, &seed, x, wp)? {
                allowed.push(seed);
            }
        }
        if allowed.is_empty() {
            break;
        }
        choices.push(allowed);
    }
    if choices.len() == initial.len() {
        let mut tried = vec![initial.to_vec()];
        for offset in 0..20 {
            // Try the closest admissible point first, then vary both signs
            // and magnitudes. Stagger coordinates on the second pass.
            let seed: Vec<_> = choices
                .iter()
                .enumerate()
                .map(|(i, axis)| {
                    let phase = if offset < 10 { offset } else { offset - 10 + i };
                    axis[phase % axis.len()].clone()
                })
                .collect();
            if tried.contains(&seed) {
                continue;
            }
            tried.push(seed.clone());
            crate::interrupt::check()?;
            match attempt(&seed) {
                Ok(root) => {
                    if let Some(root) = validated(c, root, vars, equations, opts, wp)? {
                        return Ok(root);
                    }
                }
                Err(Error::ZeroDivision(_) | Error::InvalidArgument(_)) => {}
                Err(e) => return Err(e),
            }
        }
    }
    if let Some(failure) = failure {
        return Err(failure);
    }
    Err(Error::InvalidArgument(
        "Could not find root consistent with the declared assumptions. Try another starting point or tweak arguments.".into(),
    ))
}
