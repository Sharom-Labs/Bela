//! The methods of the single continuous and discrete distributions
//! (`SingleContinuousDistribution` in `crv.py`, `SingleDiscreteDistribution`
//! in `drv.py`): the set, density, distribution function, transforms,
//! quantile and expectations, from the closed forms of
//! [`super::crv_types`] where SymPy has them and by integration or
//! summation otherwise.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::cell::RefCell;

use super::crv_types::{Spec, spec};
use super::formula::{Formula, eval_str, fuzzy_bool};
use super::{StatsClass, class_of, not_implemented, value_error};
use crate::assume::{Fact, facts, fuzzy_and};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::integration::IntegralHints;

use StatsClass as C;

/// Which closed form of a distribution.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Form {
    Pdf,
    Cdf,
    Cf,
    Mgf,
    Quantile,
}

thread_local! {
    /// The integration hints of the query being computed (SymPy's
    /// `**kwargs` of `cdf`, `characteristic_function`, ...), which also
    /// skip the closed forms.
    static HINTS: RefCell<Option<IntegralHints>> = const { RefCell::new(None) };
}

/// Run `f` with the integration hints `hints` (`None`: no keywords).
pub fn with_integrate_hints<T>(hints: Option<IntegralHints>, f: impl FnOnce() -> T) -> T {
    // the hints are thread state that parallel regions must see
    super::install();
    let mut old = HINTS.with(|h| h.replace(hints));
    let _scope = crate::unwind::OnDrop(|| HINTS.with(|h| *h.borrow_mut() = old.take()));
    f()
}

/// Whether the query was given keywords (SymPy's `if len(kwargs) == 0`).
pub(crate) fn has_kwargs() -> bool {
    HINTS.with(|h| h.borrow().is_some())
}

fn class(d: &Expr) -> Result<StatsClass> {
    class_of(d).ok_or_else(|| Error::Type("not a distribution".into()))
}

fn attr_error(d: &Expr, attr: &str) -> Error {
    Error::Attribute(format!(
        "'{}' object has no attribute '{attr}'",
        class_of(d).map_or("Basic", StatsClass::name)
    ))
}

/// `_value_check(condition, message)` for a single condition.
fn value_check(truth: Option<bool>, msg: &str) -> Result<()> {
    if truth == Some(false) {
        return Err(value_error(msg));
    }
    Ok(())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DistContext {
    /// `dist.set`.
    fn dist_set(&self, d: &Expr) -> Result<Expr>;
    /// `dist.pdf(x)` (`pmf` for a finite distribution).
    fn dist_pdf(&self, d: &Expr, x: &Expr) -> Result<Expr>;
    /// `dist.check(*dist.args)`.
    fn dist_check(&self, d: &Expr) -> Result<()>;
    /// `dist.cdf(x)`.
    fn dist_cdf(&self, d: &Expr, x: &Expr) -> Result<Expr>;
    /// `dist.compute_cdf()`: the distribution function from the density.
    fn dist_compute_cdf(&self, d: &Expr) -> Result<Expr>;
    /// `dist.characteristic_function(t)`.
    fn dist_characteristic_function(&self, d: &Expr, t: &Expr) -> Result<Expr>;
    /// `dist.moment_generating_function(t)`.
    fn dist_moment_generating_function(&self, d: &Expr, t: &Expr) -> Result<Expr>;
    /// `compute_characteristic_function()` (`cf`) or
    /// `compute_moment_generating_function()`.
    fn dist_compute_transform(&self, d: &Expr, cf: bool) -> Result<Expr>;
    /// `dist.quantile(p)`.
    fn dist_quantile(&self, d: &Expr, p: &Expr) -> Result<Expr>;
    /// `dist.compute_quantile()`.
    fn dist_compute_quantile(&self, d: &Expr) -> Result<Expr>;
    /// `dist.expectation(expr, var, evaluate)`.
    fn dist_expectation(&self, d: &Expr, expr: &Expr, var: &Expr, evaluate: bool) -> Result<Expr>;
}

impl DistContext for crate::Context {
    fn dist_set(&self, d: &Expr) -> Result<Expr> {
        let c = class(d)?;
        if c.is_matrix_distribution() {
            return self.matrix_dist_set(d);
        }
        match c {
            C::ContinuousDistributionHandmade | C::DiscreteDistributionHandmade => {
                return Ok(d.args()[1].clone());
            }
            C::CompoundDistribution => return self.dist_set(&d.args()[0]),
            C::MarginalDistribution => return self.marginal_set(d),
            _ if c.is_joint_distribution() => return self.joint_dist_set(d),
            _ if c.is_single_finite() => return self.finite_dist_set(d),
            _ => {}
        }
        if let Some(s) = spec(c) {
            if let Some(f) = &s.set {
                return self.spec_eval(s, d, f, "", &self.zero());
            }
        }
        if c.is_single_continuous() {
            let oo = self.special(Special::Infinity);
            return self.interval(&self.neg(&oo)?, &oo, false, false);
        }
        if c.is_single_discrete() {
            return Ok(self.set_singleton(Compound::Integers));
        }
        Err(attr_error(d, "set"))
    }
    fn dist_pdf(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        let c = class(d)?;
        if c.is_matrix_distribution() {
            return self.matrix_dist_pdf(d, x);
        }
        match c {
            C::ContinuousDistributionHandmade | C::DiscreteDistributionHandmade => {
                return self.call_density(&d.args()[0], std::slice::from_ref(x));
            }
            C::CompoundDistribution => return self.compound_pdf(d, x, false),
            C::MarginalDistribution => return self.joint_pdf(d, std::slice::from_ref(x)),
            _ if c.is_joint_distribution() => return self.joint_pdf(d, std::slice::from_ref(x)),
            _ if c.is_single_finite() => return self.finite_dist_pmf(d, x),
            _ => {}
        }
        // The formulas hold on the support.
        if (c.is_single_continuous() || c.is_single_discrete())
            && facts(x).extended_real() == Some(true)
            && crate::assume::is_number(x)
            && self.set_contains(&self.dist_set(d)?, x)?.node() == &Node::Special(Special::False)
        {
            return Ok(self.zero());
        }
        match self.dist_closed_form(d, Form::Pdf, x)? {
            Some(p) if c == C::BetaDistribution => {
                // The beta kernel is a density only on its declared support.
                let below = self.relational(Compound::StrictLessThan, x, &self.zero())?;
                let within = self.relational(Compound::LessThan, x, &self.one())?;
                self.piecewise_new(
                    vec![
                        (self.zero(), below),
                        (p, within),
                        (self.zero(), self.boolean(true)),
                    ],
                    true,
                )
            }
            Some(p) => Ok(p),
            None => Err(attr_error(d, "pdf")),
        }
    }
    fn dist_check(&self, d: &Expr) -> Result<()> {
        let c = class(d)?;
        if c.is_matrix_distribution() {
            return self.matrix_dist_check(d);
        }
        match c {
            C::ContinuousDistributionHandmade => {
                let x = self.stats_dummy("x", &[]);
                let pdf = self.call_density(&d.args()[0], std::slice::from_ref(&x))?;
                let lim = self.interval_limit(&x, &d.args()[1])?;
                let val = self.stats_integrate(&pdf, &lim)?;
                let eq = self.relational(Compound::Equality, &val, &self.one())?;
                return value_check(
                    Some(eq != self.boolean(false)),
                    "The pdf on the given set is incorrect.",
                );
            }
            C::DiscreteDistributionHandmade => {
                let x = self.stats_dummy("x", &[]);
                let pdf = self.call_density(&d.args()[0], std::slice::from_ref(&x))?;
                let set = &d.args()[1];
                let lim = self.tuple_(vec![x, self.set_inf(set)?, self.set_sup(set)?]);
                let s = self.limits_new(Compound::Sum, &pdf, &[lim], 1)?;
                let val = self.doit(&s)?;
                let eq = self.relational(Compound::Equality, &val, &self.one())?;
                return value_check(
                    Some(eq != self.boolean(false)),
                    "The pdf is incorrect on the given set.",
                );
            }
            _ if c.is_single_finite() && spec(c).is_none_or(|s| s.checks.is_empty()) => {
                return self.finite_dist_check(d);
            }
            _ => {}
        }
        if c.is_joint_distribution() {
            return self.joint_check(d);
        }
        let Some(s) = spec(c) else {
            return Ok(());
        };
        let env: Vec<(&str, Expr)> = s
            .args
            .iter()
            .zip(d.args())
            .map(|(n, a)| (*n, a.clone()))
            .collect();
        for (cond, msg) in s.checks {
            let v = eval_str(self, cond, &env)?;
            let truth = match v.node() {
                Node::Compound(Compound::Tuple, items) => fuzzy_and(items.iter().map(fuzzy_bool)),
                _ => fuzzy_bool(&v),
            };
            if truth == Some(false) {
                let mut m = msg.to_string();
                for (n, a) in &env {
                    m = m.replace(&format!("{{{n}}}"), &crate::display::to_str(a));
                }
                return Err(value_error(m));
            }
        }
        Ok(())
    }
    fn dist_cdf(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        if !has_kwargs() {
            if let Some(r) = self.dist_closed_form(d, Form::Cdf, x)? {
                return Ok(r);
            }
        }
        let l = self.dist_compute_cdf(d)?;
        self.lambda_call1(&l, x)
    }
    fn dist_compute_cdf(&self, d: &Expr) -> Result<Expr> {
        let c = class(d)?;
        let z = self.real_dummy("z");
        let set = self.dist_set(d)?;
        if matches!(c, C::BetaDistribution | C::ReciprocalDistribution) {
            let x = self.real_dummy("x");
            let (left, right) = if c == C::BetaDistribution {
                (self.zero(), self.one())
            } else {
                (d.args()[0].clone(), d.args()[1].clone())
            };
            // The raw kernel only describes the density on the support.
            let kernel = self
                .dist_closed_form(d, Form::Pdf, &x)?
                .ok_or_else(|| attr_error(d, "pdf"))?;
            let limit = self.tuple_(vec![x, left.clone(), z.clone()]);
            let integral =
                crate::integration::of_density(|| self.stats_integrate(&kernel, &limit))?;
            let below = self.relational(Compound::LessThan, &z, &left)?;
            let interior = self.relational(Compound::StrictLessThan, &z, &right)?;
            let cdf = self.piecewise_new(
                vec![
                    (self.zero(), below),
                    (integral, interior),
                    (self.one(), self.boolean(true)),
                ],
                true,
            )?;
            return self.lambda1(&z, &cdf);
        }
        // A density in pieces is zero outside of the support by itself.
        let mut density_is_guarded = false;
        let (cdf, left) = if c.is_single_discrete() {
            let x = self.stats_dummy("x", &[(Fact::Integer, true)]);
            let left = self.set_inf(&set)?;
            let pdf = self.dist_pdf(d, &x)?;
            let fl = self.func(Func::Floor, std::slice::from_ref(&z))?;
            let lim = self.tuple_(vec![x, left.clone(), fl]);
            (self.stats_summation(&pdf, &lim)?, left)
        } else {
            let x = self.real_dummy("x");
            let left = self.set_start(&set)?;
            let pdf = self.doit(&self.dist_pdf(d, &x)?)?;
            density_is_guarded = matches!(pdf.node(), Node::Func(Func::Piecewise, _));
            let lim = self.tuple_(vec![x, left.clone(), z.clone()]);
            let cdf = crate::integration::of_density(|| self.stats_integrate(&pdf, &lim))?;
            (cdf, left)
        };
        let cond = self.relational(Compound::GreaterThan, &z, &left)?;
        let mut pieces = vec![(cdf, cond), (self.zero(), self.boolean(true))];
        if !c.is_single_discrete() && !density_is_guarded {
            // The antiderivative goes on growing above the support.
            let right = self.set_sup(&set)?;
            if right != self.special(Special::Infinity) {
                let above = self.relational(Compound::StrictGreaterThan, &z, &right)?;
                pieces.insert(0, (self.one(), above));
            }
        }
        let pw = self.piecewise_new(pieces, true)?;
        self.lambda1(&z, &pw)
    }
    fn dist_characteristic_function(&self, d: &Expr, t: &Expr) -> Result<Expr> {
        if !has_kwargs() {
            if let Some(r) = self.dist_closed_form(d, Form::Cf, t)? {
                return Ok(r);
            }
        }
        let l = self.dist_compute_transform(d, true)?;
        self.lambda_call1(&l, t)
    }
    fn dist_moment_generating_function(&self, d: &Expr, t: &Expr) -> Result<Expr> {
        if !has_kwargs() {
            if let Some(r) = self.dist_closed_form(d, Form::Mgf, t)? {
                return Ok(r);
            }
        }
        let l = self.dist_compute_transform(d, false)?;
        self.lambda_call1(&l, t)
    }
    fn dist_compute_transform(&self, d: &Expr, cf: bool) -> Result<Expr> {
        let c = class(d)?;
        let set = self.dist_set(d)?;
        let (x, t) = if c.is_single_discrete() && !cf {
            let t = self.real_dummy("t");
            (self.stats_dummy("x", &[(Fact::Integer, true)]), t)
        } else {
            (self.real_dummy("x"), self.real_dummy("t"))
        };
        let pdf = self.dist_pdf(d, &x)?;
        let tx = self.mul([t.clone(), x.clone()])?;
        let arg = if cf {
            self.mul([self.special(Special::ImaginaryUnit), tx])?
        } else {
            tx
        };
        let f = self.mul([self.func(Func::Exp, &[arg])?, pdf])?;
        let r = if c.is_single_discrete() {
            let lim = self.tuple_(vec![x, self.set_inf(&set)?, self.set_sup(&set)?]);
            self.stats_summation(&f, &lim)?
        } else {
            let lim = self.interval_limit(&x, &set)?;
            self.stats_integrate(&f, &lim)?
        };
        self.lambda1(&t, &r)
    }
    fn dist_quantile(&self, d: &Expr, p: &Expr) -> Result<Expr> {
        if !has_kwargs() {
            if let Some(r) = self.dist_closed_form(d, Form::Quantile, p)? {
                return Ok(r);
            }
        }
        let l = self.dist_compute_quantile(d)?;
        self.lambda_call1(&l, p)
    }
    fn dist_compute_quantile(&self, d: &Expr) -> Result<Expr> {
        let c = class(d)?;
        let set = self.dist_set(d)?;
        if c.is_single_discrete() {
            let x = self.stats_dummy("x", &[(Fact::Integer, true)]);
            let p = self.real_dummy("p");
            let left = self.set_inf(&set)?;
            let pdf = self.dist_pdf(d, &x)?;
            let lim = self.tuple_(vec![x.clone(), left, x.clone()]);
            let cdf = self.stats_summation(&pdf, &lim)?;
            let cond = self.relational(Compound::LessThan, &p, &cdf)?;
            let pw = self.piecewise_new(vec![(x, cond)], true)?;
            return self.lambda1(&p, &pw);
        }
        let x = self.real_dummy("x");
        let p = self.real_dummy("p");
        let left = self.set_start(&set)?;
        let pdf = self.dist_pdf(d, &x)?;
        let lim = self.tuple_(vec![x.clone(), left, x.clone()]);
        let cdf = crate::integration::of_density(|| self.stats_integrate(&pdf, &lim))?;
        let q = crate::ext::solve::solveset(self, &self.sub(&cdf, &p)?, &x, &set)?;
        let c0 = self.relational(Compound::GreaterThan, &p, &self.zero())?;
        let c1 = self.relational(Compound::LessThan, &p, &self.one())?;
        let cond = self.and_or(true, vec![c0, c1])?;
        let pw = self.piecewise_new(
            vec![(q, cond), (self.special(Special::NaN), self.boolean(true))],
            true,
        )?;
        self.lambda1(&p, &pw)
    }
    fn dist_expectation(&self, d: &Expr, expr: &Expr, var: &Expr, evaluate: bool) -> Result<Expr> {
        let c = class(d)?;
        match c {
            C::LogLogisticDistribution if expr == var => {
                let (a, b) = (&d.args()[0], &d.args()[1]);
                let pi = self.special(Special::Pi);
                let v = self.div(
                    &self.mul([pi.clone(), a.clone()])?,
                    &self.mul([b.clone(), self.func(Func::Sin, &[self.div(&pi, b)?])?])?,
                )?;
                return self.piecewise_new(
                    vec![
                        (
                            self.special(Special::Infinity),
                            self.relational(Compound::LessThan, b, &self.one())?,
                        ),
                        (v, self.boolean(true)),
                    ],
                    true,
                );
            }
            C::LogLogisticDistribution if evaluate => {
                if let Some(r) = self.log_logistic_polynomial_moment(d, expr, var)? {
                    return Ok(r);
                }
            }
            C::UniformDistribution => {
                let r = self.dist_expectation_base(d, expr, var, true)?;
                let (l, h) = (&d.args()[0], &d.args()[1]);
                let max = self.func(Func::Max, &[l.clone(), h.clone()])?;
                let min = self.func(Func::Min, &[l.clone(), h.clone()])?;
                let r = self.subs(&r, &max, h)?;
                return self.subs(&r, &min, l);
            }
            C::PoissonDistribution if evaluate => {
                if expr == var {
                    return Ok(d.args()[0].clone());
                }
                if let Node::Func(Func::FallingFactorial, a) = expr.node() {
                    let n = &a[1];
                    if crate::assume::ask(n, Fact::Integer) == Some(true)
                        && crate::assume::ask(n, Fact::Positive) == Some(true)
                        && a[0] == *var
                    {
                        return self.pow(&d.args()[0], n);
                    }
                }
            }
            _ => {}
        }
        self.dist_expectation_base(d, expr, var, evaluate)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DistContextInternal {
    /// Evaluate a formula of a distribution's spec: its parameters bound to
    /// the distribution's arguments, `var` to `value`, and the dummies the
    /// formula uses (`k`, `j`) fresh.
    fn spec_eval(&self, s: &Spec, d: &Expr, f: &Formula, var: &str, value: &Expr) -> Result<Expr>;
    /// The closed form `which` of a distribution of the types, `None` when
    /// SymPy's method returns None (there is no closed form).
    fn dist_closed_form(&self, d: &Expr, which: Form, value: &Expr) -> Result<Option<Expr>>;
    /// The expectation of a polynomial of a log-logistic variable, from
    /// `E(X**k) = alpha**k*(k*pi/beta)/sin(k*pi/beta)` for `k < beta`. The
    /// moments from `beta` on are infinite. `None` if `expr` isn't a
    /// polynomial in `var`.
    fn log_logistic_polynomial_moment(
        &self,
        d: &Expr,
        expr: &Expr,
        var: &Expr,
    ) -> Result<Option<Expr>>;
    /// Call a density: a `Lambda`, or a distribution (its `pdf`).
    fn call_density(&self, f: &Expr, args: &[Expr]) -> Result<Expr>;
    /// `integrate(f, lim)`.
    fn stats_integrate(&self, f: &Expr, lim: &Expr) -> Result<Expr>;
    /// `summation(f, lim)`.
    fn stats_summation(&self, f: &Expr, lim: &Expr) -> Result<Expr>;
    /// `set.start` of an Interval (the left bound of a continuous set).
    fn set_start(&self, s: &Expr) -> Result<Expr>;
    /// `SingleContinuousDistribution.expectation` and
    /// `SingleDiscreteDistribution.expectation`: by the moment generating
    /// function for a polynomial, else the integral (sum) of `expr` times
    /// the density.
    fn dist_expectation_base(
        &self,
        d: &Expr,
        expr: &Expr,
        var: &Expr,
        evaluate: bool,
    ) -> Result<Expr>;
}

impl DistContextInternal for crate::Context {
    fn spec_eval(&self, s: &Spec, d: &Expr, f: &Formula, var: &str, value: &Expr) -> Result<Expr> {
        if let Some(msg) = f.src().strip_prefix('!') {
            return Err(not_implemented(msg));
        }
        let dummies: RefCell<Vec<(String, Expr)>> = RefCell::new(vec![]);
        let env = |n: &str| -> Option<Expr> {
            if n == var {
                return Some(value.clone());
            }
            if let Some(i) = s.args.iter().position(|a| *a == n) {
                return d.args().get(i).cloned();
            }
            if n == "k" || n == "j" {
                if let Some((_, v)) = dummies.borrow().iter().find(|(m, _)| m == n) {
                    return Some(v.clone());
                }
                let given: &[(Fact, bool)] = if n == "j" {
                    &[(Fact::Integer, true)]
                } else {
                    &[]
                };
                let v = self.stats_dummy(n, given);
                dummies.borrow_mut().push((n.to_string(), v.clone()));
                return Some(v);
            }
            None
        };
        f.eval_with(self, &env)
    }
    fn dist_closed_form(&self, d: &Expr, which: Form, value: &Expr) -> Result<Option<Expr>> {
        let Some(s) = class_of(d).and_then(spec) else {
            return Ok(None);
        };
        // The transforms of the triangular distribution divide by c - a and
        // b - c: with the peak at an end, they come from the density.
        if s.class == C::TriangularDistribution
            && matches!(which, Form::Cf | Form::Mgf)
            && (d.args()[2] == d.args()[0] || d.args()[2] == d.args()[1])
        {
            return Ok(None);
        }
        let (f, var) = match which {
            Form::Pdf => (&s.pdf, "x"),
            Form::Cdf => (&s.cdf, "x"),
            Form::Cf => (&s.cf, "t"),
            Form::Mgf => (&s.mgf, "t"),
            Form::Quantile => (&s.quantile, "p"),
        };
        match f {
            Some(f) => self.spec_eval(s, d, f, var, value).map(Some),
            None => Ok(None),
        }
    }
    fn log_logistic_polynomial_moment(
        &self,
        d: &Expr,
        expr: &Expr,
        var: &Expr,
    ) -> Result<Option<Expr>> {
        let p = match self.poly_new(expr, std::slice::from_ref(var), None) {
            Ok(p) => p,
            Err(Error::Polynomial(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let (alpha, beta) = (&d.args()[0], &d.args()[1]);
        let mut degree = 0;
        let mut lead = self.zero();
        let mut sum = self.zero();
        for (m, c) in self.poly_terms(&p) {
            let k = m.first().copied().unwrap_or(0) as i64;
            if k == 0 {
                sum = self.add([sum, c])?;
                continue;
            }
            if k > degree {
                degree = k;
                lead = c.clone();
            }
            let angle = self.div(&self.mul([self.int(k), self.special(Special::Pi)])?, beta)?;
            let sine = self.func(Func::Sin, std::slice::from_ref(&angle))?;
            let moment = self.mul([c, self.pow(alpha, &self.int(k))?, self.div(&angle, &sine)?])?;
            sum = self.add([sum, moment])?;
        }
        if degree == 0 {
            return Ok(Some(sum));
        }
        let infinite = self.mul([lead, self.special(Special::Infinity)])?;
        let condition = self.relational(Compound::LessThan, beta, &self.int(degree))?;
        self.piecewise_new(vec![(infinite, condition), (sum, self.boolean(true))], true)
            .map(Some)
    }
    fn call_density(&self, f: &Expr, args: &[Expr]) -> Result<Expr> {
        match f.node() {
            Node::Compound(Compound::Lambda | Compound::IdentityFunction, _) => {
                self.lambda_call(f, args)
            }
            Node::Compound(_, _)
                if class_of(f).is_some_and(|c| {
                    c.is_joint_distribution() || c == StatsClass::MarginalDistribution
                }) =>
            {
                self.joint_pdf(f, args)
            }
            Node::Compound(_, _) if class_of(f).is_some_and(StatsClass::is_distribution) => {
                if args.len() != 1 {
                    return Err(Error::Type(format!(
                        "pdf() takes 2 positional arguments but {} were given",
                        args.len() + 1
                    )));
                }
                self.dist_pdf(f, &args[0])
            }
            Node::Compound(_, _) if class_of(f) == Some(StatsClass::Density) => {
                Err(Error::Type("'Density' object is not callable".into()))
            }
            _ => Err(Error::Type(format!(
                "'{}' object is not callable",
                crate::order::class_name(f)
            ))),
        }
    }
    fn stats_integrate(&self, f: &Expr, lim: &Expr) -> Result<Expr> {
        let i = self.limits_new(Compound::Integral, f, std::slice::from_ref(lim), 1)?;
        if !crate::integration::is_integral(&i) {
            return Ok(i);
        }
        let mut hints = HINTS.with(|h| h.borrow().clone()).unwrap_or_default();
        hints.deep = false;
        crate::integration::doit(self, &i, &hints)
    }
    fn stats_summation(&self, f: &Expr, lim: &Expr) -> Result<Expr> {
        let s = self.limits_new(Compound::Sum, f, std::slice::from_ref(lim), 1)?;
        if !matches!(s.node(), Node::Compound(Compound::Sum, _)) {
            return Ok(s);
        }
        self.limits_doit(&s, false)
    }
    fn set_start(&self, s: &Expr) -> Result<Expr> {
        match s.node() {
            Node::Compound(Compound::Interval, a) => Ok(a[0].clone()),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'start'",
                crate::order::class_name(s)
            ))),
        }
    }
    fn dist_expectation_base(
        &self,
        d: &Expr,
        expr: &Expr,
        var: &Expr,
        evaluate: bool,
    ) -> Result<Expr> {
        let c = class(d)?;
        let discrete = c.is_single_discrete();
        let set = self.dist_set(d)?;
        let full = |e: &Expr| -> Result<Expr> {
            let f = self.mul([e.clone(), self.dist_pdf(d, var)?])?;
            if discrete {
                let lim = self.tuple_(vec![var.clone(), self.set_inf(&set)?, self.set_sup(&set)?]);
                if evaluate {
                    self.stats_summation(&f, &lim)
                } else {
                    self.limits_new(Compound::Sum, &f, &[lim], 1)
                }
            } else {
                let lim = self.interval_limit(var, &set)?;
                if evaluate {
                    self.stats_integrate(&f, &lim)
                } else {
                    self.limits_new(Compound::Integral, &f, &[lim], 1)
                }
            }
        };
        if !evaluate {
            return full(expr);
        }
        let p = match self.poly_new(expr, std::slice::from_ref(var), None) {
            Ok(p) => p,
            Err(Error::Polynomial(_)) => return full(expr),
            Err(e) => return Err(e),
        };
        if !discrete && self.poly_is_zero(&p) {
            return Ok(self.zero());
        }
        let t = self.real_dummy("t");
        let mgf = if discrete {
            self.dist_moment_generating_function(d, &t)?
        } else {
            match self.dist_closed_form(d, Form::Mgf, &t) {
                Ok(Some(m)) => m,
                // Moments can exist without a moment generating function.
                Ok(None) | Err(Error::NotImplemented(_)) => return full(expr),
                Err(e) => return Err(e),
            }
        };
        let deg = self.poly_degree(&p, 0).unwrap_or(0).max(0);
        let ser = match self.series(
            &mgf,
            Some(&t),
            &self.zero(),
            deg + 1,
            "+",
            None,
            &self.one(),
        ) {
            Ok(ser) => ser,
            // No expansion at 0: not all moments are finite.
            Err(Error::Pole(_)) => return full(expr),
            Err(e) => return Err(e),
        };
        let ser = self.remove_o(&ser);
        let taylor = match self.poly_new(&ser, std::slice::from_ref(&t), None) {
            Ok(p) => p,
            Err(Error::Polynomial(_)) => return full(expr),
            Err(e) => return Err(e),
        };
        let coeff = |p: &bela_polytools::poly::Poly, k: i64| -> Expr {
            self.poly_terms(p)
                .into_iter()
                .find(|(m, _)| m.first().copied().unwrap_or(0) as i64 == k)
                .map_or_else(|| self.zero(), |(_, c)| c)
        };
        let mut result = self.zero();
        for k in 0..=deg {
            let fk = self.func(Func::Factorial, &[self.int(k)])?;
            let term = self.mul([coeff(&p, k), coeff(&taylor, k), fk])?;
            result = self.add([result, term])?;
        }
        Ok(result)
    }
}

#[cfg(test)]
#[path = "dist/tests.rs"]
mod tests;
