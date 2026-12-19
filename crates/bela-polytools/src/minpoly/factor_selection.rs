use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyFactorSelectionContext {
    /// `_choose_factor(factors, x, v, dom)`: the index of the factor with
    /// root `v`.
    fn minpoly_choose_factor(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<usize>;
}

impl MinpolyFactorSelectionContext for crate::Context {
    fn minpoly_choose_factor(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<usize> {
        if factors.len() == 1 {
            return Ok(0);
        }
        if is_number(v) {
            if let Some(i) = self.mp_choose_numeric(factors, x, v)? {
                return i.ok_or_else(|| self.mp_multiple_candidates(v));
            }
        }
        self.mp_choose_symbolic(factors, x, v, dom)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyFactorSelectionContextInternal {
    /// `_choose_factor(factors, x, v, dom)`: the factor with root `v`.
    fn mp_choose_factor(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<Expr>;
    fn mp_multiple_candidates(&self, v: &Expr) -> Error;
    /// `_choose_factor` for a number `v` and factors over QQ: the values
    /// of the factors at `v`, computed to 200 digits as SymPy's are, decide
    /// at once. `Ok(None)` when this doesn't apply; `Ok(Some(None))` when
    /// no factor stands out.
    fn mp_choose_numeric(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
    ) -> Result<Option<Option<usize>>>;
    /// `_choose_factor` as SymPy runs it: substitute integer points for the
    /// domain's symbols and evaluate.
    fn mp_choose_symbolic(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<usize>;
}

impl MinpolyFactorSelectionContextInternal for crate::Context {
    fn mp_choose_factor(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<Expr> {
        Ok(factors[self.minpoly_choose_factor(factors, x, v, dom)?].clone())
    }
    fn mp_multiple_candidates(&self, v: &Expr) -> Error {
        not_impl(format!(
            "multiple candidates for the minimal polynomial of {}",
            to_str(v)
        ))
    }
    fn mp_choose_numeric(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
    ) -> Result<Option<Option<usize>>> {
        use bela_mp::mpc::{mpc_abs, mpc_add, mpc_mul};
        use bela_mp::mpf::{from_int, from_rational, mpf_gt, mpf_mul};
        const RND: bela_mp::Rnd = bela_mp::Rnd::Nearest;
        let mut coeffs: Vec<Vec<(BigInt, BigInt)>> = vec![];
        for f in factors {
            let free = self.free_symbols(f);
            if free.iter().any(|s| s != x) {
                return Ok(None);
            }
            let Ok(Ok(p)) = self.poly_from_expr(f, std::slice::from_ref(x)) else {
                return Ok(None);
            };
            if !matches!(p.dom, Dom::ZZ | Dom::QQ) {
                return Ok(None);
            }
            let mut cs = vec![];
            for c in self.poly_all_coeffs(&p)? {
                match fraction(&c) {
                    Some(f) => cs.push(f),
                    None => return Ok(None),
                }
            }
            coeffs.push(cs);
        }
        let prec = crate::dps_to_prec(200) + 30;
        let Some(z) = self.evalf_complex(v, prec) else {
            return Ok(None);
        };
        let mut vals: Vec<(Mpf, usize)> = vec![];
        for (i, cs) in coeffs.iter().enumerate() {
            let mut acc = (Mpf::zero(), Mpf::zero());
            for (p, q) in cs {
                let c = from_rational(p, q, prec, RND).map_err(|e| not_impl(format!("{e:?}")))?;
                acc = mpc_add(&mpc_mul(&acc, &z, prec, RND), &(c, Mpf::zero()), prec, RND);
            }
            let a = mpc_abs(&acc, prec, RND).map_err(|e| not_impl(format!("{e:?}")))?;
            vals.push((a, i));
        }
        vals.sort_by(|a, b| {
            bela_mp::mpf::mpf_cmp(&a.0, &b.0)
                .cmp(&0)
                .then(a.1.cmp(&b.1))
        });
        // `factors[0]` of no factors (a number for `x` leaves none).
        match vals.len() {
            0 => return Err(Error::Index("list index out of range".into())),
            1 => return Ok(Some(Some(vals[0].1))),
            _ => {}
        }
        let (a, ix) = &vals[0];
        let b = &vals[1].0;
        let big = mpf_mul(a, &from_int(1_000_000, prec, RND), prec, RND);
        Ok(Some(mpf_gt(b, &big).then_some(*ix)))
    }
    fn mp_choose_symbolic(
        &self,
        factors: &[Expr],
        x: &Expr,
        v: &Expr,
        dom: &MinpolyDomain,
    ) -> Result<usize> {
        let opts = crate::EvalfOptions::default();
        let ev = |e: &Expr, n: i64| -> Result<Expr> {
            self.evalf(e, n, &opts)
                .map_err(|e| not_impl(format!("evalf: {e:?}")))
        };
        let prec = 200;
        let bound = 5;
        let symbols = &dom.symbols;
        let mut prec1 = 10;
        let mut points: Vec<(Expr, Expr)> =
            symbols.iter().map(|s| (s.clone(), self.zero())).collect();
        let map: crate::hash::ExprMap<Expr> = [(x.clone(), v.clone())].into_iter().collect();
        let mut fe = vec![];
        for f in factors {
            let mut g = crate::subs::xreplace(std::slice::from_ref(f), &map)?.remove(0);
            if is_number(v) {
                g = ev(&g, prec)?;
            }
            fe.push(g);
        }
        while prec1 <= prec {
            for n in combinations_with_replacement(bound, symbols.len()) {
                for (slot, i) in points.iter_mut().zip(&n) {
                    slot.1 = self.int(*i as i64);
                }
                let mut candidates: Vec<(Expr, usize)> = vec![];
                for (i, f) in fe.iter().enumerate() {
                    let mut g = f.clone();
                    for (s, val) in &points {
                        g = self.subs(&g, s, val)?;
                    }
                    let g = ev(&g, prec1)?;
                    candidates.push((self.func_(Func::Abs, vec![g]), i));
                }
                let illegal = |e: &Expr| {
                    matches!(
                        e.node(),
                        Node::Special(
                            Special::NaN
                                | Special::Infinity
                                | Special::NegativeInfinity
                                | Special::ComplexInfinity
                        )
                    )
                };
                if candidates.iter().any(|(c, _)| illegal(c)) {
                    continue;
                }
                let mut nums = vec![];
                for (c, i) in &candidates {
                    match c.as_number() {
                        Some(n) => nums.push((n.clone(), *i)),
                        None => {
                            return Err(Error::Type(
                                "cannot determine truth value of Relational".into(),
                            ));
                        }
                    }
                }
                nums.sort_by(|a, b| a.0.cmp_value(&b.0).then(a.1.cmp(&b.1)));
                let (a, ix) = &nums[0];
                let b = &nums[1].0;
                let big = self.mp_m2(&self.number(a.clone()), &self.mp_int(1_000_000));
                let big = big.as_number().cloned().unwrap_or_else(|| a.clone());
                if b.cmp_value(&big) == std::cmp::Ordering::Greater {
                    return Ok(*ix);
                }
            }
            prec1 *= 2;
        }
        Err(self.mp_multiple_candidates(v))
    }
}
