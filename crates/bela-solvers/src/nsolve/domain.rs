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
            return Ok(None);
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
            if !c.subs_dict(equation, &assignment)?.is_zero() {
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
/// interior starting points. A failed search is not a proof of nonexistence.
pub(super) fn solve(
    c: &Context,
    initial: &[MpN],
    vars: &[Expr],
    equations: &[Expr],
    opts: &FindRootOpts,
    wp: i64,
    attempt: impl Fn(&[MpN]) -> Result<Vec<MpN>>,
) -> Result<Vec<MpN>> {
    if !vars.iter().any(declared) {
        return attempt(initial);
    }
    let original = attempt(initial);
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
    for (i, start) in initial.iter().enumerate() {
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
    Err(Error::InvalidArgument(
        "Could not find root consistent with the declared assumptions. Try another starting point or tweak arguments.".into(),
    ))
}
