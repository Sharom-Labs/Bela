//! Closed forms of definite hypergeometric sums `S(n)`: creative telescoping
//! gives a recurrence, and its solutions are fixed by directly added values.
//!
//! Every answer holds at each integer `n >= 0`: at those before the
//! recurrence determines the next value by their own values, and after that
//! by induction. Then it is compared with further direct sums.
use bela_core::{Compound, Context, Expr, Func, Node, Result, assume, hash::ExprMap};
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;
use bela_solvers::prelude::{LinsolveContext as _, RecurrContext as _};

use super::algebra::{Ring, integer};
use super::term::{Affine, Range, Term};
use super::{Failure, MAX_ORDER, producer, start};

/// How many values after the first ones are compared with direct sums.
const CHECKS: usize = 4;
/// The first index from which a closed form may hold.
const MAX_FIRST: i64 = 12;

/// `Sum(f, (k, a, b))` for each integer `n >= 0`, where `b` is `n` times a
/// positive integer plus one that isn't negative, and the terms with an index
/// outside of `a..=b` vanish. `None` if that isn't so, and without a closed
/// form.
pub(crate) fn definite(
    c: &Context,
    f: &Expr,
    k: &Expr,
    a: &Expr,
    b: &Expr,
    n: &Expr,
) -> Result<Option<Expr>> {
    if c.free_symbols(f).iter().any(|s| s != n && s != k) {
        return Ok(None);
    }
    let vars = [n, k];
    let ring = Ring::new(&vars);
    let (Ok(low), Ok(high)) = (Affine::read(&ring, a, 1), Affine::read(&ring, b, 1)) else {
        return Ok(None);
    };
    let Some(range) = Range::new(low, high) else {
        return Ok(None);
    };
    let (outer, inner) = c.as_independent_sym(f, k);
    let inner = factorials(c, &inner, k)?;
    let recurrence = || -> std::result::Result<_, Failure> {
        let term = Term::parse_in(&ring, &inner, 1, &range)?;
        for order in 0..=MAX_ORDER {
            let (coefficients, _) = match producer::solve(&ring, &term, order) {
                Ok(Some(found)) => found,
                Ok(None) | Err(Failure::Domain) => continue,
                Err(e) => return Err(e),
            };
            if let Some(first) = start(&ring, &coefficients[order]) {
                let list: Vec<Expr> = coefficients.iter().map(|p| ring.expr(c, p)).collect();
                return Ok((list, first as i64));
            }
        }
        Err(Failure::NoResult)
    };
    let Ok((coefficients, first)) = recurrence() else {
        return Ok(None);
    };
    let mut values = Values {
        c,
        term: &inner,
        k,
        a,
        b,
        n,
        known: vec![],
    };
    let Some(sum) = solve(c, &coefficients, first, n, &mut values)? else {
        return Ok(None);
    };
    // Independently of the telescoping: the first values one by one.
    for j in 0..first + (coefficients.len() + CHECKS) as i64 {
        let Some(direct) = values.at(j)? else {
            return Ok(None);
        };
        if !same(c, &at(c, &sum, n, j)?, &direct)? {
            return Ok(None);
        }
    }
    let value = c.mul_(vec![outer.clone(), sum]);
    if let Node::Func(Func::Piecewise, pairs) = value.node()
        && outer.is_one()
    {
        return Ok(Some(
            c.piecewise_new(
                pairs
                    .iter()
                    .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                    .collect(),
                true,
            )?,
        ));
    }
    Ok(Some(value))
}

fn at(c: &Context, e: &Expr, n: &Expr, j: i64) -> Result<Expr> {
    c.doit(&c.subs_(e, n, &c.int(j))?)
}

fn same(c: &Context, a: &Expr, b: &Expr) -> Result<bool> {
    let d = c.expand_(&c.sub_(a, b));
    Ok(d.is_zero()
        || crate::numeric::complex_value_evalf_bounded(c, &d, 64).is_some_and(|z| {
            let size = crate::numeric::complex_value_evalf_bounded(c, b, 64);
            z.norm() < 1e-9 * size.map_or(1.0, |s| s.norm().max(1.0))
        }))
}

/// The directly added sums.
struct Values<'a> {
    c: &'a Context,
    term: &'a Expr,
    k: &'a Expr,
    a: &'a Expr,
    b: &'a Expr,
    n: &'a Expr,
    known: Vec<Expr>,
}

impl Values<'_> {
    fn at(&mut self, j: i64) -> Result<Option<Expr>> {
        let c = self.c;
        while (self.known.len() as i64) <= j {
            let m = self.known.len() as i64;
            let term = c.subs_(self.term, self.n, &c.int(m))?;
            let top = c.subs_(self.b, self.n, &c.int(m))?;
            let (Some(from), Some(to)) = (integer(self.a), integer(&top)) else {
                return Ok(None);
            };
            if to - from > 512 {
                return Ok(None);
            }
            let mut sum = vec![];
            for i in from..=to {
                bela_core::interrupt::check_work()?;
                sum.push(c.subs_(&term, self.k, &c.int(i))?);
            }
            let sum = c.add_(sum);
            if sum.as_number().is_none() {
                return Ok(None);
            }
            self.known.push(sum);
        }
        Ok(Some(self.known[j as usize].clone()))
    }
}

/// Gamma functions, rising factorials, and linear denominators written with
/// factorials, for integer arguments.
fn factorials(c: &Context, e: &Expr, k: &Expr) -> Result<Expr> {
    let factorial = |x: Expr| c.func_unevaluated(Func::Factorial, &[x]);
    let one = c.one();
    let mut out = vec![];
    for t in c.make_mul_args(e) {
        let (base, power) = c.as_base_exp(&t);
        let gens = std::slice::from_ref(k);
        let linear =
            !matches!(base.node(), Node::Func(..)) && c.linear_coeffs(&base, gens).is_some();
        let base = match base.node() {
            Node::Func(Func::Gamma, args) => factorial(c.sub_(&args[0], &one))?,
            Node::Func(Func::RisingFactorial, args) => {
                let below = c.sub_(&args[0], &one);
                let top = factorial(c.add_(vec![below.clone(), args[1].clone()]))?;
                c.div_(&top, &factorial(below)?)
            }
            _ if linear && integer(&power).is_some_and(|p| p < 0) => {
                c.div_(&factorial(base.clone())?, &factorial(c.sub_(&base, &one))?)
            }
            _ => base.clone(),
        };
        out.push(c.pow_(&base, &power));
    }
    Ok(c.mul_(out))
}

/// The sequence with these coefficients in its recurrence and these values.
/// The recurrence gives each value after the first `first + order`.
fn solve(
    c: &Context,
    coefficients: &[Expr],
    first: i64,
    n: &Expr,
    values: &mut Values<'_>,
) -> Result<Option<Expr>> {
    let order = coefficients.len() - 1;
    if order == 0 {
        return prefixed(c, c.zero(), first, n, values).map(Some);
    }
    if coefficients[1..order].iter().all(Expr::is_zero) {
        // Each residue of n modulo the order has a recurrence of order one.
        let mut cases = vec![];
        for j in 0..order as i64 {
            let Some(value) = one_step(c, coefficients, first, n, j, values)? else {
                return Ok(None);
            };
            let residue = c.func_(Func::Mod, vec![n.clone(), c.int(order as i64)]);
            cases.push((
                value,
                c.relational(Compound::Equality, &residue, &c.int(j))?,
            ));
        }
        if let [(value, _)] = cases.as_slice() {
            return Ok(Some(value.clone()));
        }
        cases.last_mut().expect("a residue").1 = c.boolean(true);
        return c.piecewise_new(cases, true).map(Some);
    }
    let Ok(Some((general, constants))) = c.rsolve_hyper(coefficients, &c.zero(), n) else {
        bela_core::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    if constants.is_empty() {
        return Ok(None);
    }
    let mut equations = vec![];
    for j in first..first + order as i64 {
        let Some(value) = values.at(j)? else {
            return Ok(None);
        };
        equations.push(c.sub_(&at(c, &general, n, j)?, &value));
    }
    let Some(found) = c.linsolve_eqs(&equations, &constants)? else {
        return Ok(None);
    };
    let found: ExprMap<Expr> = constants.into_iter().zip(found).collect();
    let general = c.xreplace_one(&general, &found);
    if found.keys().any(|s| c.free_symbols(&general).contains(s)) {
        return Ok(None);
    }
    prefixed(c, general, first, n, values).map(Some)
}

/// `value` with the exceptions among the first indices.
fn prefixed(
    c: &Context,
    value: Expr,
    first: i64,
    n: &Expr,
    values: &mut Values<'_>,
) -> Result<Expr> {
    let mut cases = vec![];
    for j in 0..first {
        let Some(direct) = values.at(j)? else { break };
        if !same(c, &at(c, &value, n, j)?, &direct)? {
            cases.push((direct, c.relational(Compound::Equality, n, &c.int(j))?));
        }
    }
    if cases.is_empty() {
        return Ok(value);
    }
    cases.push((value, c.boolean(true)));
    c.piecewise_new(cases, true)
}

/// The values at `n = order*m + residue` from
/// `coefficients[0]*S(n) + coefficients[order]*S(n + order) = 0`.
fn one_step(
    c: &Context,
    coefficients: &[Expr],
    first: i64,
    n: &Expr,
    residue: i64,
    values: &mut Values<'_>,
) -> Result<Option<Expr>> {
    let order = coefficients.len() as i64 - 1;
    let m = c.dummy(
        Some("m"),
        &[
            (assume::Fact::Integer, true),
            (assume::Fact::Nonnegative, true),
        ],
        None,
    )?;
    let there = c.add_(vec![c.mul_(vec![c.int(order), m.clone()]), c.int(residue)]);
    let in_m = |e: &Expr| -> Result<Poly> {
        c.poly_new(
            &c.expand_(&c.subs_(e, n, &there)?),
            std::slice::from_ref(&m),
            None,
        )
    };
    let (below, above) = (
        in_m(&coefficients[0])?,
        in_m(&coefficients[order as usize])?,
    );
    let back = c.div_(&c.sub_(n, &c.int(residue)), &c.int(order));
    // From `from` on, neither coefficient vanishes.
    let mut from = ((first - residue).max(0) + order - 1) / order;
    let (Some(ups), Some(downs)) = (roots(c, &below)?, roots(c, &above)?) else {
        return Ok(None);
    };
    for r in ups.iter().chain(&downs) {
        if let Some(r) = integer(r)
            && r >= from
        {
            from = r + 1;
        }
    }
    if from > MAX_FIRST {
        return Ok(None);
    }
    let Some(initial) = values.at(order * from + residue)? else {
        return Ok(None);
    };
    let value = if initial.is_zero() {
        c.zero()
    } else {
        let leading = c.neg_(&c.div_(&c.poly_lc(&below), &c.poly_lc(&above)));
        let shape = pochhammers(c, &leading, &ups, &downs, &m)?;
        let scale = c.doit(&c.subs_(&shape, &m, &c.int(from))?)?;
        if scale.is_zero() || has_infinity(&scale) {
            return Ok(None);
        }
        c.subs_(&c.mul_(vec![c.div_(&initial, &scale), shape]), &m, &back)?
    };
    // The exceptions are at the indices with this residue.
    let mut cases = vec![];
    for j in 0..from {
        let j = order * j + residue;
        let Some(direct) = values.at(j)? else {
            return Ok(None);
        };
        if !same(c, &at(c, &value, n, j)?, &direct)? {
            cases.push((direct, c.relational(Compound::Equality, n, &c.int(j))?));
        }
    }
    if cases.is_empty() {
        return Ok(Some(value));
    }
    cases.push((value, c.boolean(true)));
    c.piecewise_new(cases, true).map(Some)
}

fn has_infinity(e: &Expr) -> bool {
    use bela_core::Special;
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| {
            matches!(
                x.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        })
}

/// All roots, each as often as it occurs.
fn roots(c: &Context, p: &Poly) -> Result<Option<Vec<Expr>>> {
    let raw = c.roots_poly(p, bela_polytools::roots::RootsOpts::default(), true)?;
    let mut out = vec![];
    for (r, times) in c.roots_merge(raw) {
        out.extend((0..times).map(|_| r.clone()));
    }
    Ok((out.len() as i64 == c.poly_degree(p, 0).unwrap_or(0)).then_some(out))
}

/// `T(m)` with `T(m + 1)/T(m)` equal to `leading` times the product of `m - r`
/// over `ups` divided by that over `downs`. Rational roots become factorials: those of `m`, of
/// `q*m` where the fractions `1/q, ..., (q - 1)/q` are all there, and else
/// gamma functions, all with a rational function in front.
fn pochhammers(
    c: &Context,
    leading: &Expr,
    ups: &[Expr],
    downs: &[Expr],
    m: &Expr,
) -> Result<Expr> {
    let mut base = leading.clone();
    let mut factors = vec![];
    // The power of factorial(m), and of the products over m + fraction.
    let mut whole = 0i64;
    let mut parts: Vec<(Expr, i64)> = vec![];
    for (list, sign) in [(ups, 1i64), (downs, -1)] {
        for r in list {
            let shift = c.neg_(r);
            let floor = c.func_(Func::Floor, vec![shift.clone()]);
            let (Some(j), true) = (integer(&floor), shift.as_number().is_some()) else {
                let gamma = c.func_(Func::Gamma, vec![c.add_(vec![m.clone(), shift])]);
                factors.push(c.pow_(&gamma, &c.int(sign)));
                continue;
            };
            let fraction = c.sub_(&shift, &floor);
            // T for the shift j + fraction over that for the fraction, or
            // for the shift 1 if the fraction is zero.
            let base = if fraction.is_zero() { 1 } else { 0 };
            let mut range = vec![];
            for i in j.min(base)..j.max(base) {
                range.push(c.add_(vec![m.clone(), fraction.clone(), c.int(i)]));
            }
            let up = if j >= base { sign } else { -sign };
            factors.push(c.pow_(&c.mul_(range), &c.int(up)));
            if fraction.is_zero() {
                whole += sign;
            } else {
                match parts.iter_mut().find(|(f, _)| *f == fraction) {
                    Some((_, p)) => *p += sign,
                    None => parts.push((fraction, sign)),
                }
            }
        }
    }
    let factorial = |x: Expr| c.func_(Func::Factorial, vec![x]);
    let mut multiples = vec![];
    for q in (2..=6i64).rev() {
        let of = |j: i64| c.rat(j.into(), q.into());
        for sign in [1, -1] {
            let times = (1..q)
                .map(|j| {
                    let power = parts.iter().find(|(f, _)| *f == of(j)).map_or(0, |p| p.1);
                    (sign * power).max(0)
                })
                .min()
                .unwrap_or(0);
            if times == 0 {
                continue;
            }
            for j in 1..q {
                if let Some((_, p)) = parts.iter_mut().find(|(f, _)| *f == of(j)) {
                    *p -= sign * times;
                }
            }
            // The product of (j/q)_m is (q*m)!/(q**(q*m)*m!).
            whole -= sign * times;
            base = c.mul_(vec![base, c.pow_(&c.int(q), &c.int(-q * sign * times))]);
            multiples.push((q, sign * times));
        }
    }
    for (q, times) in &mut multiples {
        // (2*m)!/m!**2 is a binomial coefficient.
        let qm = c.mul_(vec![c.int(*q), m.clone()]);
        if *q == 2 && *times > 0 && whole <= -2 * *times
            || *q == 2 && *times < 0 && whole >= -2 * *times
        {
            whole += 2 * *times;
            let central = c.func_(Func::Binomial, vec![qm, m.clone()]);
            factors.push(c.pow_(&central, &c.int(*times)));
        } else {
            factors.push(c.pow_(&factorial(qm), &c.int(*times)));
        }
    }
    factors.push(c.pow_(&base, m));
    factors.push(c.pow_(&factorial(m.clone()), &c.int(whole)));
    for (fraction, power) in parts {
        let gamma = c.func_(Func::Gamma, vec![c.add_(vec![m.clone(), fraction])]);
        factors.push(c.pow_(&gamma, &c.int(power)));
    }
    Ok(c.powsimp(
        &c.mul_(factors),
        false,
        crate::build::power_options::Combine::Exp,
        false,
    ))
}
