//! `Sum.is_convergent`, `Sum.is_absolutely_convergent` and
//! `Product.is_convergent` (`sympy/concrete/summations.py`,
//! `sympy/concrete/products.py`): the divergence, p-series, comparison,
//! limit comparison, ratio, Raabe, root, alternating series, integral,
//! Dirichlet and bounded-times-convergent tests, in SymPy's order.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_series::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_simplify::prelude::GammasimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::assume::{Fact, facts, is_number};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use bela_polys::domain::Coef;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::RealRootsContext as _;
use bela_polytools::prelude::{OptionsConstructContext as _, PolyMoreContext as _};
use bela_sets::calculus::singularities::Monotonic;
use num_traits::{Signed as _, Zero as _};

use crate::build::summation_support::has;

fn truth(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        _ => None,
    }
}

/// `limit_seq(...)` inside `try: ... except NotImplementedError: pass`.
fn caught(r: Result<Option<Expr>>) -> Result<Option<Expr>> {
    match r {
        Err(Error::NotImplemented(_)) => Ok(None),
        r => r,
    }
}

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `itertools.combinations(items, n)`.
fn combinations(items: &[Expr], n: usize) -> Vec<Vec<Expr>> {
    let mut out = vec![];
    let mut idx: Vec<usize> = (0..n).collect();
    if n > items.len() {
        return out;
    }
    loop {
        out.push(idx.iter().map(|&i| items[i].clone()).collect());
        let mut i = n;
        loop {
            if i == 0 {
                return out;
            }
            i -= 1;
            if idx[i] != i + items.len() - n {
                break;
            }
            if i == 0 {
                return out;
            }
        }
        idx[i] += 1;
        for j in i + 1..n {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

// Use exact rational coefficients only. Bounds limit speculative work and
// failures leave the original algorithm in charge.
fn rational_parts(c: &Context, f: &Expr, k: &Expr) -> Option<(Poly, Poly)> {
    if c.is_expr_kind(
        f,
        std::slice::from_ref(k),
        crate::build::predicates::ExprKind::RationalFunction,
    ) != Some(true)
    {
        return None;
    }
    let (num, den) = c.as_numer_denom(f);
    let opts = bela_polytools::options::PolyOpts {
        domain: Some(bela_polys::domain::Dom::QQ),
        ..bela_polytools::options::PolyOpts::with_gens(std::slice::from_ref(k))
    };
    let mut ps = c
        .parallel_poly_from_expr_opts(&[num, den], &opts)
        .ok()?
        .ok()?;
    let den = ps.pop()?;
    let num = ps.pop()?;
    (num.rep.leaf().len() <= 9 && den.rep.leaf().len() <= 9).then_some((num, den))
}

/// The poles of the rational function `f` at `a`, `a + 1`, ... up to `b`,
/// as far as they are known, for finite `a` and a `b` that may be unknown.
pub(crate) fn poles_among_terms(
    c: &Context,
    f: &Expr,
    k: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Vec<Expr>> {
    use crate::build::predicates::ExprKind;
    let mut poles: Vec<Expr> = vec![];
    if c.is_expr_kind(f, std::slice::from_ref(k), ExprKind::RationalFunction) != Some(true) {
        return Ok(poles);
    }
    let mut candidates = vec![];
    for factor in c.make_mul_args(&c.as_numer_denom(f).1) {
        let base = match factor.node() {
            Node::Pow([base, _]) => base.clone(),
            _ => factor,
        };
        if let Some(parts) = c.linear_coeffs(&base, std::slice::from_ref(k)) {
            if !parts[0].is_zero() {
                candidates.push(c.neg_(&c.div_(&parts[1], &parts[0])));
            }
        } else if let Some((_, den)) = rational_parts(c, &c.pow_(&base, &c.int(-1)), k) {
            candidates.extend(c.poly_real_roots(&den)?.into_iter().map(|(r, _)| r));
        }
    }
    for r in candidates {
        let index = c.sub_(&r, a);
        let index = facts(&index);
        if index.integer() == Some(true)
            && index.nonnegative() == Some(true)
            && c.is_le(&r, b) != Some(false)
            && !poles.contains(&r)
        {
            poles.push(r);
        }
    }
    Ok(poles)
}

fn lattice_zero(c: &Context, p: &Poly, a: &Expr, b: &Expr) -> bool {
    p.rep.leaf().is_empty()
        || (p.rep.leaf().len() > 1
            && c.poly_real_roots(p).is_ok_and(|rs| {
                rs.iter().any(|(r, _)| {
                    facts(r).integer() == Some(true)
                        && (is_special(a, Special::NegativeInfinity) || c.is_le(a, r) == Some(true))
                        && (is_special(b, Special::Infinity) || c.is_le(r, b) == Some(true))
                })
            }))
}

// A reciprocal-angle cosine with rational amplitude and integral shift
// can have isolated zeros even though 1-cos(theta) is summable in the tail.
fn cosine_product_obstruction(c: &Context, f: &Expr, k: &Expr, start: &Expr) -> Option<()> {
    let Node::Func(Func::Cos, args) = f.node() else {
        return None;
    };
    let [angle] = args.as_ref() else { return None };
    let start = start.as_number()?.to_big_rational()?;
    if !start.is_integer() {
        return None;
    }
    let (num, den) = rational_parts(c, &c.div_(angle, &c.pi()), k)?;
    let (num, den) = (num.rep.leaf(), den.rep.leaf());
    let ([Coef::Rat(n)], [Coef::Rat(a), Coef::Rat(b)]) = (num.as_slice(), den.as_slice()) else {
        return None;
    };
    let shift = -b / a;
    if !shift.is_integer() {
        return None;
    }
    if start <= shift {
        return Some(()); // the angle has a pole at the shift
    }
    // If any integer after the shift makes the angle an odd multiple
    // of π/2, twice the amplitude must be an integer. The largest such
    // index then has angle ±π/2 and is shift + |twice the amplitude|.
    let twice = (n / a) * num_bigint::BigInt::from(2);
    (!twice.is_zero() && twice.is_integer() && start <= shift + twice.abs()).then_some(())
}

fn polynomial_positive_after(c: &Context, p: &Poly, a: &Expr) -> bool {
    c.poly_shift(p, a).is_ok_and(|q| {
        let cs = q.rep.leaf();
        cs.last().is_some_and(|k| q.dom.is_positive(k))
            && cs.iter().all(|k| q.dom.is_nonnegative(k))
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ConvergenceContext {
    /// `Product(f, (k, a, b)).is_convergent()`.
    fn product_is_convergent(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Sum(f, (k, a, b)).is_absolutely_convergent()`.
    fn sum_is_absolutely_convergent(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Sum(f, (sym, lower, upper)).is_convergent()`.
    fn sum_is_convergent(&self, f: &Expr, sym: &Expr, lower: &Expr, upper: &Expr) -> Result<Expr>;
}

impl ConvergenceContext for crate::Context {
    fn product_is_convergent(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        if is_special(b, Special::Infinity)
            && facts(a).integer() == Some(true)
            && let Some((num, den)) = rational_parts(self, f, k)
        {
            if lattice_zero(self, &num, a, b) || lattice_zero(self, &den, a, b) {
                return Ok(self.conv_bool(false));
            }
            // A positive rational factor 1 + O(k^-2) has absolutely
            // summable logs and a finite nonzero limiting product.
            let delta = self.sub_(f, &self.one());
            if let Some((dp, dq)) = rational_parts(self, &delta, k)
                && (dp.rep.leaf().is_empty() || dq.rep.leaf().len() >= dp.rep.leaf().len() + 2)
                && polynomial_positive_after(self, &num, a)
                && polynomial_positive_after(self, &den, a)
            {
                return Ok(self.conv_bool(true));
            }
        }
        if is_special(b, Special::Infinity) && cosine_product_obstruction(self, f, k, a).is_some() {
            return Ok(self.conv_bool(false));
        }
        let log_sum = self.func_(Func::Log, vec![f.clone()]);
        match self.sum_is_convergent(&log_sum, k, a, b) {
            Err(Error::NotImplemented(_)) => {
                let shifted = self.sub_(f, &self.one());
                if self
                    .sum_is_absolutely_convergent(&shifted, k, a, b)
                    .map(|r| truth(&r) == Some(true))?
                {
                    return Ok(self.conv_bool(true));
                }
                Err(Error::NotImplemented(format!(
                    "The algorithm to find the product convergence of {} is not yet implemented",
                    crate::display::to_str(f)
                )))
            }
            r => r,
        }
    }
    fn sum_is_absolutely_convergent(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        if self.convergence_pole(f, k, a, b) {
            return Ok(self.conv_bool(false));
        }
        self.sum_is_convergent(&self.func_(Func::Abs, vec![f.clone()]), k, a, b)
    }
    fn sum_is_convergent(&self, f: &Expr, sym: &Expr, lower: &Expr, upper: &Expr) -> Result<Expr> {
        if self.convergence_pole(f, sym, lower, upper) {
            return Ok(self.conv_bool(false));
        }
        let sym0 = sym.clone();
        let mut sequence_term = self.simplify(f, Default::default())?;
        if self.free_symbols(&sequence_term).len() > 1 {
            return Err(Error::NotImplemented(
                "convergence checking for more than one symbol containing series is not handled"
                    .into(),
            ));
        }
        if facts(lower).finite() == Some(true) && facts(upper).finite() == Some(true) {
            return Ok(self.conv_bool(true));
        }
        let (mut lower, mut upper) = (lower.clone(), upper.clone());
        // transform sym -> -sym and swap the upper_limit = S.Infinity and
        // lower_limit = - upper_limit
        if is_special(&lower, Special::NegativeInfinity) {
            if is_special(&upper, Special::Infinity) {
                let first = self.sum_is_convergent(&sequence_term, sym, &self.zero(), &upper)?;
                if truth(&first) == Some(false) {
                    return Ok(first);
                }
                return self.sum_is_convergent(&sequence_term, sym, &lower, &self.zero());
            }
            let flipped = self.xreplace1(&sequence_term, sym, &self.neg_(sym));
            sequence_term = self.simplify(&flipped, Default::default())?;
            lower = self.neg_(&upper);
            upper = self.oo();
        }
        let name = match sym.node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => crate::display::to_str(sym),
        };
        let sym_ = self.dummy(
            Some(&name),
            &[(Fact::Integer, true), (Fact::Positive, true)],
            None,
        )?;
        sequence_term = self.xreplace1(&sequence_term, sym, &sym_);
        let sym = sym_;
        let interval = self.interval(&lower, &upper, false, false)?;

        // Piecewise function handle
        if let Node::Func(Func::Piecewise, pairs) = sequence_term.node() {
            for pair in pairs.iter() {
                let (func, cond) = (&pair.args()[0], &pair.args()[1]);
                // see if it represents something going to oo
                if truth(cond) == Some(true)
                    || is_special(&self.set_sup(&self.as_set(cond)?)?, Special::Infinity)
                {
                    return self.sum_is_convergent(func, &sym, &lower, &upper);
                }
            }
            return Ok(self.conv_bool(true));
        }

        // Apply the certified wave/mean test before generic limit_seq.
        // Taking the absolute value of an oscillating numerator first can
        // send the limit search into an expensive, unnecessary sign solve.
        if let Some(b) =
            self.conv_fading_waves(&sequence_term, &sym, (&lower, &upper), &interval)?
        {
            return Ok(self.conv_bool(b));
        }

        // -------- Divergence test -----------
        for t in [
            sequence_term.clone(),
            self.func_(Func::Abs, vec![sequence_term.clone()]),
        ] {
            if let Some(l) = self.conv_limit(&t, &sym)? {
                if facts(&l).zero() == Some(false) {
                    return Ok(self.conv_bool(false));
                }
            }
        }

        // ------------- a wave doesn't tend to 0 -----------
        if self.conv_steady_wave(&sequence_term, &sym)? {
            return Ok(self.conv_bool(false));
        }

        let order = self.order(&sequence_term, Some(&[(sym.clone(), self.oo())]))?;
        let order_expr = order.args()[0].clone();
        let wild = |n: &str| self.wild(n, &[], vec![], vec![]);
        let (p, q, r) = (wild("p")?, wild("q")?, wild("r")?);
        let get = |m: &crate::build::matching::Repl, w: &Expr| -> Result<Expr> {
            m.0.iter()
                .find(|(k, _)| k == w)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(crate::display::to_str(w)))
        };

        // --------- p-series test (1/n**p) ----------
        if let Some(m) = self.pattern_match(&order_expr, &self.pow_(&sym, &p), false)? {
            let pv = get(&m, &p)?;
            if self.conv_rel(Compound::StrictLessThan, &pv, &self.int(-1))? {
                return Ok(self.conv_bool(true));
            }
            if self.conv_rel(Compound::GreaterThan, &pv, &self.int(-1))?
                && self.conv_order_is_sharp(&sequence_term, &order_expr, &sym)?
            {
                return Ok(self.conv_bool(false));
            }
        }

        // ------------- comparison test -------------
        // 1/(n**p*log(n)**q*log(log(n))**r) comparison
        let inv = self.div_(&self.one(), &sym);
        let log_inv = self.func_(Func::Log, vec![inv]);
        let loglog = self.func_(Func::Log, vec![self.neg_(&log_inv)]);
        let pattern = |l: &Expr| {
            self.div_(
                &self.one(),
                &self.mul_(vec![
                    self.pow_(&sym, &p),
                    self.pow_(l, &q),
                    self.pow_(&loglog, &r),
                ]),
            )
        };
        let mut n_log_test = self.pattern_match(&order_expr, &pattern(&log_inv), false)?;
        if n_log_test.as_ref().is_none_or(|m| m.0.is_empty()) {
            n_log_test = self.pattern_match(&order_expr, &pattern(&self.neg_(&log_inv)), false)?;
        }
        if let Some(m) = n_log_test {
            let (pv, qv, rv) = (get(&m, &p)?, get(&m, &q)?, get(&m, &r)?);
            let one = self.one();
            let gt1 = |v: &Expr| self.conv_rel(Compound::StrictGreaterThan, v, &one);
            let conv =
                gt1(&pv)? || (pv == one && gt1(&qv)?) || (pv == one && qv == one && gt1(&rv)?);
            if conv || self.conv_order_is_sharp(&sequence_term, &order_expr, &sym)? {
                return Ok(self.conv_bool(conv));
            }
        }

        // ------------- Limit comparison test -----------
        // (1/n) comparison
        if let Some(l) =
            self.conv_limit(&self.mul_(vec![sym.clone(), sequence_term.clone()]), &sym)?
        {
            if is_number(&l) && self.conv_rel(Compound::StrictGreaterThan, &l, &self.zero())? {
                return Ok(self.conv_bool(false));
            }
        }

        // ----------- ratio test ----------------
        let next = self.xreplace1(
            &sequence_term,
            &sym,
            &self.add_(vec![sym.clone(), self.one()]),
        );
        let ratio = self.combsimp(&self.powsimp(
            &self.div_(&next, &sequence_term),
            true,
            crate::build::power_options::Combine::All,
            false,
        ))?;
        let lim_ratio = self.conv_limit(&ratio, &sym)?;
        if let Some(l) = &lim_ratio {
            if is_number(l) && !is_special(l, Special::NaN) {
                let a = self.func_(Func::Abs, vec![l.clone()]);
                if self.conv_rel(Compound::StrictGreaterThan, &a, &self.one())? {
                    return Ok(self.conv_bool(false));
                }
                if self.conv_rel(Compound::StrictLessThan, &a, &self.one())? {
                    return Ok(self.conv_bool(true));
                }
            }
        }

        // ---------- Raabe's test --------------
        if lim_ratio.as_ref().is_some_and(|l| l.is_one()) {
            let shifted = self.subs_(
                &sequence_term,
                &sym,
                &self.add_(vec![sym.clone(), self.one()]),
            )?;
            let test_val = self.mul_(vec![
                sym.clone(),
                self.sub_(&self.div_(&sequence_term, &shifted), &self.one()),
            ]);
            let test_val = self.gammasimp(&test_val)?;
            if let Some(l) = self.conv_limit(&test_val, &sym)? {
                if is_number(&l) {
                    if self.conv_rel(Compound::StrictGreaterThan, &l, &self.one())? {
                        return Ok(self.conv_bool(true));
                    }
                    if self.conv_rel(Compound::StrictLessThan, &l, &self.one())? {
                        return Ok(self.conv_bool(false));
                    }
                }
            }
        }

        // ----------- root test ----------------
        let root = self.pow_(
            &self.func_(Func::Abs, vec![sequence_term.clone()]),
            &self.div_(&self.one(), &sym),
        );
        if let Some(l) = self.conv_limit(&root, &sym)? {
            if is_number(&l) {
                if self.conv_rel(Compound::StrictLessThan, &l, &self.one())? {
                    return Ok(self.conv_bool(true));
                }
                if self.conv_rel(Compound::StrictGreaterThan, &l, &self.one())? {
                    return Ok(self.conv_bool(false));
                }
            }
        }

        // ------------- alternating series test -----------
        let alt = self.mul_(vec![
            self.pow_(&self.int(-1), &self.add_(vec![sym.clone(), p.clone()])),
            q.clone(),
        ]);
        let Some(dict_val) = self.pattern_match(&sequence_term, &alt, false)? else {
            return Err(Error::Type("'NoneType' object is not subscriptable".into()));
        };
        if !has(&get(&dict_val, &p)?, &sym)
            && self.conv_is_decreasing(&get(&dict_val, &q)?, &interval)? == Some(true)
        {
            return Ok(self.conv_bool(true));
        }

        // ------------- integral test --------------
        let slope = self.diff1(&sequence_term, &sym)?;
        let maxima = match crate::ext::solve::solveset(self, &slope, &sym, &interval) {
            // `solveset` has no answer for a slope with `(-1)**k`.
            Err(Error::InvalidArgument(_)) => self.reals(),
            r => r?,
        };
        let check_interval = if crate::set_node::set_kind(&maxima) == Some(Compound::EmptySet) {
            Some(interval.clone())
        } else if crate::set_node::set_kind(&maxima) == Some(Compound::FiniteSet) {
            let sup = self.set_sup(&maxima)?;
            if is_number(&sup) {
                Some(self.interval(&sup, &self.set_sup(&interval)?, false, false)?)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(ci) = check_interval {
            if self.conv_is_decreasing(&sequence_term, &ci)? == Some(true)
                || self.conv_is_decreasing(&self.neg_(&sequence_term), &ci)? == Some(true)
            {
                let limits = self.tuple_(vec![sym.clone(), lower.clone(), upper.clone()]);
                let integral = self.integral_(&sequence_term, vec![limits])?;
                match self.doit(&integral) {
                    Ok(v) if is_number(&v) => {
                        return match facts(&v).finite() {
                            Some(b) => Ok(self.conv_bool(b)),
                            None => Err(Error::Type("None is not a SymPy object".into())),
                        };
                    }
                    Ok(_) | Err(Error::NotImplemented(_)) => {}
                    Err(e) => return Err(e),
                }
            }
        }

        // ----- Dirichlet's test -----
        // For the term itself. SymPy tests the `Order`, but a bound can
        // converge conditionally while the term's sum diverges: the order of
        // `(-1)**k*cos(pi*k/2)**2/k` is `(-1)**k/k`.
        if let Node::Mul(_) = sequence_term.node() {
            let args = crate::order::sympy_args(&sequence_term);
            let m = self.dummy(Some("m"), &[(Fact::Integer, true)], None)?;
            for n in 1..args.len() {
                for a_tuple in combinations(&args, n) {
                    let b_set = args.iter().filter(|a| !a_tuple.contains(a)).cloned();
                    let b_n = self.mul_(b_set.collect());
                    let a_n = self.mul_(a_tuple);
                    if self.conv_is_decreasing(&a_n, &interval)? != Some(true)
                        || !self.conv_limit(&a_n, &sym)?.is_some_and(|l| l.is_zero())
                    {
                        continue;
                    }
                    let inf = self.set_inf(&interval)?;
                    let partial = self.sum1(&b_n, &sym, &inf, &m)?;
                    let r = match self.limits_doit(&partial, true) {
                        Ok(s) => self.conv_limit(&s, &m)?,
                        Err(Error::NotImplemented(_)) => None,
                        Err(e) => return Err(e),
                    };
                    if r.is_some_and(|v| facts(&v).finite() == Some(true)) {
                        return Ok(self.conv_bool(true));
                    }
                }
            }
        }

        // ----- bounded times convergent test -----
        if let Node::Mul(_) = order_expr.node() {
            let args = crate::order::sympy_args(&order_expr);
            let mut argset: Vec<Expr> = vec![];
            for a in &args {
                if !argset.contains(a) {
                    argset.push(a.clone());
                }
            }
            for n in 1..argset.len() {
                for a_tuple in combinations(&args, n) {
                    let b_set: Vec<Expr> = argset
                        .iter()
                        .filter(|a| !a_tuple.contains(a))
                        .cloned()
                        .collect();
                    let a_n = self.mul_(a_tuple.clone());
                    let b_n = self.mul_(b_set);
                    // _bounded_convergent_test(a_n, b_n)
                    if let Some(l) = self.conv_limit(&a_n, &sym)? {
                        let bounded = facts(&l).finite() == Some(true)
                            || (matches!(l.node(), Node::Compound(Compound::AccumBounds, _))
                                && facts(&self.sub_(&l.args()[1], &l.args()[0])).finite()
                                    == Some(true));
                        if bounded {
                            match self.sum_is_absolutely_convergent(&b_n, &sym, &lower, &upper) {
                                Ok(v) if truth(&v) == Some(true) => {
                                    return Ok(self.conv_bool(true));
                                }
                                Ok(_) | Err(Error::NotImplemented(_)) => {}
                                Err(e) => return Err(e),
                            }
                        }
                    }
                }
            }
        }

        let back: ExprMap<Expr> = [(sym, sym0)].into_iter().collect();
        let sequence_term = self.xreplace_one(&sequence_term, &back);
        Err(Error::NotImplemented(format!(
            "The algorithm to find the Sum convergence of {} is not yet implemented",
            crate::display::to_str(&sequence_term)
        )))
    }
}

/// Whether `k` occurs in `e` only inside sines, cosines and powers of -1,
/// and `e` is a polynomial in those.
fn only_in_waves(e: &Expr, k: &Expr) -> bool {
    if !has(e, k) {
        return true;
    }
    match e.node() {
        Node::Func(Func::Sin | Func::Cos, _) => true,
        Node::Pow([base, power]) if !has(base, k) => {
            base.as_number().and_then(|n| n.as_integer()?.to_i64()) == Some(-1)
                && facts(power).integer() == Some(true)
        }
        Node::Pow([base, power]) => {
            !has(power, k)
                && facts(power).integer() == Some(true)
                && facts(power).positive() == Some(true)
                && only_in_waves(base, k)
        }
        Node::Add(_) | Node::Mul(_) => e.args().iter().all(|a| only_in_waves(a, k)),
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ConvergenceContextInternal {
    fn convergence_pole(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> bool;
    fn conv_bool(&self, b: bool) -> Expr;
    /// `bool(lhs <op> rhs)`: SymPy's `TypeError` when undecided.
    fn conv_rel(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool>;
    /// `is_decreasing(expression, interval)`: `None` when undecided.
    fn conv_is_decreasing(&self, e: &Expr, interval: &Expr) -> Result<Option<bool>>;
    /// Whether `term/order` has a finite nonzero limit. An `Order` is only
    /// an upper bound, so it proves divergence only then: `sin(k)/k` is
    /// `O(1/k)`, but its sum converges.
    fn conv_order_is_sharp(&self, term: &Expr, order: &Expr, k: &Expr) -> Result<bool>;
    /// Whether `term` is a constant times a power of `sin(a*k + b)` or
    /// `cos(a*k + b)` with real `a`, `b` and `sin(a) != 0`. If the wave `w`
    /// tended to 0, so would `w(k + 1) - w(k - 1)`, which is `2*sin(a)`
    /// times the other function, and the two can't both be small.
    fn conv_steady_wave(&self, term: &Expr, k: &Expr) -> Result<bool>;
    /// The convergence of the sum of `g(k)*u(k)` with `g` decreasing to 0 and
    /// `u` a polynomial in sines and cosines of linear arguments and powers
    /// of -1. As exponentials, `u` is a constant `c` and terms
    /// `b*exp(I*a*k)` with real `a` not a multiple of `2*pi`. Those have
    /// bounded partial sums, so their part converges (Dirichlet), and the
    /// sum of `c*g(k)` decides. `None` for other terms.
    fn conv_fading_waves(
        &self,
        term: &Expr,
        k: &Expr,
        ends: (&Expr, &Expr),
        interval: &Expr,
    ) -> Result<Option<bool>>;
    /// The `c` of `conv_fading_waves` for the factor `u`.
    fn conv_wave_mean(&self, u: &Expr, k: &Expr) -> Result<Option<Expr>>;
    /// `limit_seq(e, n)` (`trials=5`).
    fn conv_limit(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>>;
}

impl ConvergenceContextInternal for crate::Context {
    fn convergence_pole(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> bool {
        // Preserve finite-range parity and nonintegral lattices. On these
        // infinite integer ranges an exact pole defeats every tail test.
        ((is_special(b, Special::Infinity)
            && (facts(a).integer() == Some(true) || is_special(a, Special::NegativeInfinity)))
            || (is_special(a, Special::NegativeInfinity) && facts(b).integer() == Some(true)))
            && rational_parts(self, f, k).is_some_and(|(_, den)| lattice_zero(self, &den, a, b))
    }
    fn conv_bool(&self, b: bool) -> Expr {
        self.special(if b { Special::True } else { Special::False })
    }
    fn conv_rel(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        truth(&self.relational(k, lhs, rhs)?)
            .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))
    }
    fn conv_is_decreasing(&self, e: &Expr, interval: &Expr) -> Result<Option<bool>> {
        let free = self.free_symbols(e);
        if free.len() > 1 {
            return Err(Error::NotImplemented(
                "The function has not yet been implemented for all \
                 cases."
                    .into(),
            ));
        }
        let variable = match free.into_iter().next() {
            Some(v) => v,
            None => self.symbol("x"),
        };
        // Without an order of the values (`(-1)**k` in a denominator) the tests
        // that need a decreasing term don't apply.
        match self.monotonicity(e, Monotonic::Decreasing, interval, &variable) {
            Err(Error::Type(_) | Error::InvalidArgument(_)) => Ok(None),
            decreasing => decreasing,
        }
    }
    fn conv_order_is_sharp(&self, term: &Expr, order: &Expr, k: &Expr) -> Result<bool> {
        let ratio = self.powsimp_e(&self.div_(term, order));
        let Some(l) = self.conv_limit(&ratio, k)? else {
            return Ok(false);
        };
        Ok(is_number(&l) && facts(&l).finite() == Some(true) && facts(&l).zero() == Some(false))
    }
    fn conv_steady_wave(&self, term: &Expr, k: &Expr) -> Result<bool> {
        let moving: Vec<Expr> = self
            .make_mul_args(term)
            .into_iter()
            .filter(|t| {
                // `(-1)**k` doesn't change the size.
                let sign = matches!(t.node(), Node::Pow([base, _])
                    if base.as_number().and_then(|n| n.as_integer()?.to_i64()) == Some(-1));
                has(t, k) && !(sign && only_in_waves(t, k))
            })
            .collect();
        let [factor] = moving.as_slice() else {
            return Ok(false);
        };
        let (wave, power) = self.as_base_exp(factor);
        if has(&power, k) || facts(&power).positive() != Some(true) {
            return Ok(false);
        }
        let Node::Func(Func::Sin | Func::Cos, angle) = wave.node() else {
            return Ok(false);
        };
        let rate = self.diff1(&angle[0], k)?;
        Ok(!has(&rate, k)
            && facts(&angle[0]).real() == Some(true)
            && facts(&self.func_(Func::Sin, vec![rate])).zero() == Some(false))
    }
    fn conv_fading_waves(
        &self,
        term: &Expr,
        k: &Expr,
        (lower, upper): (&Expr, &Expr),
        interval: &Expr,
    ) -> Result<Option<bool>> {
        let (waves, rest): (Vec<Expr>, Vec<Expr>) = self
            .make_mul_args(term)
            .into_iter()
            .partition(|t| has(t, k) && only_in_waves(t, k));
        if waves.is_empty() || !rest.iter().any(|t| has(t, k)) {
            return Ok(None);
        }
        let Some(mean) = self.conv_wave_mean(&self.mul_(waves), k)? else {
            return Ok(None);
        };
        let g = self.mul_(rest);
        for g in [self.neg_(&g), g] {
            let falls = match self.conv_is_decreasing(&g, interval) {
                Err(Error::NotImplemented(_)) => None,
                r => r?,
            };
            if falls != Some(true) {
                continue;
            }
            if !self.conv_limit(&g, k)?.is_some_and(|l| l.is_zero()) {
                return Ok(None);
            }
            return match facts(&mean).zero() {
                Some(true) => Ok(Some(true)),
                Some(false) => match self.sum_is_convergent(&g, k, lower, upper) {
                    Ok(v) => Ok(truth(&v)),
                    Err(Error::NotImplemented(_)) => Ok(None),
                    Err(e) => Err(e),
                },
                None => Ok(None),
            };
        }
        Ok(None)
    }
    fn conv_wave_mean(&self, u: &Expr, k: &Expr) -> Result<Option<Expr>> {
        let i = self.special(Special::ImaginaryUnit);
        let u = self.expand_(&self.rewrite(u, crate::rewrite::Target::Exp)?);
        let mut mean = vec![];
        for t in self.make_add_args(&u) {
            let mut rate = vec![];
            for factor in self.make_mul_args(&t) {
                if !has(&factor, k) {
                    continue;
                }
                let (base, power) = self.as_base_exp(&factor);
                let slope = self.diff1(&power, k)?;
                if is_special(&base, Special::E) {
                    rate.push(self.expand_(&self.div_(&slope, &i)));
                } else if base == self.int(-1) {
                    rate.push(self.mul_(vec![self.pi(), slope]));
                } else {
                    return Ok(None);
                }
            }
            let rate = self.add_(rate);
            if has(&rate, k) || facts(&rate).real() != Some(true) {
                return Ok(None);
            }
            let half_turn = self.func_(Func::Sin, vec![self.div_(&rate, &self.int(2))]);
            match facts(&half_turn).zero() {
                Some(true) => mean.push(self.subs_(&t, k, &self.zero())?),
                Some(false) => {}
                None => return Ok(None),
            }
        }
        Ok(Some(self.add_(mean)))
    }
    fn conv_limit(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>> {
        caught(self.limit_seq(e, Some(n), 5))
    }
}
