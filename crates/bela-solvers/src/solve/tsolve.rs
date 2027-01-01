//! `_tsolve(eq, sym, **flags)`: transcendental equations, by inversion,
//! factoring, logarithms, powers and rewriting in `exp`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use num_traits::Signed;

use super::SolveFlags;
use super::single::power_exp_hints;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::rewrite::Target;
use crate::util::{has, is_func, not_finite};

/// The number of subexpressions satisfying `p`, with repeats.
fn count_where(e: &Expr, p: &impl Fn(&Expr) -> bool) -> usize {
    crate::per_node::count_occurrences(e, p)
}

/// `_filtered_gens(None, sym)`: `as_poly()` returned `None`.
fn none_gens() -> Error {
    Error::Attribute("'NoneType' object has no attribute 'gens'".into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveTsolveContext {
    /// Checked entry point for SymPy's private transcendental-solver helper.
    fn solve_tsolve_pub(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Expr>>>;
}

impl SolveTsolveContext for crate::Context {
    fn solve_tsolve_pub(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Expr>>> {
        self.check(eq)?;
        self.check(sym)?;
        self.tsolve(eq, sym, flags)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveTsolveContextInternal {
    /// `_tsolve(eq, sym, **flags)`: `None` when it fails.
    fn tsolve(&self, eq: &Expr, sym: &Expr, flags: &SolveFlags) -> Result<Option<Vec<Expr>>>;
    fn tsolve_guarded(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Expr>>>;
    /// The main body of `_tsolve` (inside its `try`): `Some(r)` where it
    /// returns `r` (which may be `None`: `return _tsolve(f - rhs)`), `None`
    /// where it falls through to the Lambert and `force` steps.
    fn tsolve_main(
        &self,
        eq: &Expr,
        sym: &Expr,
        lhs: &Expr,
        rhs: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<Option<Vec<Expr>>>>;
    /// The `Pow` case of `_tsolve`.
    #[allow(clippy::too_many_arguments)]
    fn tsolve_pow(
        &self,
        eq: &Expr,
        sym: &Expr,
        lhs: &Expr,
        base: &Expr,
        ex: &Expr,
        rhs: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<Vec<Expr>>>;
    /// `e.rewrite(exp)`, evaluated again.
    fn exponential_form(&self, e: &Expr) -> Result<Expr>;
    /// `e` with a new symbol, noted in `held`, for each part without `sym`
    /// that `exponential_form` changes again and again.
    fn hold_growing_constants(
        &self,
        e: &Expr,
        sym: &Expr,
        held: &mut Vec<(Expr, Expr)>,
    ) -> Result<Expr>;
    /// `equal(expr1, expr2)` in `_tsolve`.
    fn tsolve_equal(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// The bivariate (Lambert) part of `_tsolve`.
    fn tsolve_bivariate(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &mut SolveFlags,
        rhs_out: &mut Expr,
        lhs_out: &mut Expr,
    ) -> Result<Option<Vec<Expr>>>;
    /// A simpler (`nsimplify`'d) form of each Lambert solution when it
    /// satisfies `eq` and has no more operations.
    fn nsimplify_lambert(&self, eq: &Expr, sym: &Expr, sols: Vec<Expr>) -> Result<Vec<Expr>>;
}

impl SolveTsolveContextInternal for crate::Context {
    fn tsolve(&self, eq: &Expr, sym: &Expr, flags: &SolveFlags) -> Result<Option<Vec<Expr>>> {
        crate::recursion::nested(|| self.tsolve_guarded(eq, sym, flags))?
    }
    fn tsolve_guarded(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Expr>>> {
        let mut flags = flags.clone();
        let saw = flags
            .tsolve_saw
            .get_or_insert_with(|| Arc::new(Mutex::new(vec![])))
            .clone();
        // A change of variable gives the same equation in a new unknown, so
        // the name of the unknown doesn't count: `x -> 1/x` applied twice
        // leads back to the first one.
        let given = match sym.node() {
            Node::Symbol(s) => s.given().to_vec(),
            _ => vec![],
        };
        let unknown = self.symbol_with("tsolve unknown", &given)?;
        let key = self.xreplace1(eq, sym, &unknown);
        if saw.lock().expect("lock").contains(&key) {
            return Ok(None);
        }
        saw.lock().expect("lock").push(key);
        let (mut rhs, mut lhs) = self.solve_invert(eq, std::slice::from_ref(sym))?;
        if lhs == *sym {
            return Ok(Some(vec![rhs]));
        }
        // Inversion can eliminate the unknown. An identity can still have
        // domain restrictions, so it is not a list of isolated roots. In
        // particular do not send a symbol-free lhs to _filtered_gens(None).
        if !self.has_free_expr(&lhs, sym) && !self.has_free_expr(&rhs, sym) {
            return Ok(None);
        }
        match self.tsolve_main(eq, sym, &lhs, &rhs, &mut flags) {
            Ok(Some(r)) => return Ok(r),
            Ok(None) | Err(Error::NotImplemented(_)) => {}
            Err(e) => return Err(e),
        }
        // `flags.pop('bivariate', True)`: later calls see the default again
        // (unless the bivariate step sets it).
        if std::mem::replace(&mut flags.bivariate, true) {
            // (the lambert step reassigns `rhs, lhs`, which the `force`
            // step below then uses)
            if let Some(r) = self.tsolve_bivariate(eq, sym, &mut flags, &mut rhs, &mut lhs)? {
                return Ok(Some(r));
            }
        }
        // `flags.pop('force', True)`
        if flags.force.take().unwrap_or(true) {
            flags.force = Some(false);
            let d = self.sub(&lhs, &rhs)?;
            let (pos, reps) = self.posify(&d)?;
            if matches!(rhs.node(), Node::Special(Special::ComplexInfinity)) {
                return Ok(Some(vec![]));
            }
            let u = reps
                .iter()
                .find(|(_, s)| s == sym)
                .map_or_else(|| sym.clone(), |(d, _)| d.clone());
            if has(&pos, &u) {
                match self.vsolve_f(&pos, &u, &flags) {
                    Ok(soln) => {
                        let back: Vec<(Expr, Expr)> = reps.to_vec();
                        let mut out = vec![];
                        for s in soln {
                            out.push(self.put_back_dict(&s, &back)?);
                        }
                        return Ok(Some(out));
                    }
                    Err(Error::NotImplemented(_)) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(None)
    }
    fn tsolve_main(
        &self,
        eq: &Expr,
        sym: &Expr,
        lhs: &Expr,
        rhs: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<Option<Vec<Expr>>>> {
        let vs = |e: &Expr, flags: &SolveFlags| self.vsolve_f(e, sym, flags);
        match lhs.node() {
            Node::Add(_) => {
                let f = self.factor(&self.powdenest(&self.sub(lhs, rhs)?), &[])?;
                if let Node::Mul(_) = f.node() {
                    return vs(&f, flags).map(|v| Some(Some(v)));
                }
                if !rhs.is_zero() {
                    let f = self.logcombine(lhs, flags.force.unwrap_or(true));
                    let is_log = |e: &Expr| is_func(e, Func::Log);
                    if count_where(&f, &is_log) != count_where(lhs, &is_log) {
                        if is_log(&f) {
                            let e = self.sub(
                                &f.args()[0],
                                &self.func(Func::Exp, std::slice::from_ref(rhs))?,
                            )?;
                            return vs(&e, flags).map(|v| Some(Some(v)));
                        }
                        return self.tsolve(&self.sub(&f, rhs)?, sym, flags).map(Some);
                    }
                }
            }
            Node::Pow([base, ex]) => {
                return self
                    .tsolve_pow(eq, sym, lhs, base, ex, rhs, flags)
                    .map(Some);
            }
            Node::Func(f, a) if a.len() == 1 => match f {
                Func::Sin | Func::Cos => {
                    let pi = self.special(Special::Pi);
                    let inv = if *f == Func::Sin {
                        Func::Asin
                    } else {
                        Func::Acos
                    };
                    let i0 = self.func(inv, std::slice::from_ref(rhs))?;
                    let shift = if *f == Func::Sin {
                        pi
                    } else {
                        self.mul([self.int(2), pi])?
                    };
                    let i1 = self.sub(&shift, &i0)?;
                    let mut soln = vec![];
                    for i in [i0, i1] {
                        for s in vs(&self.sub(&a[0], &i)?, flags)? {
                            if !soln.contains(&s) {
                                soln.push(s);
                            }
                        }
                    }
                    return Ok(Some(Some(soln)));
                }
                Func::LambertW => {
                    let e = self.mul([
                        rhs.clone(),
                        self.func(Func::Exp, std::slice::from_ref(rhs))?,
                    ])?;
                    return vs(&self.sub(&a[0], &e)?, flags).map(|v| Some(Some(v)));
                }
                _ => {}
            },
            _ => {}
        }
        // `lhs.rewrite(exp)` raises what an evaluation below raises (a
        // comparison's `is_comparable` evaluating an mpmath failure); only
        // NotImplementedError is caught around it.
        let pending =
            || crate::build::deferred_error_pending() || crate::build::func::eval_error_pending();
        let was_pending = pending();
        // A power of a constant like `u(2)` gets another factor each time, so
        // the equation would never be one seen before.
        let mut held = vec![];
        let kept = self.hold_growing_constants(lhs, sym, &mut held)?;
        let rewrite = crate::ode_helpers::xreplace(&self.exponential_form(&kept)?, &held)?;
        if !was_pending
            && pending()
            && let Some(error) = crate::build::take_pending_error()
        {
            return Err(error);
        }
        if rewrite != *lhs {
            return vs(&self.sub(&rewrite, rhs)?, flags).map(|v| Some(Some(v)));
        }
        Ok(None)
    }
    fn exponential_form(&self, e: &Expr) -> Result<Expr> {
        let rewrite = self.rewrite(e, Target::Exp)?;
        // rebuild(rewrite): the tree evaluated again
        Ok(
            crate::traverse::try_map_post_order(std::slice::from_ref(&rewrite), |node, args| {
                self.rebuild(node, args)
            })?
            .pop()
            .unwrap(),
        )
    }
    fn hold_growing_constants(
        &self,
        e: &Expr,
        sym: &Expr,
        held: &mut Vec<(Expr, Expr)>,
    ) -> Result<Expr> {
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        if !self.has_free_expr(e, sym) {
            // Other constants don't change, or only once.
            let power = |e: &Expr| {
                matches!(e.node(), Node::Pow([base, _])
                    if !matches!(base.node(), Node::Number(_) | Node::Special(_)))
            };
            if count_where(e, &power) == 0 {
                return Ok(e.clone());
            }
            let once = self.exponential_form(e)?;
            if once == *e || self.exponential_form(&once)? == once {
                return Ok(e.clone());
            }
            if let Some((name, _)) = held.iter().find(|(_, constant)| constant == e) {
                return Ok(name.clone());
            }
            let name = self.dummy(Some("constant"), &[], None)?;
            held.push((name.clone(), e.clone()));
            return Ok(name);
        }
        let old = e.args();
        let new = old
            .iter()
            .map(|a| self.hold_growing_constants(a, sym, held))
            .collect::<Result<Vec<_>>>()?;
        if new.as_slice() == old {
            return Ok(e.clone());
        }
        self.rebuild(e.node(), new)
    }
    #[allow(clippy::too_many_arguments)]
    fn tsolve_pow(
        &self,
        eq: &Expr,
        sym: &Expr,
        lhs: &Expr,
        base: &Expr,
        ex: &Expr,
        rhs: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<Vec<Expr>>> {
        let vs = |e: &Expr| self.vsolve_f(e, sym, flags);
        if matches!(ex.as_number(), Some(Number::Integer(_))) {
            let d = self.sub(lhs, rhs)?;
            if d != *eq {
                return vs(&d).map(Some);
            }
        }
        if !self.free_symbols(ex).contains(sym) {
            let r = self.pow(rhs, &self.div(&self.one(), ex)?)?;
            return vs(&self.sub(base, &r)?).map(Some);
        }
        if self
            .free_symbols(rhs)
            .iter()
            .any(|t| matches!(t.node(), Node::Symbol(s) if s.dummy_index().is_some()))
        {
            return Err(Error::NotImplemented(String::new()));
        }
        if rhs.is_zero() {
            let sol_base = vs(base)?;
            let mut out = vec![];
            for s in sol_base {
                if !self.subs(ex, sym, &s)?.is_zero() {
                    out.push(s);
                }
            }
            return Ok(Some(out));
        }
        if !has(base, sym) {
            if base.is_zero() {
                return if rhs.is_zero() {
                    Ok(Some(vec![]))
                } else {
                    vs(ex).map(Some)
                };
            }
            let (rb, re) = self.as_base_exp(rhs);
            let mut sol = if *base == rb {
                vs(&self.sub(ex, &re)?)?
            } else {
                let l = self.func(
                    Func::Exp,
                    &[self.mul([
                        self.func(Func::Log, std::slice::from_ref(base))?,
                        ex.clone(),
                    ])?],
                )?;
                let r = self.func(
                    Func::Exp,
                    &[self.func(Func::Log, std::slice::from_ref(rhs))?],
                )?;
                vs(&self.sub(&l, &r)?)?
            };
            // guess a rational exponent
            let opts = crate::build::simplification_options::NsimplifyOpts::default();
            let ar = self.func(Func::Abs, std::slice::from_ref(rhs))?;
            let ab = self.func(Func::Abs, std::slice::from_ref(base))?;
            let ratio = self.div(&self.func(Func::Log, &[ar])?, &self.func(Func::Log, &[ab])?)?;
            let e_rat = self.nsimplify(&ratio, &opts)?;
            let e_rat = self.simplify(&self.posify(&e_rat)?.0, Default::default())?;
            let (n, d) = self.fraction(&e_rat, false);
            let lhs_e = self.sub(&self.pow(base, &n)?, &self.pow(rhs, &d)?)?;
            if self.expand_(&lhs_e).is_zero() {
                let mut keep = vec![];
                for s in sol {
                    let v = self.subs(ex, sym, &s)?;
                    if self.tsolve_equal(&v, &e_rat)? != Some(true) {
                        keep.push(s);
                    }
                }
                sol = keep;
                for s in vs(&self.sub(ex, &e_rat)?)? {
                    sol.push(s);
                }
            }
            let mut out = vec![];
            for s in sol {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            return Ok(Some(out));
        }
        // f(x)**g(x) == c
        let mut sol = vec![];
        let mut unsolved = false;
        let logform = self.sub(
            &self.mul([
                ex.clone(),
                self.func(Func::Log, std::slice::from_ref(base))?,
            ])?,
            &self.func(Func::Log, std::slice::from_ref(rhs))?,
        )?;
        if logform != self.sub(lhs, rhs)? {
            match vs(&logform) {
                Ok(v) => sol.extend(v),
                Err(Error::NotImplemented(_)) => unsolved = true,
                Err(e) => return Err(e),
            }
        }
        let mut check: Vec<Expr> = vec![];
        if rhs.is_one() {
            check.extend(vs(ex)?);
            check.extend(vs(&self.sub(base, &self.one())?)?);
            check.extend(vs(&self.add([base.clone(), self.one()])?)?);
        } else if let Some(n @ (Number::Integer(_) | Number::Rational(_))) = rhs.as_number() {
            let (p, q) = n.as_fraction().unwrap();
            let (p, q) = (p.to_big(), q.to_big());
            for d in bela_ntheory::factor::divisors(&p.abs(), false) {
                if d == BigInt::from(1) {
                    continue;
                }
                let Some((e, t)) = self.integer_log(
                    &self.integer(Integer::from_big(p.clone())),
                    &self.integer(Integer::from_big(d.clone())),
                )?
                else {
                    continue;
                };
                if !t {
                    continue;
                }
                let ev = e
                    .as_number()
                    .and_then(Number::as_integer)
                    .map(|i| i.to_big())
                    .unwrap_or_default();
                for s in bela_ntheory::factor::divisors(&q.abs(), false) {
                    let ee: u32 = ev.clone().try_into().unwrap_or(0);
                    if s.pow(ee) == q {
                        let r = self
                            .rational(Integer::from_big(d.clone()), Integer::from_big(s.clone()))?;
                        check.extend(vs(&self.sub(base, &r)?)?);
                        check.extend(vs(&self.add([base.clone(), r])?)?);
                        check.extend(vs(&self.sub(ex, &e)?)?);
                    }
                }
            }
        } else if crate::assume::facts(rhs).irrational() == Some(true) {
            let (b_l, e_l) = self.as_base_exp(base);
            let (n, d) = self.as_numer_denom(&self.mul([e_l.clone(), ex.clone()])?);
            let (b, e) = self.as_base_exp(&self.sqrtdenest(rhs, 3)?);
            for i in vs(&self.sub(base, &b)?)? {
                check.push(self.sqrtdenest(&i, 3)?);
            }
            for i in vs(&self.sub(ex, &e)?)? {
                check.push(self.sqrtdenest(&i, 3)?);
            }
            let ed = self.mul([e_l.clone(), d.clone()])?;
            if !ed.is_one() {
                let e2 = self.sub(&self.pow(&b_l, &n)?, &self.pow(rhs, &ed)?)?;
                check.extend(vs(&e2)?);
            }
        }
        for s in check {
            let sol1 = [(sym.clone(), s.clone())];
            let mut ok = self.solves_numerically(eq, &sol1)?;
            if ok.is_none() {
                ok = self.equals(&self.subs(eq, sym, &s)?, &self.zero())?;
            }
            if ok == Some(true) {
                sol.push(s);
            }
        }
        // That no guess was right says nothing about other solutions.
        if unsolved && sol.is_empty() {
            return Err(Error::NotImplemented(String::new()));
        }
        let mut out = vec![];
        for s in sol {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        Ok(Some(out))
    }
    fn tsolve_equal(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let u = self.dummy(None, &[], None)?;
        let e = self.sub(a, &u)?;
        let r = self.solves_numerically(&e, &[(u, b.clone())])?;
        if r.is_none() {
            let opts = crate::build::simplification_options::NsimplifyOpts::default();
            if self.nsimplify(a, &opts)? != self.nsimplify(b, &opts)? {
                return Ok(Some(false));
            }
            return self.equals(a, b);
        }
        Ok(r)
    }
    fn tsolve_bivariate(
        &self,
        eq: &Expr,
        sym: &Expr,
        flags: &mut SolveFlags,
        rhs_out: &mut Expr,
        lhs_out: &mut Expr,
    ) -> Result<Option<Vec<Expr>>> {
        // Expanding a positive rational base splits it into two apparent
        // generators. Preserve it as one exponential for Lambert inversion:
        // b**u = exp(log(b)*u), including for complex u.
        let normalized = self.replace_bottom_up(eq, &mut |term| {
            if let Node::Pow([base, exponent]) = term.node()
                && matches!(base.as_number(), Some(Number::Rational(_)))
                && crate::assume::facts(base).positive() == Some(true)
                && self.has_free_expr(exponent, sym)
            {
                let log = self.func(Func::Log, std::slice::from_ref(base))?;
                let argument = self.mul([log, exponent.clone()])?;
                return self.func(Func::Exp, &[argument]).map(Some);
            }
            Ok(None)
        })?;
        if normalized != *eq {
            let generators = crate::util::atoms_where(&normalized, |term| is_func(term, Func::Exp));
            match self.solve_lambert(&normalized, sym, &generators) {
                Ok(sols) => return self.nsimplify_lambert(eq, sym, sols).map(Some),
                Err(Error::NotImplemented(_)) => {}
                Err(e) => return Err(e),
            }
        }
        // the generator in a log with exponent 1
        let logs = crate::util::atoms_where(eq, |e| is_func(e, Func::Log));
        let mut spow: Option<Expr> = None;
        for j in &logs {
            for i in crate::util::atoms_where(j, |e| matches!(e.node(), Node::Pow(_))) {
                // `x**x` is no power of `x` to put another unknown for.
                if i.args()[0] == *sym && !has(&i.args()[1], sym) {
                    let e = i.args()[1].clone();
                    spow = Some(match spow {
                        None => e,
                        Some(m) => {
                            let lt =
                                self.relational(crate::expr::Compound::StrictLessThan, &e, &m)?;
                            // Where that isn't known, either is a try.
                            if matches!(self.rel_truth(&lt), Ok(true)) {
                                e
                            } else {
                                m
                            }
                        }
                    });
                }
            }
        }
        let spow = spow.unwrap_or_else(|| self.one());
        if !spow.is_one() {
            let p = self.pow(sym, &spow)?;
            let u = self.dummy(Some("bivariate-cov"), &[], None)?;
            let ueq = self.subs(eq, &p, &u)?;
            if !self.free_symbols(&ueq).contains(sym) {
                let sol = self.vsolve_f(&ueq, &u, flags)?;
                let inv = self.vsolve_f(&self.sub(&p, &u)?, sym, &SolveFlags::default())?;
                let mut out = vec![];
                for i in &inv {
                    for s in &sol {
                        out.push(self.put_back(i, &u, s)?);
                    }
                }
                return Ok(Some(out));
            }
        }
        let gens = match self.poly_new(eq, &[], None) {
            Ok(p) => self.filtered_gens(&p.gens, sym)?,
            Err(Error::Polynomial(_)) => return Err(none_gens()),
            Err(e) => return Err(e),
        };
        let mut up_or_log: Vec<Expr> = vec![];
        for gi in &gens {
            if is_func(gi, Func::Exp)
                || is_func(gi, Func::Log)
                || matches!(gi.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)))
            {
                up_or_log.push(gi.clone());
            } else if let Node::Pow(_) = gi.node() {
                let gs = self.powdenest(&self.expand_with(gi, &power_exp_hints()));
                if let Node::Pow([_, e]) = gs.node()
                    && self.free_symbols(e).contains(sym)
                {
                    up_or_log.push(gi.clone());
                }
            }
        }
        let zero = self.zero();
        let reps: Vec<(Expr, Expr)> = up_or_log
            .iter()
            .map(|g| (g.clone(), zero.clone()))
            .collect();
        let pe = self.expand_with(eq, &power_exp_hints());
        let eq_down = self.subs_dict(&self.expand_log_full(&pe, true, false, false)?, &reps)?;
        let eq2 = self.add([
            self.factor_deep(&eq_down, &Default::default())?,
            self.sub(eq, &eq_down)?,
        ])?;
        let eq2 = self.expand_with(&eq2, &power_exp_hints());
        // Where `exp(x)` is put to 0, `exp(-x)` has no value.
        if not_finite(&eq2) {
            return Ok(None);
        }
        let (rhs, lhs) = self.solve_invert(&eq2, std::slice::from_ref(sym))?;
        *rhs_out = rhs.clone();
        *lhs_out = lhs.clone();
        if !has(&lhs, sym) {
            return Ok(None);
        }
        // `_filtered_gens(lhs.as_poly(), sym)`: an expression that is no
        // polynomial (e.g. a constant after the inversion) is a `None`.
        let g = match self.poly_new(&lhs, &[], None) {
            Ok(p) => self.filtered_gens(&p.gens, sym)?,
            Err(Error::Polynomial(_)) => return Err(none_gens()),
            Err(e) => return Err(e),
        };
        let e2 = self.sub(&lhs, &rhs)?;
        match self.solve_lambert(&e2, sym, &g) {
            Ok(sols) => return self.nsimplify_lambert(&e2, sym, sols).map(Some),
            Err(Error::NotImplemented(_)) => {}
            Err(e) => return Err(e),
        }
        if g.len() == 2 {
            // `bivariate_type(lhs - rhs, *g)`, in the set's order.
            match self.bivariate_type(&e2, &g[0], &g[1]) {
                Ok(Some((gg, p, u))) => {
                    flags.bivariate = false;
                    // Without an inverse or a solution the next way is tried.
                    let solved = (|| -> Result<Option<(Vec<Expr>, Vec<Expr>)>> {
                        let inversion = self.tsolve(&self.sub(&gg, &u)?, sym, flags)?;
                        let Some(inversion) = inversion.filter(|found| !found.is_empty()) else {
                            return Ok(None);
                        };
                        let sol = self.vsolve_f(&p, &u, flags)?;
                        Ok(Some((inversion, sol)))
                    })();
                    let solved = match solved {
                        Err(Error::NotImplemented(_)) => None,
                        other => other?,
                    };
                    if let Some((inversion, sol)) = solved {
                        let mut out = vec![];
                        for i in &inversion {
                            for s in &sol {
                                let v = self.put_back(i, &u, s)?;
                                if !out.contains(&v) {
                                    out.push(v);
                                }
                            }
                        }
                        // `list({i.subs(u, s) ...})`
                        return Ok(Some(crate::python_hash::expr_set_order(out)));
                    }
                }
                // `except NotImplementedError`: a PolynomialError propagates.
                Ok(None) | Err(Error::NotImplemented(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
    fn nsimplify_lambert(&self, eq: &Expr, sym: &Expr, mut sols: Vec<Expr>) -> Result<Vec<Expr>> {
        let opts = crate::build::simplification_options::NsimplifyOpts::default();
        for s in &mut sols {
            let ns = self.nsimplify(s, &opts)?;
            if ns != *s && self.count_ops(&ns) <= self.count_ops(s) {
                let mut ok = self.solves_numerically(eq, &[(sym.clone(), ns.clone())])?;
                if ok.is_none() {
                    ok = self.equals(&self.subs(eq, sym, &ns)?, &self.zero())?;
                }
                if ok == Some(true) {
                    *s = ns;
                }
            }
        }
        Ok(sols)
    }
}
