//! `cg_simp` (`cg.py`): simplifying sums and products of Clebsch-Gordan
//! coefficients with the Varshalovich identities 8.7.1 and 8.7.2.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QRole, is};
use crate::build::matching::Repl;
use crate::error::Error;
use crate::order::sympy_args;
use crate::{Compound, Expr, Func, Node, Result};

/// `e.has(CG)`.
fn has_cg(e: &Expr) -> bool {
    is(e, QRole::CG) || e.args().iter().any(has_cg)
}

fn is_sum(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Sum, _))
}

/// A pattern of `_check_cg_simp`, with its wilds.
pub(crate) struct Check<'a> {
    expr: &'a Expr,
    simp: &'a Expr,
    sign: &'a Expr,
    lt: &'a Expr,
    variables: usize,
    dep: &'a [Expr],
    build_index: &'a Expr,
    index: &'a Expr,
}

/// A SymPy number used as a list index or repeat count (`__index__`).
fn py_index(e: &Expr, msg: &str) -> Result<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("cannot fit 'int' into an index-sized integer".into())),
        _ => Err(Error::Type(format!(
            "{msg} '{}'",
            super::qexpr::class_name(e)
        ))),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumCgSimpContext {
    /// `cg_simp(e)`.
    fn cg_simp(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumCgSimpContext for crate::Context {
    fn cg_simp(&self, e: &Expr) -> Result<Expr> {
        match e.node() {
            Node::Add(_) => self.cg_simp_add(e),
            _ if is_sum(e) => self.cg_simp_sum(e),
            Node::Mul(_) => {
                let args = sympy_args(e)
                    .iter()
                    .map(|a| self.cg_simp(a))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.mul_(args))
            }
            Node::Pow([b, x]) => Ok(self.pow_(&self.cg_simp(b)?, x)),
            _ => Ok(e.clone()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumCgSimpContextInternal {
    fn cg(&self, a: [&Expr; 6]) -> Result<Expr>;
    fn wild_(&self, name: &str) -> Result<Expr>;
    /// `_cg_simp_add(e)`.
    fn cg_simp_add(&self, e: &Expr) -> Result<Expr>;
    fn check_varsh_871_1(&self, terms: &mut Vec<Expr>) -> Result<Expr>;
    fn check_varsh_871_2(&self, terms: &mut Vec<Expr>) -> Result<Expr>;
    fn check_varsh_872_9(&self, terms: &mut Vec<Expr>) -> Result<Expr>;
    /// `_check_cg_simp(expr, simp, sign, lt, term_list, variables,
    /// dep_variables, build_index_expr, index_expr)`.
    fn check_cg_simp(&self, k: &Check<'_>, terms: &mut Vec<Expr>) -> Result<Expr>;
    /// `_check_cg(cg_term, expr, length, sign)`.
    fn check_cg(
        &self,
        term: &Expr,
        expr: &Expr,
        length: usize,
        sign: Option<(&Expr, &Expr)>,
    ) -> Result<Option<Repl>>;
    /// `e.subs([(old, new), ...])`: in order.
    fn cg_subs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
    /// `a < b` as Python's `bool()` of it.
    fn cg_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `min(*items)`.
    fn cg_min(&self, items: &[Expr]) -> Result<Expr>;
    /// `_cg_simp_sum(e)`.
    fn cg_simp_sum(&self, e: &Expr) -> Result<Expr>;
    fn sum_of(&self, f: &Expr, limits: &[[&Expr; 3]]) -> Result<Expr>;
    fn check_varsh_sum_871_1(&self, e: &Expr) -> Result<Expr>;
    fn check_varsh_sum_871_2(&self, e: &Expr) -> Result<Expr>;
    fn check_varsh_sum_872_4(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumCgSimpContextInternal for crate::Context {
    fn cg(&self, a: [&Expr; 6]) -> Result<Expr> {
        self.q_role_new(QRole::CG, a.iter().map(|x| (*x).clone()).collect())
    }
    fn wild_(&self, name: &str) -> Result<Expr> {
        self.wild(name, &[], vec![], vec![])
    }
    fn cg_simp_add(&self, e: &Expr) -> Result<Expr> {
        let mut cg_part = vec![];
        let mut other_part = vec![];
        let e = self.expand(e)?;
        for arg in sympy_args(&e) {
            if has_cg(&arg) {
                if is_sum(&arg) {
                    other_part.push(self.cg_simp_sum(&arg)?);
                } else if matches!(arg.node(), Node::Mul(_)) {
                    let mut terms = self.one();
                    for term in sympy_args(&arg) {
                        let t = if is_sum(&term) {
                            self.cg_simp_sum(&term)?
                        } else {
                            term
                        };
                        terms = self.mul_(vec![terms, t]);
                    }
                    if has_cg(&terms) {
                        cg_part.push(terms);
                    } else {
                        other_part.push(terms);
                    }
                } else {
                    cg_part.push(arg);
                }
            } else {
                other_part.push(arg);
            }
        }
        let other = self.check_varsh_871_1(&mut cg_part)?;
        other_part.push(other);
        let other = self.check_varsh_871_2(&mut cg_part)?;
        other_part.push(other);
        let other = self.check_varsh_872_9(&mut cg_part)?;
        other_part.push(other);
        Ok(self.add_(vec![self.add_(cg_part), self.add_(other_part)]))
    }
    fn check_varsh_871_1(&self, terms: &mut Vec<Expr>) -> Result<Expr> {
        let [a, alpha, b, lt] = ["a", "alpha", "b", "lt"].map(|n| self.wild_(n));
        let (a, alpha, b, lt) = (a?, alpha?, b?, lt?);
        let zero = self.zero();
        let expr = self.mul_(vec![
            lt.clone(),
            self.cg([&a, &alpha, &b, &zero, &a, &alpha])?,
        ]);
        let two_a1 = self.add_(vec![
            self.mul_(vec![self.integer(2), a.clone()]),
            self.one(),
        ]);
        let simp = self.mul_(vec![
            two_a1.clone(),
            self.func(Func::KroneckerDelta, &[b.clone(), zero])?,
        ]);
        let sign = self.div_(&lt, &self.func(Func::Abs, std::slice::from_ref(&lt))?);
        let index = self.add_(vec![a.clone(), alpha.clone()]);
        self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &simp,
                sign: &sign,
                lt: &lt,
                variables: 4,
                dep: &[a, b],
                build_index: &two_a1,
                index: &index,
            },
            terms,
        )
    }
    fn check_varsh_871_2(&self, terms: &mut Vec<Expr>) -> Result<Expr> {
        let [a, alpha, c, lt] = ["a", "alpha", "c", "lt"].map(|n| self.wild_(n));
        let (a, alpha, c, lt) = (a?, alpha?, c?, lt?);
        let zero = self.zero();
        let malpha = self.neg_(&alpha);
        let expr = self.mul_(vec![
            lt.clone(),
            self.cg([&a, &alpha, &a, &malpha, &c, &zero])?,
        ]);
        let two_a1 = self.add_(vec![
            self.mul_(vec![self.integer(2), a.clone()]),
            self.one(),
        ]);
        let simp = self.mul_(vec![
            self.sqrt(&two_a1)?,
            self.func(Func::KroneckerDelta, &[c.clone(), zero])?,
        ]);
        let sign = self.mul_(vec![
            self.pow_(&self.integer(-1), &self.sub_(&a, &alpha)),
            self.div_(&lt, &self.func(Func::Abs, std::slice::from_ref(&lt))?),
        ]);
        let index = self.add_(vec![a.clone(), alpha.clone()]);
        self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &simp,
                sign: &sign,
                lt: &lt,
                variables: 4,
                dep: &[a, c],
                build_index: &two_a1,
                index: &index,
            },
            terms,
        )
    }
    fn check_varsh_872_9(&self, terms: &mut Vec<Expr>) -> Result<Expr> {
        let names = [
            "a", "alpha", "alphap", "b", "beta", "betap", "c", "gamma", "lt",
        ];
        let w = names
            .iter()
            .map(|n| self.wild_(n))
            .collect::<Result<Vec<_>>>()?;
        let [a, alpha, alphap, b, beta, betap, c, gamma, lt] =
            std::array::from_fn(|i| w[i].clone());
        let one = self.one();
        let cg1 = self.cg([&a, &alpha, &b, &beta, &c, &gamma])?;
        // Case alpha == alphap, beta == betap
        let expr = self.mul_(vec![lt.clone(), self.pow_(&cg1, &self.integer(2))]);
        let sign = self.div_(&lt, &self.func(Func::Abs, std::slice::from_ref(&lt))?);
        let numeric_build = |x: &Expr, y: &Expr| -> Result<Expr> {
            use crate::Compound as C;
            let pw = self.piecewise_new(
                vec![
                    (x.clone(), self.relational(C::StrictGreaterThan, x, y)?),
                    (self.zero(), self.relational(C::Equality, x, y)?),
                    (y.clone(), self.relational(C::StrictGreaterThan, y, x)?),
                ],
                true,
            )?;
            Ok(self.sub_(&self.add_(vec![a.clone(), b.clone(), one.clone()]), &pw))
        };
        let x = self.func(Func::Abs, &[self.sub_(&a, &b)])?;
        let y = self.func(Func::Abs, &[self.add_(vec![alpha.clone(), beta.clone()])])?;
        let build_num = numeric_build(&x, &y)?;
        let index_num = self.sub_(&self.add_(vec![a.clone(), b.clone()]), &c);
        let ys = self.add_(vec![a.clone(), b.clone()]);
        let build_sym = self.mul_(vec![
            self.sub_(&self.add_(vec![ys.clone(), one.clone()]), &x),
            self.add_(vec![x.clone(), ys.clone(), one.clone()]),
        ]);
        let index_sym = self.add_(vec![
            self.mul_(vec![
                self.sub_(&c, &x),
                self.add_(vec![x.clone(), c.clone()]),
            ]),
            c.clone(),
            gamma.clone(),
        ]);
        let dep1 = [a.clone(), alpha.clone(), b.clone(), beta.clone()];
        let other1 = self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &one,
                sign: &sign,
                lt: &lt,
                variables: 7,
                dep: &dep1,
                build_index: &build_num,
                index: &index_num,
            },
            terms,
        )?;
        let other2 = self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &one,
                sign: &sign,
                lt: &lt,
                variables: 7,
                dep: &dep1,
                build_index: &build_sym,
                index: &index_sym,
            },
            terms,
        )?;
        // Case alpha != alphap or beta != betap
        let cg2 = self.cg([&a, &alphap, &b, &betap, &c, &gamma])?;
        let expr = self.mul_(vec![cg1, cg2]);
        let simp = self.mul_(vec![
            self.func(Func::KroneckerDelta, &[alpha.clone(), alphap.clone()])?,
            self.func(Func::KroneckerDelta, &[beta.clone(), betap.clone()])?,
        ]);
        let dep2 = [
            a.clone(),
            alpha.clone(),
            alphap.clone(),
            b.clone(),
            beta.clone(),
            betap.clone(),
        ];
        let _other3 = self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &simp,
                sign: &one,
                lt: &one,
                variables: 8,
                dep: &dep2,
                build_index: &build_num,
                index: &index_num,
            },
            terms,
        )?;
        let other4 = self.check_cg_simp(
            &Check {
                expr: &expr,
                simp: &simp,
                sign: &one,
                lt: &one,
                variables: 8,
                dep: &dep2,
                build_index: &build_sym,
                index: &index_sym,
            },
            terms,
        )?;
        Ok(self.add_(vec![other1, other2, other4]))
    }
    fn check_cg_simp(&self, k: &Check<'_>, terms: &mut Vec<Expr>) -> Result<Expr> {
        let mut other = self.zero();
        let mut i = 0;
        while i < terms.len() {
            let Some(sub_1) = self.check_cg(&terms[i], k.expr, k.variables, None)? else {
                i += 1;
                continue;
            };
            let size = self.subs_dict(k.build_index, &sub_1.0)?;
            if !crate::assume::is_number(&size) {
                i += 1;
                continue;
            }
            let sub_dep: Vec<(Expr, Expr)> = k
                .dep
                .iter()
                .map(|x| {
                    let v = sub_1
                        .0
                        .iter()
                        .find(|(k, _)| k == x)
                        .map(|(_, v)| v.clone())
                        .ok_or_else(|| Error::KeyExpr(x.clone()))?;
                    Ok((x.clone(), v))
                })
                .collect::<Result<_>>()?;
            let n = py_index(&size, "can't multiply sequence by non-int of type")?;
            let mut cg_index: Vec<Option<(usize, Expr, Expr, Expr)>> =
                vec![None; n.max(0) as usize];
            let expr_dep = self.cg_subs_seq(k.expr, &sub_dep)?;
            let sign1 = self.subs_dict(k.sign, &sub_1.0)?;
            let sign_dep = self.cg_subs_seq(k.sign, &sub_dep)?;
            let index_dep = self.cg_subs_seq(k.index, &sub_dep)?;
            let expr_lt1 = self.cg_subs_seq(&self.subs_(k.expr, k.lt, &self.one())?, &sub_dep)?;
            for (j, term) in terms.iter().enumerate().skip(i) {
                let Some(sub_2) = self.check_cg(
                    term,
                    &expr_dep,
                    k.variables - k.dep.len(),
                    Some((&sign1, &sign_dep)),
                )?
                else {
                    continue;
                };
                let idx = self.subs_dict(&index_dep, &sub_2.0)?;
                if !crate::assume::is_number(&idx) {
                    continue;
                }
                let at = py_index(&idx, "list indices must be integers or slices, not")?;
                let len = cg_index.len() as i64;
                let pos = if at < 0 { at + len } else { at };
                if pos < 0 || pos >= len {
                    return Err(Error::Index("list assignment index out of range".into()));
                }
                cg_index[pos as usize] = Some((
                    j,
                    self.subs_dict(&expr_lt1, &sub_2.0)?,
                    self.subs_dict(k.lt, &sub_2.0)?,
                    self.subs_dict(&sign_dep, &sub_2.0)?,
                ));
            }
            if cg_index.iter().all(Option::is_some) {
                let cg_index: Vec<_> = cg_index.into_iter().flatten().collect();
                let abs = |x: &Expr| self.func(Func::Abs, std::slice::from_ref(x));
                let lts = cg_index
                    .iter()
                    .map(|t| abs(&t.2))
                    .collect::<Result<Vec<_>>>()?;
                let min_lt = self.cg_min(&lts)?;
                let mut indices: Vec<usize> = cg_index.iter().map(|t| t.0).collect();
                indices.sort_unstable();
                indices.reverse();
                for j in indices {
                    terms.remove(j);
                }
                for (t, a) in cg_index.iter().zip(&lts) {
                    if self.cg_lt(&min_lt, a)? {
                        let coeff = self.sub_(&t.2, &self.mul_(vec![min_lt.clone(), t.3.clone()]));
                        terms.push(self.mul_(vec![coeff, t.1.clone()]));
                    }
                }
                let s =
                    self.subs_dict(&self.mul_(vec![k.sign.clone(), k.simp.clone()]), &sub_1.0)?;
                other = self.add_(vec![other, self.mul_(vec![min_lt, s])]);
            } else {
                i += 1;
            }
        }
        Ok(other)
    }
    fn check_cg(
        &self,
        term: &Expr,
        expr: &Expr,
        length: usize,
        sign: Option<(&Expr, &Expr)>,
    ) -> Result<Option<Repl>> {
        let Some(m) = self.pattern_match(term, expr, false)? else {
            return Ok(None);
        };
        if let Some((s0, s1)) = sign
            && *s0 != self.subs_dict(s1, &m.0)?
        {
            return Ok(None);
        }
        Ok((m.0.len() == length).then_some(m))
    }
    fn cg_subs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut r = e.clone();
        for (o, n) in pairs {
            r = self.subs_(&r, o, n)?;
        }
        Ok(r)
    }
    fn cg_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        match self.is_lt(a, b) {
            Some(r) => Ok(r),
            None => Err(Error::RelationalTruth(self.relational(
                Compound::StrictLessThan,
                a,
                b,
            )?)),
        }
    }
    fn cg_min(&self, items: &[Expr]) -> Result<Expr> {
        match items {
            [] => Err(Error::Type(
                "min expected at least 1 argument, got 0".into(),
            )),
            [one] => Err(Error::Type(format!(
                "'{}' object is not iterable",
                super::qexpr::class_name(one)
            ))),
            [first, rest @ ..] => {
                let mut m = first.clone();
                for x in rest {
                    if self.cg_lt(x, &m)? {
                        m = x.clone();
                    }
                }
                Ok(m)
            }
        }
    }
    fn cg_simp_sum(&self, e: &Expr) -> Result<Expr> {
        let e = self.check_varsh_sum_871_1(e)?;
        let e = self.check_varsh_sum_871_2(&e)?;
        self.check_varsh_sum_872_4(&e)
    }
    fn sum_of(&self, f: &Expr, limits: &[[&Expr; 3]]) -> Result<Expr> {
        let lims = limits
            .iter()
            .map(|l| self.tuple(&[l[0].clone(), l[1].clone(), l[2].clone()]))
            .collect::<Result<Vec<_>>>()?;
        self.limits_new(Compound::Sum, f, &lims, 1)
    }
    fn check_varsh_sum_871_1(&self, e: &Expr) -> Result<Expr> {
        let a = self.wild_("a")?;
        let alpha = self.symbol("alpha");
        let b = self.wild_("b")?;
        let zero = self.zero();
        let ma = self.neg_(&a);
        let pat = self.sum_of(
            &self.cg([&a, &alpha, &b, &zero, &a, &alpha])?,
            &[[&alpha, &ma, &a]],
        )?;
        if let Some(m) = self.pattern_match(e, &pat, false)?
            && m.0.len() == 2
        {
            let two_a1 = self.add_(vec![
                self.mul_(vec![self.integer(2), a.clone()]),
                self.one(),
            ]);
            let r = self.mul_(vec![two_a1, self.func(Func::KroneckerDelta, &[b, zero])?]);
            return self.subs_dict(&r, &m.0);
        }
        Ok(e.clone())
    }
    fn check_varsh_sum_871_2(&self, e: &Expr) -> Result<Expr> {
        let a = self.wild_("a")?;
        let alpha = self.symbol("alpha");
        let c = self.wild_("c")?;
        let zero = self.zero();
        let ma = self.neg_(&a);
        let malpha = self.neg_(&alpha);
        let f = self.mul_(vec![
            self.pow_(&self.integer(-1), &self.sub_(&a, &alpha)),
            self.cg([&a, &alpha, &a, &malpha, &c, &zero])?,
        ]);
        let pat = self.sum_of(&f, &[[&alpha, &ma, &a]])?;
        if let Some(m) = self.pattern_match(e, &pat, false)?
            && m.0.len() == 2
        {
            let two_a1 = self.add_(vec![
                self.mul_(vec![self.integer(2), a.clone()]),
                self.one(),
            ]);
            let r = self.mul_(vec![
                self.sqrt(&two_a1)?,
                self.func(Func::KroneckerDelta, &[c, zero])?,
            ]);
            return self.subs_dict(&r, &m.0);
        }
        Ok(e.clone())
    }
    fn check_varsh_sum_872_4(&self, e: &Expr) -> Result<Expr> {
        let alpha = self.symbol("alpha");
        let beta = self.symbol("beta");
        let w = ["a", "b", "c", "cp", "gamma", "gammap"]
            .iter()
            .map(|n| self.wild_(n))
            .collect::<Result<Vec<_>>>()?;
        let [a, b, c, cp, gamma, gammap] = std::array::from_fn(|i| w[i].clone());
        let cg1 = self.cg([&a, &alpha, &b, &beta, &c, &gamma])?;
        let cg2 = self.cg([&a, &alpha, &b, &beta, &cp, &gammap])?;
        let (ma, mb) = (self.neg_(&a), self.neg_(&b));
        let lims = [[&alpha, &ma, &a], [&beta, &mb, &b]];
        let pat1 = self.sum_of(&self.mul_(vec![cg1.clone(), cg2]), &lims)?;
        if let Some(m) = self.pattern_match(e, &pat1, false)?
            && m.0.len() == 6
        {
            let r = self.mul_(vec![
                self.func(Func::KroneckerDelta, &[c, cp])?,
                self.func(Func::KroneckerDelta, &[gamma, gammap])?,
            ]);
            return self.subs_dict(&r, &m.0);
        }
        let pat2 = self.sum_of(&self.pow_(&cg1, &self.integer(2)), &lims)?;
        if let Some(m) = self.pattern_match(e, &pat2, false)?
            && m.0.len() == 4
        {
            return Ok(self.one());
        }
        Ok(e.clone())
    }
}
