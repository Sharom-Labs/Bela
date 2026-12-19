//! `couple` and `uncouple`: tensor products of spin states as coupled
//! states by Clebsch-Gordan coefficients, and back.
#[allow(unused_imports)]
use crate::prelude::*;

use super::coupled::{
    CoupledN, build_coupled, coupled_class, coupled_of, py_index, spin_class, uncoupled_class,
};
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::quantum::qexpr::{class_name, qsympify};
use crate::quantum::registry::{QArg, QRole, info, is};
use crate::{Compound, Expr, Node, Result};

/// `binomial(n, k)` of Python integers (`k >= 0`), as SymPy evaluates it.
fn binomial(n: i64, k: i64) -> i64 {
    if k < 0 {
        return 0;
    }
    if n < 0 {
        // (-1)**k * binomial(k - n - 1, k)
        let b = binomial(k - n - 1, k);
        return if k % 2 == 0 { b } else { -b };
    }
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut r: i128 = 1;
    for i in 0..k {
        r = r * (n - i) as i128 / (i + 1) as i128;
    }
    r as i64
}

/// `_confignum_to_difflist(config_num, diff, list_len)`.
fn confignum_to_difflist(mut config_num: i64, mut diff: i64, list_len: usize) -> Vec<i64> {
    let mut out = vec![];
    for n in 0..list_len {
        let prev = diff;
        let rem_spots = (list_len - n - 1) as i64;
        let mut rem = binomial(diff + rem_spots - 1, diff);
        while config_num >= rem {
            config_num -= rem;
            diff -= 1;
            rem = binomial(diff + rem_spots - 1, diff);
        }
        out.push(prev - diff);
    }
    out
}

/// The items of a Python sequence argument.
fn items(a: &QArg) -> Option<Vec<QArg>> {
    match a {
        QArg::List(v) => Some(v.clone()),
        QArg::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(QArg::Expr).collect())
        }
        _ => None,
    }
}

/// The distinct subexpressions of `e` satisfying `p` (`expr.atoms(cls)`).
fn atoms_of(e: &Expr, p: impl Fn(&Expr) -> bool) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if p(&n) && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn class_of_node(e: &Expr) -> OpaqueClass {
    match e.node() {
        Node::Opaque(c, _) => c.clone(),
        _ => unreachable!("a quantum object"),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumSpinCoupleContext {
    /// `couple(expr, jcoupling_list=None)`.
    fn spin_couple(&self, expr: &Expr, jcoupling_list: &QArg) -> Result<Expr>;
    /// `uncouple(expr, jn=None, jcoupling_list=None)`.
    fn spin_uncouple(&self, expr: &Expr, jn: &QArg, jcoupling_list: &QArg) -> Result<Expr>;
}

impl QuantumSpinCoupleContext for crate::Context {
    fn spin_couple(&self, expr: &Expr, jcoupling_list: &QArg) -> Result<Expr> {
        let mut expr = expr.clone();
        for tp in atoms_of(&expr, |x| is(x, QRole::TensorProduct)) {
            let states = tp.args();
            if !states.iter().all(|s| is(s, QRole::SpinState)) {
                continue;
            }
            let c0 = class_of_node(&states[0]);
            if !states.iter().all(|s| class_of_node(s) == c0) {
                return Err(Error::Type("All states must be the same basis".into()));
            }
            let new = self.couple_tp(&tp, jcoupling_list)?;
            expr = self.subs(&expr, &tp, &new)?;
        }
        Ok(expr)
    }
    fn spin_uncouple(&self, expr: &Expr, jn: &QArg, jcoupling_list: &QArg) -> Result<Expr> {
        let mut expr = expr.clone();
        for state in atoms_of(&expr, |x| is(x, QRole::SpinState)) {
            let new = self.uncouple_state(&state, jn, jcoupling_list)?;
            expr = self.subs(&expr, &state, &new)?;
        }
        Ok(expr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinCoupleContextInternal {
    fn cg_doit(&self, t: &[Expr; 6]) -> Result<Expr>;
    fn sum_n(&self, xs: &[i64], vals: &[Expr]) -> Expr;
    /// `_couple(tp, jcoupling_list)`.
    fn couple_tp(&self, tp: &Expr, jcoupling_list: &QArg) -> Result<Expr>;
    /// `_uncouple(state, jn, jcoupling_list)`.
    fn uncouple_state(&self, state: &Expr, jn: &QArg, jcoupling_list: &QArg) -> Result<Expr>;
}

impl QuantumSpinCoupleContextInternal for crate::Context {
    fn cg_doit(&self, t: &[Expr; 6]) -> Result<Expr> {
        let cg = self.q_role_new(QRole::CG, t.to_vec())?;
        self.coefficient_doit(&cg)
    }
    fn sum_n(&self, xs: &[i64], vals: &[Expr]) -> Expr {
        self.add_(xs.iter().map(|x| vals[(*x - 1) as usize].clone()).collect())
    }
    fn couple_tp(&self, tp: &Expr, jcoupling_list: &QArg) -> Result<Expr> {
        let states = tp.args();
        let first = &states[0];
        let evect = spin_class(first).and_then(coupled_class).ok_or_else(|| {
            Error::Attribute(format!(
                "type object '{}' has no attribute 'coupled_class'",
                class_name(first)
            ))
        })?;
        let pairs: Vec<Vec<Expr>> = match jcoupling_list {
            QArg::None => (1..states.len())
                .map(|n| vec![self.one(), self.integer(n as i64 + 1)])
                .collect(),
            a => items(a)
                .ok_or_else(|| {
                    Error::Type(format!(
                        "object of type '{}' has no len()",
                        match a {
                            QArg::Int(_) => "int".to_string(),
                            QArg::Expr(e) => class_name(e),
                            _ => "object".into(),
                        }
                    ))
                })?
                .into_iter()
                .map(|p| {
                    items(&p)
                        .ok_or_else(|| Error::Type("object has no len()".into()))?
                        .into_iter()
                        .map(qsympify)
                        .collect::<Result<Vec<_>>>()
                })
                .collect::<Result<Vec<_>>>()?,
        };
        if pairs.len() != states.len() - 1 {
            return Err(Error::Type(format!(
                "jcoupling_list must be length {}, got {}",
                states.len() - 1,
                pairs.len()
            )));
        }
        if !pairs.iter().all(|p| p.len() == 2) {
            return Err(Error::InvalidArgument(
                "Each coupling must define 2 spaces".into(),
            ));
        }
        if pairs.iter().any(|p| p[0] == p[1]) {
            return Err(Error::InvalidArgument(
                "Spin spaces cannot couple to themselves".into(),
            ));
        }
        let pairs: Vec<(i64, i64)> = pairs
            .iter()
            .map(|p| Ok((py_index(&p[0])?, py_index(&p[1])?)))
            .collect::<Result<Vec<_>>>()?;
        let len = states.len() as i64;
        let slot = |n: i64| -> Result<usize> {
            let k = if n - 1 < 0 { n - 1 + len } else { n - 1 };
            if k < 0 || k >= len {
                return Err(Error::Index("list index out of range".into()));
            }
            Ok(k as usize)
        };
        let mut j_test = vec![0i64; states.len()];
        for &(n1, n2) in &pairs {
            if j_test[slot(n1)?] == -1 || j_test[slot(n2)?] == -1 {
                return Err(Error::InvalidArgument(
                    "Spaces coupling j_n's are referenced by smallest n value".into(),
                ));
            }
            j_test[slot(n1.max(n2))?] = -1;
        }
        let jn: Vec<Expr> = states.iter().map(|s| s.args()[0].clone()).collect();
        let mn: Vec<Expr> = states.iter().map(|s| s.args()[1].clone()).collect();
        let mut coupling_list: CoupledN = vec![];
        let mut n_list: Vec<Vec<i64>> = (1..=len).map(|i| vec![i]).collect();
        for &(n1, n2) in &pairs {
            let j1_n = n_list[slot(n1)?].clone();
            let j2_n = n_list[slot(n2)?].clone();
            let mut s: Vec<i64> = j1_n.iter().chain(&j2_n).copied().collect();
            s.sort();
            coupling_list.push((j1_n, j2_n));
            n_list[slot(n1.min(n2))?] = s;
        }
        let num = crate::assume::is_number;
        let jn_t = self.tuple(&jn)?;
        if states
            .iter()
            .all(|s| num(&s.args()[0]) && num(&s.args()[1]))
        {
            let diff_max: Vec<Expr> = coupling_list
                .iter()
                .map(|(a, b)| {
                    self.add_(
                        a.iter()
                            .chain(b)
                            .map(|n| {
                                let k = (*n - 1) as usize;
                                self.sub_(&jn[k], &mn[k])
                            })
                            .collect(),
                    )
                })
                .collect();
            let top = py_index(diff_max.last().unwrap())?;
            let mut result = vec![];
            let n = coupling_list.len();
            for diff in 0..=top {
                let tot = binomial(diff + n as i64 - 1, diff);
                for config_num in 0..tot {
                    let diff_list = confignum_to_difflist(config_num, diff, n);
                    if diff_list
                        .iter()
                        .zip(&diff_max)
                        .any(|(d, m)| self.is_gt(&self.integer(*d), m) == Some(true))
                    {
                        continue;
                    }
                    let mut cg_terms: Vec<[Expr; 6]> = vec![];
                    let mut coupled_j = jn.clone();
                    let mut jcoupling = vec![];
                    let (mut j3, mut m3) = (self.zero(), self.zero());
                    for ((j1_n, j2_n), d) in coupling_list.iter().zip(&diff_list) {
                        let min1 = *j1_n.iter().min().unwrap();
                        let min2 = *j2_n.iter().min().unwrap();
                        let j1 = coupled_j[(min1 - 1) as usize].clone();
                        let j2 = coupled_j[(min2 - 1) as usize].clone();
                        j3 = self.sub_(&self.add_(vec![j1.clone(), j2.clone()]), &self.integer(*d));
                        coupled_j[(min1.min(min2) - 1) as usize] = j3.clone();
                        let m1 = self.sum_n(j1_n, &mn);
                        let m2 = self.sum_n(j2_n, &mn);
                        m3 = self.add_(vec![m1.clone(), m2.clone()]);
                        cg_terms.push([j1, m1, j2, m2, j3.clone(), m3.clone()]);
                        jcoupling.push(self.tuple(&[
                            self.integer(min1),
                            self.integer(min2),
                            j3.clone(),
                        ])?);
                    }
                    let bad = cg_terms.iter().any(|t| {
                        let am = self.func(crate::Func::Abs, std::slice::from_ref(&t[5]));
                        am.is_ok_and(|am| self.is_gt(&am, &t[4]) == Some(true))
                    }) || cg_terms.iter().any(|t| {
                        self.is_lt(&self.add_(vec![t[0].clone(), t[2].clone()]), &t[4])
                            == Some(true)
                    }) || cg_terms.iter().any(|t| {
                        let d = self.func(crate::Func::Abs, &[self.sub_(&t[0], &t[2])]);
                        d.is_ok_and(|d| self.is_gt(&d, &t[4]) == Some(true))
                    });
                    if bad {
                        continue;
                    }
                    let coeff = self.mul_(
                        cg_terms
                            .iter()
                            .map(|t| self.cg_doit(t))
                            .collect::<Result<Vec<_>>>()?,
                    );
                    let state = self
                        .q_role_new(evect, vec![j3, m3, jn_t.clone(), self.tuple(&jcoupling)?])?;
                    result.push(self.mul_(vec![coeff, state]));
                }
            }
            return Ok(self.add_(result));
        }
        let mut cg_terms = vec![];
        let mut jcoupling = vec![];
        let mut sum_terms = vec![];
        let mut coupled_j = jn.clone();
        let (mut j3, mut m3) = (self.zero(), self.zero());
        for (j1_n, j2_n) in &coupling_list {
            let min1 = *j1_n.iter().min().unwrap();
            let min2 = *j2_n.iter().min().unwrap();
            let j1 = coupled_j[(min1 - 1) as usize].clone();
            let j2 = coupled_j[(min2 - 1) as usize].clone();
            j3 = if j1_n.len() + j2_n.len() == states.len() {
                self.symbol("j")
            } else {
                let name: String = j1_n.iter().chain(j2_n).map(|n| n.to_string()).collect();
                self.symbol(&format!("j{name}"))
            };
            coupled_j[(min1.min(min2) - 1) as usize] = j3.clone();
            let m1 = self.sum_n(j1_n, &mn);
            let m2 = self.sum_n(j2_n, &mn);
            m3 = self.add_(vec![m1.clone(), m2.clone()]);
            cg_terms.push(self.q_role_new(
                QRole::CG,
                vec![j1.clone(), m1, j2.clone(), m2, j3.clone(), m3.clone()],
            )?);
            jcoupling.push(self.tuple(&[self.integer(min1), self.integer(min2), j3.clone()])?);
            sum_terms.push(self.tuple(&[j3.clone(), m3.clone(), self.add_(vec![j1, j2])])?);
        }
        let coeff = self.mul_(cg_terms);
        let state = self.q_role_new(evect, vec![j3, m3, jn_t, self.tuple(&jcoupling)?])?;
        self.limits_new(Compound::Sum, &self.mul_(vec![coeff, state]), &sum_terms, 1)
    }
    fn uncouple_state(&self, state: &Expr, jn: &QArg, jcoupling_list: &QArg) -> Result<Expr> {
        let i = info(state).ok_or_else(|| Error::Type("state must be a spin state".into()))?;
        let (jn, coupled_n, coupled_jn, evect): (Vec<Expr>, CoupledN, Vec<Expr>, OpaqueClass) =
            if i.is(QRole::CoupledSpinState) {
                let (cn, cj) = coupled_of(state)?;
                let role = spin_class(state).and_then(uncoupled_class).ok_or_else(|| {
                    Error::Attribute(format!(
                        "type object '{}' has no attribute 'uncoupled_class'",
                        i.name()
                    ))
                })?;
                (
                    state.args()[2].args().to_vec(),
                    cn,
                    cj,
                    crate::quantum::qexpr::class_of(role)?,
                )
            } else if i.is(QRole::SpinState) {
                if matches!(jn, QArg::None) {
                    return Err(Error::InvalidArgument(
                        "Must specify j-values for coupled state".into(),
                    ));
                }
                let QArg::List(jv) = jn else {
                    return Err(Error::Type("jn must be list or tuple".into()));
                };
                let jv = jv
                    .iter()
                    .cloned()
                    .map(qsympify)
                    .collect::<Result<Vec<_>>>()?;
                let jc: Vec<[Expr; 3]> = match jcoupling_list {
                    QArg::None => (1..jv.len())
                        .map(|k| {
                            [
                                self.one(),
                                self.integer(1 + k as i64),
                                self.add_(jv[..=k].to_vec()),
                            ]
                        })
                        .collect(),
                    QArg::List(v) => v
                        .iter()
                        .map(|t| {
                            let t = items(t)
                                .ok_or_else(|| Error::Type("cannot unpack non-iterable".into()))?;
                            if t.len() != 3 {
                                return Err(Error::InvalidArgument(format!(
                                    "{} values to unpack (expected 3, got {})",
                                    if t.len() < 3 {
                                        "not enough"
                                    } else {
                                        "too many"
                                    },
                                    t.len()
                                )));
                            }
                            Ok([
                                qsympify(t[0].clone())?,
                                qsympify(t[1].clone())?,
                                qsympify(t[2].clone())?,
                            ])
                        })
                        .collect::<Result<Vec<_>>>()?,
                    _ => return Err(Error::Type("jcoupling must be a list or tuple".into())),
                };
                if jc.len() + 1 != jv.len() {
                    return Err(Error::InvalidArgument(
                        "Must specify 2 fewer coupling terms than the number of j values".into(),
                    ));
                }
                let (cn, cj) = build_coupled(&jc, jv.len())?;
                (jv, cn, cj, class_of_node(state))
            } else {
                return Err(Error::Type("state must be a spin state".into()));
            };
        let (j, m) = (&state.args()[0], &state.args()[1]);
        let mut coupling_list = vec![];
        let mut j_list = jn.clone();
        for (j3, (n1, n2)) in coupled_jn.iter().zip(&coupled_n) {
            let j1 = j_list[(n1[0] - 1) as usize].clone();
            let j2 = j_list[(n2[0] - 1) as usize].clone();
            coupling_list.push((n1.clone(), n2.clone(), j1, j2, j3.clone()));
            let k = *n1.iter().chain(n2).min().unwrap();
            j_list[(k - 1) as usize] = j3.clone();
        }
        let num = crate::assume::is_number;
        if num(j) && num(m) {
            let diff_max: Vec<Expr> = jn
                .iter()
                .map(|x| self.mul_(vec![self.integer(2), x.clone()]))
                .collect();
            let diff = py_index(&self.sub_(&self.add_(jn.clone()), m))?;
            let n = jn.len();
            let tot = binomial(diff + n as i64 - 1, diff);
            let mut result = vec![];
            for config_num in 0..tot {
                let diff_list = confignum_to_difflist(config_num, diff, n);
                if diff_list
                    .iter()
                    .zip(&diff_max)
                    .any(|(d, p)| self.is_gt(&self.integer(*d), p) == Some(true))
                {
                    continue;
                }
                let mvals: Vec<Expr> = jn
                    .iter()
                    .zip(&diff_list)
                    .map(|(x, d)| self.sub_(x, &self.integer(*d)))
                    .collect();
                let mut coeffs = vec![];
                for (j1_n, j2_n, j1, j2, j3) in &coupling_list {
                    let m1 = self.sum_n(j1_n, &mvals);
                    let m2 = self.sum_n(j2_n, &mvals);
                    let m3 = self.add_(vec![m1.clone(), m2.clone()]);
                    coeffs.push(self.cg_doit(&[j1.clone(), m1, j2.clone(), m2, j3.clone(), m3])?);
                }
                let parts = jn
                    .iter()
                    .zip(&mvals)
                    .map(|(x, mv)| self.q_new(&evect, vec![x.clone(), mv.clone()]))
                    .collect::<Result<Vec<_>>>()?;
                let tp = self.q_role_new(QRole::TensorProduct, parts)?;
                result.push(self.mul_(vec![self.mul_(coeffs), tp]));
            }
            return Ok(self.add_(result));
        }
        let mvals: Vec<Expr> = (1..=jn.len())
            .map(|k| self.symbol(&format!("m{k}")))
            .collect();
        let last = coupling_list.len().saturating_sub(1);
        let mut cgs = vec![];
        for (k, (j1_n, j2_n, j1, j2, j3)) in coupling_list.iter().enumerate() {
            let m1 = self.sum_n(j1_n, &mvals);
            let m2 = self.sum_n(j2_n, &mvals);
            let (jj, mm) = if k == last {
                (j.clone(), m.clone())
            } else {
                let both: Vec<i64> = j1_n.iter().chain(j2_n).copied().collect();
                (j3.clone(), self.sum_n(&both, &mvals))
            };
            cgs.push(self.q_role_new(QRole::CG, vec![j1.clone(), m1, j2.clone(), m2, jj, mm])?);
        }
        let sum_terms = jn
            .iter()
            .zip(&mvals)
            .map(|(x, mv)| self.tuple(&[mv.clone(), self.neg_(x), x.clone()]))
            .collect::<Result<Vec<_>>>()?;
        let parts = jn
            .iter()
            .zip(&mvals)
            .map(|(x, mv)| self.q_new(&evect, vec![x.clone(), mv.clone()]))
            .collect::<Result<Vec<_>>>()?;
        let tp = self.q_role_new(QRole::TensorProduct, parts)?;
        let f = self.mul_(vec![self.mul_(cgs), tp]);
        self.limits_new(Compound::Sum, &f, &sum_terms, 1)
    }
}
