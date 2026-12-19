//! `log(arg, base)`: SymPy's `log.eval` with a base.

use super::Context;
use crate::error::Result;
use crate::expr::{Expr, Func, Node, Special};
use num_bigint::BigInt;
use num_traits::{One, Zero};

impl Context {
    /// `log.eval(arg, base)`: a base always evaluates, extracting the
    /// powers of a rational base from a rational argument.
    pub fn eval_log_base(&self, arg: &Expr, base: &Expr) -> Expr {
        if base.is_one() {
            return if arg.is_one() { self.nan() } else { self.zoo() };
        }
        let log = |e: &Expr| self.func_(Func::Log, vec![e.clone()]);
        let frac = |e: &Expr| match e.node() {
            Node::Number(n) => n.as_fraction().map(|(p, q)| (p.to_big(), q.to_big())),
            _ => None,
        };
        if let (Some(p), Some(n)) = (frac(base), frac(arg)) {
            if let Some(m) = multiplicity_q(&p, &n) {
                if m != 0 {
                    let m = self.int(m);
                    let rest = self.div_(arg, &self.pow_(base, &m));
                    return self.add_(vec![m, self.div_(&log(&rest), &log(base))]);
                }
                return self.div_(&log(arg), &log(base));
            }
        }
        if matches!(base.node(), Node::Special(Special::E)) {
            return log(arg);
        }
        self.div_(&log(arg), &log(base))
    }

    /// `log(arg, base)` evaluated as `log.eval` does.
    pub fn log_base(&self, arg: &Expr, base: &Expr) -> Result<Expr> {
        if base.is_one() {
            return Ok(if arg.is_one() { self.nan() } else { self.zoo() });
        }
        let lb = self.func(Func::Log, std::slice::from_ref(base))?;
        if let Some(m) = rational_multiplicity(base, arg) {
            if m != 0 {
                let bm = self.pow(base, &self.int(m))?;
                let rest = self.div(arg, &bm)?;
                let lr = self.func(Func::Log, &[rest])?;
                return self.add([self.int(m), self.div(&lr, &lb)?]);
            }
            let la = self.func(Func::Log, std::slice::from_ref(arg))?;
            return self.div(&la, &lb);
        }
        if matches!(base.node(), Node::Special(Special::E)) {
            return self.func(Func::Log, std::slice::from_ref(arg));
        }
        let la = self.func(Func::Log, std::slice::from_ref(arg))?;
        self.div(&la, &lb)
    }
}

/// SymPy's `multiplicity(p, n)` for rational `p` and `n` (`None` where it
/// raises `ValueError`).
fn multiplicity_q(
    p: &(num_bigint::BigInt, num_bigint::BigInt),
    n: &(num_bigint::BigInt, num_bigint::BigInt),
) -> Option<i64> {
    use num_traits::{One as _, Zero as _};
    let m = |p: &num_bigint::BigInt, n: &num_bigint::BigInt| -> Option<i64> {
        if n.is_zero() {
            return None;
        }
        bela_ntheory::util::remove_count(n, p)
            .ok()
            .map(|m| m as i64)
    };
    let ((pp, pq), (np, nq)) = (p, n);
    if pq.is_one() && nq.is_one() {
        return m(pp, np);
    }
    if pq.is_one() {
        if np.is_one() {
            return Some(-m(pp, nq)?);
        }
        return Some(m(pp, np)? - m(pp, nq)?);
    }
    if pp.is_one() {
        return m(pq, nq);
    }
    let like = m(pp, np)?.min(m(pq, nq)?);
    let cross = m(pq, np)?.min(m(pp, nq)?);
    Some(like - cross)
}

/// `multiplicity(p, n)` for integers and fractions, `None` where SymPy
/// raises `ValueError`.
fn rational_multiplicity(p: &Expr, n: &Expr) -> Option<i64> {
    let (Some(p), Some(n)) = (p.as_number(), n.as_number()) else {
        return None;
    };
    let (pp, pq) = p.as_fraction()?;
    let (np, nq) = n.as_fraction()?;
    let (pp, pq, np, nq) = (pp.to_big(), pq.to_big(), np.to_big(), nq.to_big());
    let m = |a: &BigInt, b: &BigInt| -> Option<i64> {
        match bela_ntheory::factor::multiplicity(a, b) {
            Ok(Some(v)) => Some(v as i64),
            _ => None,
        }
    };
    if pq.is_one() && nq.is_one() {
        if np.is_zero() {
            return None;
        }
        return m(&pp, &np);
    }
    if pq.is_one() {
        if np.is_one() {
            return Some(-m(&pp, &nq)?);
        }
        return Some(m(&pp, &np)? - m(&pp, &nq)?);
    }
    if pp.is_one() {
        return m(&pq, &nq);
    }
    let like = m(&pp, &np)?.min(m(&pq, &nq)?);
    let cross = m(&pq, &np)?.min(m(&pp, &nq)?);
    Some(like - cross)
}
