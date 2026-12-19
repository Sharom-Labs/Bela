//! Recurrence records and exact series coefficient propagation. These are
//! engine values; Python classes only encode/decode them.
use crate::function::fracs;
use crate::poly::Base;
use crate::util::{add, int, mul, sub};
use crate::{Alg, Hf, Op, Result};
use std::sync::Arc;
use bela_core::Expr;

#[derive(Clone, Debug)]
pub struct HSeq {
    pub rec: Op,
    pub u0: Vec<Expr>,
}
impl HSeq {
    pub fn have_init_cond(&self) -> bool {
        !self.u0.is_empty()
    }
    pub fn n(&self) -> &Expr {
        &self.rec.base().x
    }
    pub fn eq(&self, other: &Self) -> bool {
        if self.rec != other.rec || self.n() != other.n() {
            return false;
        }
        if self.have_init_cond() && other.have_init_cond() {
            return self.u0 == other.u0;
        }
        true
    }
}
#[derive(Clone, Debug)]
pub struct SeqSol {
    pub seq: HSeq,
    pub p: Option<Expr>,
    pub n0: Option<i64>,
}

impl Hf {
    /// The same annihilator in a different variable (no host calls).
    pub fn change_variable(&self, z: &Expr) -> Result<Hf> {
        let base = Base::with_gen(&self.base().k, z)?;
        let alg = Arc::new(Alg {
            base,
            gen_symbol: self.alg().gen_symbol.clone(),
            shift: false,
        });
        Ok(Hf::new(
            Op::new(self.ann.coeffs.clone(), &alg),
            z,
            self.x0.clone(),
            self.y0.clone(),
        ))
    }
}

/// Source insertion order of shifted recurrence terms is observable when
/// later solvers return initial conditions in equation order.
pub type Terms = Vec<((i64, i64), Expr)>;
pub fn insert(d: &mut Terms, key: (i64, i64), value: Expr) -> Result<()> {
    match d.iter_mut().find(|(k, _)| *k == key) {
        Some((_, e)) => *e = add(e, &value)?,
        None => d.push((key, value)),
    }
    Ok(())
}
pub fn recurrence_of(alg: &Arc<Alg>, n: &Expr, d: &Terms, lower: i64, upper: i64) -> Result<Op> {
    let mut sol = Vec::new();
    let shifted = sub(n, &int(lower))?;
    for j in lower..=upper {
        let mut sum = int(0);
        for (k, v) in d {
            if k.0 == j {
                sum = add(&sum, &crate::ctx().subs(v, n, &shifted)?)?;
            }
        }
        sol.push(sum);
    }
    let coeffs = sol
        .iter()
        .map(|e| alg.base.from_sympy(e))
        .collect::<Result<_>>()?;
    Ok(Op::new(coeffs, alg))
}
pub fn max_int_root(rec: &Op, n: &Expr) -> Result<Option<i64>> {
    let roots = crate::util::roots(
        &rec.base().to_sympy(rec.coeffs.last().unwrap()),
        n,
        Some("Z"),
    )?;
    Ok(roots
        .iter()
        .filter_map(|(r, _)| crate::util::as_i64(r))
        .max()
        .map(|n| n + 1))
}

/// Extend exactly as the source recurrence does, including its indexing
/// and order of coefficient accumulation. No numeric approximation occurs.
pub fn extend(seq: &HSeq, n: i64) -> Result<Vec<Expr>> {
    let l = seq.u0.len() as i64 - 1;
    let k = seq.rec.order() as i64;
    let b = seq.rec.base();
    let sq = fracs(b, &seq.rec)?;
    let subv = (0..k as usize)
        .map(|i| b.fquo(&b.fneg(&sq[i])?, &sq[k as usize]))
        .collect::<Result<Vec<_>>>()?;
    let mut sol = seq.u0.clone();
    if l + 1 < n {
        for i in (l + 1 - k)..(n - k) {
            let mut coefficient = int(0);
            for (j, s) in subv.iter().enumerate() {
                let j = j as i64;
                if i + j >= 0 {
                    let term = mul(&b.fsubs(s, &int(i))?, &sol[(i + j) as usize])?;
                    coefficient = add(&coefficient, &term)?;
                }
            }
            sol.push(coefficient);
        }
    }
    Ok(sol)
}
