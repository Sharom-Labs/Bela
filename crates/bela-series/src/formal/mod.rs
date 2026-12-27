//! Formal power series (`sympy/series/formal.py`): `fps`,
//! `FormalPowerSeries` and the finite series of its products,
//! compositions and inverses.
//!
//! A formal power series is a `Compound::Ext` node with SymPy's
//! arguments `(f, x, x0, dir, Tuple(ak, xk, ind))`: `ak` and `xk` are the
//! `SeqFormula`s of the coefficients and the powers of `x`, and `ind` the
//! terms outside them.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

mod agreement;
pub mod finite;
pub mod hyper;
pub mod hypergeometric;
pub mod ops;
mod partial_fractions;
pub mod rational;
pub mod terms;

use std::sync::OnceLock;

use agreement::FormalAgreementContextInternal;
pub use hyper::SimpleDe;
use partial_fractions::PartialFractionsContextInternal;

use super::SeriesClass;
use super::sequences::LimitsArg;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::function::FunctionHead;
use crate::traverse::post_order;

/// `(formula, ind, start)` of the rational and hypergeometric algorithms.
pub type FpsSolution = (Expr, Expr, Expr);

/// `(ak, xk, ind)` of `compute_fps`.
pub type FpsParts = (Expr, Expr, Expr);

static COEFF_HEAD: OnceLock<FunctionHead> = OnceLock::new();

/// Register the head of `sympy.series.formal.Coeff` (the class is defined
/// by the bindings, whose `eval` calls [`Context::fps_coeff_eval`]).
pub fn set_coeff_head(h: FunctionHead) {
    let _ = COEFF_HEAD.set(h);
}

pub(crate) fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// Whether `e` has an application of `g`.
pub(crate) fn has_head(e: &Expr, g: &FunctionHead) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Apply(h, _) if h == g))
}

/// `e.has(oo, zoo, nan)`.
pub(crate) fn special_illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(
            n.node(),
            Node::Special(Special::Infinity | Special::ComplexInfinity | Special::NaN)
        )
    })
}

/// `g(x)`.
pub(crate) fn apply1(c: &Context, g: &FunctionHead, x: &Expr) -> Expr {
    c.apply_(g, vec![x.clone()])
}

/// `DE.atoms(Function).pop()`: the applied undefined function of a DE.
pub(crate) fn first_applied(e: &Expr) -> Option<Expr> {
    post_order(std::slice::from_ref(e))
        .into_iter()
        .find(|n| matches!(n.node(), Node::Apply(h, _) if h.is_undefined()))
}

/// `d.derivative_count` of a `Derivative`, 0 otherwise.
pub(crate) fn derivative_count(d: &Expr) -> usize {
    match d.node() {
        Node::Compound(Compound::Derivative, a) => a[1..]
            .iter()
            .filter_map(|vc| vc.args()[1].as_number().and_then(|n| n.as_integer()))
            .filter_map(|i| i.to_i64())
            .sum::<i64>() as usize,
        _ => 0,
    }
}

/// `e.as_coeff_add(x)`: the terms without `x` free, and those with it.
pub(crate) fn coeff_add_deps(c: &Context, e: &Expr, x: &Expr) -> (Expr, Vec<Expr>) {
    let free = |t: &Expr| c.free_symbols(t).contains(x);
    match e.node() {
        Node::Add(_) => {
            let (dep, ind): (Vec<Expr>, Vec<Expr>) =
                crate::order::sympy_args(e).into_iter().partition(free);
            (c.add_(ind), dep)
        }
        _ if free(e) => (c.zero(), vec![e.clone()]),
        _ => (e.clone(), vec![]),
    }
}

/// The class of a formal power series node, if `e` is one.
pub fn fps_class(e: &Expr) -> Option<SeriesClass> {
    match e.node() {
        Node::Compound(k, _) => SeriesClass::of(*k).filter(|c| c.is_fps()),
        _ => None,
    }
}

/// The canonical Coeff class exists in every engine process, including C-only
/// clients. Python registers its class against this exact owned native head.
pub fn coeff_head() -> &'static FunctionHead {
    struct CoeffDefinition;
    impl crate::function::FunctionDef for CoeffDefinition {
        fn is_native(&self) -> bool {
            true
        }

        fn eval(&self, c: &Context, args: &[Expr]) -> Option<Expr> {
            let [p, x, n] = args else {
                return None;
            };
            c.fps_coeff_eval(p, x, n).ok().flatten()
        }
    }
    COEFF_HEAD.get_or_init(|| {
        FunctionHead::new("Coeff", Some(&[3]), &[], Box::new(CoeffDefinition))
            .expect("native Coeff class")
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalContext {
    /// `Coeff.eval(p, x, n)`: `p.coeff(x, n)` for a polynomial `p` and an
    /// integer `n`.
    fn fps_coeff_eval(&self, p: &Expr, x: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// `compute_fps(f, x, x0, dir, hyper, order, rational, full)` with
    /// `dir` 1 or -1.
    #[allow(clippy::too_many_arguments)]
    fn compute_fps(
        &self,
        f: &Expr,
        x: &Expr,
        x0: &Expr,
        dir: i64,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>>;
    /// `fps(f, x, x0, dir, hyper, order, rational, full)`: the formal power
    /// series of `f`, or `f` itself when there is none.
    #[allow(clippy::too_many_arguments)]
    fn fps(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &Expr,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Expr>;
}

impl FormalContext for crate::Context {
    fn fps_coeff_eval(&self, p: &Expr, x: &Expr, n: &Expr) -> Result<Option<Expr>> {
        use crate::build::predicates::ExprKind;
        if self.is_expr_kind(p, std::slice::from_ref(x), ExprKind::Polynomial) != Some(true) {
            return Ok(None);
        }
        if crate::assume::ask(n, crate::assume::Fact::Integer) != Some(true) {
            return Ok(None);
        }
        let Some(n) = n
            .as_number()
            .and_then(|v| v.as_integer())
            .and_then(|i| i.to_i64())
        else {
            return Err(Error::InvalidArgument(format!(
                "{} is not an integer",
                bela_core::display::to_str(n)
            )));
        };
        Ok(Some(self.coeff_n(p, x, n)))
    }
    #[allow(clippy::too_many_arguments)]
    fn compute_fps(
        &self,
        f: &Expr,
        x: &Expr,
        x0: &Expr,
        dir: i64,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>> {
        if !has(f, x) {
            return Ok(None);
        }
        self.compute_fps_(f, x, x0, dir, hyper, order, rational, full)
    }
    #[allow(clippy::too_many_arguments)]
    fn fps(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &Expr,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Expr> {
        let x = match x {
            Some(x) => x.clone(),
            None => {
                let free = self.free_symbols(f);
                match free.len() {
                    1 => free.into_iter().next().expect("one symbol"),
                    0 => return Ok(f.clone()),
                    _ => {
                        return Err(Error::NotImplemented(
                            "multivariate formal power series".into(),
                        ));
                    }
                }
            }
        };
        if !has(f, &x) {
            return Ok(f.clone());
        }
        let d = if dir.is_one() {
            1
        } else if *dir == self.int(-1) {
            -1
        } else {
            return Err(Error::InvalidArgument("Dir must be '+' or '-'".into()));
        };
        let Some((ak, xk, ind)) = self.compute_fps_(f, &x, x0, d, hyper, order, rational, full)?
        else {
            return Ok(f.clone());
        };
        Ok(self.seq_raw(
            SeriesClass::FormalPowerSeries,
            vec![
                f.clone(),
                x,
                x0.clone(),
                dir.clone(),
                self.tuple_(vec![ak, xk, ind]),
            ],
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FormalContextInternal {
    /// `sequence(formula, (k, start, oo))`.
    fn seq_to_oo(&self, formula: &Expr, k: &Expr, start: &Expr) -> Result<Expr>;
    #[allow(clippy::too_many_arguments)]
    fn compute_fps_(
        &self,
        f: &Expr,
        x: &Expr,
        x0: &Expr,
        dir: i64,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>>;
    /// `_compute_fps` of a sum: the series of the terms added.
    fn compute_fps_add(
        &self,
        f: &Expr,
        x: &Expr,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>>;
    /// `int(e)` for an integer.
    /// The coefficients `ak` of the powers `xk`, for the powers `to` instead:
    /// `None` unless these are a constant times a shift of `xk`.
    fn fps_with_powers(&self, ak: &Expr, xk: &Expr, to: &Expr, x: &Expr) -> Result<Option<Expr>>;
    fn as_i64(&self, e: &Expr) -> Result<i64>;
}

impl FormalContextInternal for crate::Context {
    fn seq_to_oo(&self, formula: &Expr, k: &Expr, start: &Expr) -> Result<Expr> {
        let limits = LimitsArg::Seq(vec![k.clone(), start.clone(), self.oo()]);
        self.seq_formula_new(formula, Some(&limits))
    }
    #[allow(clippy::too_many_arguments)]
    fn compute_fps_(
        &self,
        f: &Expr,
        x: &Expr,
        x0: &Expr,
        dir: i64,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>> {
        let (oo, noo) = (self.oo(), self.neg_oo());
        if *x0 == oo || *x0 == noo {
            let dir = if *x0 == oo { 1 } else { -1 };
            let inv = self.div_(&self.one(), x);
            let temp = self.subs(f, x, &inv)?;
            let zero = self.zero();
            let Some(r) = self.compute_fps_(&temp, x, &zero, dir, hyper, order, rational, full)?
            else {
                // At infinity the series is asymptotic: that of a function
                // smaller than every power is 0.
                if self.fps_vanishes(&temp, x, dir)? {
                    let k = self.dummy(Some("k"), &[], None)?;
                    let powers = self.seq_to_oo(&self.pow_(&inv, &k), &k, &zero)?;
                    return Ok(Some((self.seq_to_oo(&zero, &k, &zero)?, powers, zero)));
                }
                return Ok(None);
            };
            return Ok(Some((
                self.subs(&r.0, x, &inv)?,
                self.subs(&r.1, x, &inv)?,
                self.subs(&r.2, x, &inv)?,
            )));
        }
        if crate::truthy(x0) || dir == -1 {
            let (rep, back) = if dir == -1 {
                (
                    self.add_(vec![self.neg_(x), x0.clone()]),
                    self.add_(vec![self.neg_(x), x0.clone()]),
                )
            } else {
                (
                    self.add_(vec![x.clone(), x0.clone()]),
                    self.add_(vec![x.clone(), self.neg_(x0)]),
                )
            };
            let temp = self.subs(f, x, &rep)?;
            let zero = self.zero();
            let Some(r) = self.compute_fps_(&temp, x, &zero, 1, hyper, order, rational, full)?
            else {
                return Ok(None);
            };
            return Ok(Some((
                // For a Puiseux germ, a coefficient sequence can still
                // carry a fractional power of the local variable.
                self.subs(&r.0, x, &back)?,
                self.subs(&r.1, x, &back)?,
                self.subs(&r.2, x, &back)?,
            )));
        }
        use crate::build::predicates::ExprKind;
        if self.is_expr_kind(f, std::slice::from_ref(x), ExprKind::Polynomial) == Some(true) {
            let k = self.dummy(Some("k"), &[], None)?;
            let head = coeff_head();
            let coeff = self.apply_(head, vec![f.clone(), x.clone(), k.clone()]);
            let ak = self.seq_to_oo(&coeff, &k, &self.one())?;
            let xk = self.seq_to_oo(&self.pow_(x, &k), &k, &self.zero())?;
            let ind = self.coeff_n(f, x, 0);
            return Ok(Some((ak, xk, ind)));
        }
        if matches!(f.node(), Node::Add(_)) {
            return self.compute_fps_add(f, x, hyper, order, rational, full);
        }
        let mut syms: Vec<Expr> = self
            .free_symbols(f)
            .into_iter()
            .filter(|s| s != x)
            .collect();
        crate::order::ordered(&mut syms);
        let xs = std::slice::from_ref(x);
        let is_rational = |f: &Expr| self.is_expr_kind(f, xs, ExprKind::RationalFunction);
        let (f, symb) = {
            let expanded = self.expand(f)?;
            let split = self.as_independent(&expanded, &syms, None);
            // A symbol in the denominator of a rational function stays there.
            if rational && has(&split.1, x) && is_rational(&expanded) == Some(true) {
                (expanded, self.one())
            } else {
                split
            }
        };
        let k = self.dummy(Some("k"), &[], None)?;
        let is_rational = rational && is_rational(&f) == Some(true);
        let mut result = None;
        if rational {
            result = self.fps_rational_algorithm(&f, x, &k, order, full)?;
            if result.is_none() && is_rational {
                result = self.fps_partial_fractions(&f, x, &k)?;
            }
            if let Some(sol) = &result
                && !self.fps_agrees(&f, x, &k, sol)?
            {
                result = None;
            }
        }
        // The search for a differential equation finds no more for a rational
        // function.
        if result.is_none() && hyper && !is_rational {
            result = self.fps_hyper_algorithm(&f, x, &k, order)?;
        }
        let Some((formula, ind, start)) = result else {
            return Ok(None);
        };
        let ps = |e: &Expr| self.powsimp(e, true, super::Combine::All, false);
        let symb = if crate::assume::ask(&symb, crate::assume::Fact::Zero) == Some(true) {
            self.one()
        } else {
            ps(&symb)
        };
        let ak = self.seq_to_oo(&formula, &k, &start)?;
        let xk_formula = ps(&self.mul_(vec![self.pow_(x, &k), symb.clone()]));
        let xk = self.seq_to_oo(&xk_formula, &k, &self.zero())?;
        let ind = ps(&self.mul_(vec![ind, symb]));
        Ok(Some((ak, xk, ind)))
    }
    fn compute_fps_add(
        &self,
        f: &Expr,
        x: &Expr,
        hyper: bool,
        order: usize,
        rational: bool,
        full: bool,
    ) -> Result<Option<FpsParts>> {
        let mut result = false;
        let limits = LimitsArg::Seq(vec![self.zero(), self.oo()]);
        let mut ak = self.seq_formula_new(&self.zero(), Some(&limits))?;
        let (mut ind, mut xk) = (self.zero(), None::<Expr>);
        let zero = self.zero();
        for t in self.make_add_args(f) {
            match self.compute_fps_(&t, x, &zero, 1, hyper, order, rational, full)? {
                Some(mut res) => {
                    if !result {
                        result = true;
                        xk = Some(res.1.clone());
                    } else if let Some(first) = &xk {
                        // The powers of a term carry its symbolic factor.
                        let Some(moved) = self.fps_with_powers(&res.0, &res.1, first, x)? else {
                            ind = self.add_(vec![ind, t]);
                            continue;
                        };
                        res.0 = moved;
                    }
                    let xkk = xk.clone().expect("set with the first result");
                    let (a_start, r_start) = (self.seq_start(&ak)?, self.seq_start(&res.0)?);
                    let gt = self.rel_truth(&self.relational(
                        Compound::StrictGreaterThan,
                        &r_start,
                        &a_start,
                    )?)?;
                    let (seq, s, e) = if gt {
                        (ak.clone(), a_start, r_start)
                    } else {
                        (res.0.clone(), r_start, a_start)
                    };
                    let s = self.as_i64(&s)?;
                    let e = self.as_i64(&e)?;
                    let left = self.seq_slice(&seq, Some(0), Some(e - s), None)?;
                    let right = self.seq_slice(&xkk, Some(s), Some(e), None)?;
                    let save = self.add_(
                        left.into_iter()
                            .zip(right)
                            .map(|(a, b)| self.mul_(vec![a, b]))
                            .collect(),
                    );
                    ak = self.seq_add_new(vec![ak, res.0], true)?;
                    ind = self.add_(vec![ind, res.2, save]);
                }
                None => ind = self.add_(vec![ind, t]),
            }
        }
        Ok(result.then(|| (ak, xk.expect("set with the first result"), ind)))
    }
    fn fps_with_powers(&self, ak: &Expr, xk: &Expr, to: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let (k_to, k) = (&to.args()[1].args()[0], &xk.args()[1].args()[0]);
        let own = self.subs(&xk.args()[0], k, k_to)?;
        let ratio = self.powsimp(
            &self.div_(&own, &to.args()[0]),
            true,
            super::Combine::All,
            false,
        );
        let (factor, power) = self.as_independent(&ratio, std::slice::from_ref(x), None);
        if has(&factor, k_to) {
            return Ok(None);
        }
        let mut ak = ak.clone();
        if !power.is_one() {
            let (base, shift) = self.as_base_exp(&power);
            let (Some(by), start) = (shift.as_number(), self.as_i64(&self.seq_start(&ak)?)?) else {
                return Ok(None);
            };
            let Some(by) = by.as_integer().and_then(|i| i.to_i64()) else {
                return Ok(None);
            };
            if base != *x || start + by < 0 || ak.args().len() != 2 {
                return Ok(None);
            }
            let k = ak.args()[1].args()[0].clone();
            let formula = self.subs(&ak.args()[0], &k, &self.sub_(&k, &shift))?;
            ak = self.seq_to_oo(&formula, &k, &self.int(start + by))?;
        }
        if !factor.is_one() {
            ak = self.seq_coeff_mul(&ak, &factor)?;
        }
        Ok(Some(ak))
    }
    fn as_i64(&self, e: &Expr) -> Result<i64> {
        e.as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
            .ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(e)
                ))
            })
    }
}
