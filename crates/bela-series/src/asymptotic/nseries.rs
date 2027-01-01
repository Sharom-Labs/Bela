//! `series`, `nseries` and the `_eval_nseries` methods of `Add`, `Mul`,
//! `Pow` and `Function` (the elementary functions' own methods are in
//! `elementary.rs`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

use super::leading::Logx;
use super::order::order_expr;
use super::*;

pub mod asymptotic;
pub mod degrees;
pub mod functions;
pub mod multiplication;
pub mod powers;

/// Expose scaled Bessel I before expanding products or reciprocals. A
/// reciprocal then has a decaying exponential outside an algebraic power,
/// rather than a growing exponential that the inner series cannot expand.
/// Cancel any matching exponentials before they can be discarded as flat.
/// The scaling is an equality on the real expansion ray.
fn scale_bessel_i(c: &Context, e: &Expr, x: &Expr, end: &Expr) -> Result<Expr> {
    let mut result = e.clone();
    let positive_x = c.new_dummy(None, &[(crate::assume::Fact::Positive, true)]);
    let ray = if end == &c.oo() {
        positive_x
    } else {
        c.neg_(&positive_x)
    };
    let at_positive_infinity = |u: &Expr| -> Result<bool> {
        let near = c.subs1(u, x, &ray)?;
        Ok(facts(&near).extended_real() == Some(true)
            && c.asymptotic_limit(u, x, end, "+").ok().as_ref() == Some(&c.oo()))
    };
    for power in post_order(std::slice::from_ref(e)) {
        let Node::Pow([base, exponent]) = power.node() else {
            continue;
        };
        let Node::Func(Func::Besseli, args) = base.node() else {
            continue;
        };
        let (order, arg) = (&args[0], &args[1]);
        if !matches!(exponent.as_number(), Some(Number::Integer(n)) if n.is_negative())
            || c.has_free(order, x)
            || !c.has_free(arg, x)
        {
            continue;
        }
        for reflect in [false, true] {
            let u = if reflect { c.neg_(arg) } else { arg.clone() };
            if !at_positive_infinity(&u)? {
                continue;
            }
            let rate = c.mul_r(vec![exponent.clone(), u.clone()])?;
            let decay = c.func_r(Func::Exp, vec![rate])?;
            let scaled = c.func_r(Func::BesseliTractable, vec![order.clone(), u])?;
            let mut factors = vec![decay, c.pow_r(&scaled, exponent)?];
            if reflect {
                let phase = c.mul_r(vec![order.clone(), exponent.clone()])?;
                factors.push(c.pow_r(&c.int(-1), &phase)?);
            }
            result = c.xreplace1(&result, &power, &c.mul_r(factors)?);
            break;
        }
    }
    for product in post_order(std::slice::from_ref(&result)) {
        let Node::Mul(factors) = product.node() else {
            continue;
        };
        let mut retained = factors.to_vec();
        for factor in factors.iter() {
            let Node::Func(Func::Besseli, args) = factor.node() else {
                continue;
            };
            let (order, arg) = (&args[0], &args[1]);
            if c.has_free(order, x) || !c.has_free(arg, x) {
                continue;
            }
            for reflect in [false, true] {
                let u = if reflect { c.neg_(arg) } else { arg.clone() };
                let decay = c.func_r(Func::Exp, vec![c.neg_(&u)])?;
                let Some(j) = retained.iter().position(|a| *a == decay) else {
                    continue;
                };
                if !at_positive_infinity(&u)? {
                    continue;
                }
                retained.remove(j);
                let j = retained
                    .iter()
                    .position(|a| a == factor)
                    .expect("Bessel factor");
                let scaled = c.func_r(Func::BesseliTractable, vec![order.clone(), u])?;
                retained[j] = if reflect {
                    c.mul_r(vec![c.pow_r(&c.int(-1), order)?, scaled])?
                } else {
                    scaled
                };
                break;
            }
        }
        if retained.as_slice() != &**factors {
            result = c.xreplace1(&result, &product, &c.mul_r(retained)?);
        }
    }
    Ok(result)
}

/// Arithmetic over an arm selected by an equality at a fixed nonzero
/// coordinate. Only the local series is valid after that switch disappears.
fn arithmetic_with_off_center_switch(c: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> bool {
    fn has_switch(c: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> bool {
        match e.node() {
            Node::Add(args) | Node::Mul(args) => args.iter().any(|a| has_switch(c, a, x, cdir)),
            Node::Func(Func::Piecewise, pairs) if pairs.len() == 2 => {
                let condition = &pairs[0].args()[1];
                let Node::Compound(Compound::Equality | Compound::Unequality, sides) =
                    condition.node()
                else {
                    return false;
                };
                [(&sides[0], &sides[1]), (&sides[1], &sides[0])]
                    .into_iter()
                    .any(|(var, point)| var == x && point.as_number().is_some() && !point.is_zero())
                    && c.piecewise_punctured_branch(e, x, cdir).is_some()
            }
            _ => false,
        }
    }
    matches!(e.node(), Node::Add(_) | Node::Mul(_)) && has_switch(c, e, x, cdir)
}

/// A Python dict from exponents to coefficients (insertion-ordered, keys
/// compared structurally).
#[derive(Clone, Default)]
pub(crate) struct OrderedDict(pub Vec<(Expr, Expr)>);

impl OrderedDict {
    /// `d[k] = d.get(k, 0) + v`.
    pub(crate) fn add(&mut self, c: &Context, k: &Expr, v: Expr) -> Result<()> {
        match self.0.iter_mut().find(|(kk, _)| kk == k) {
            Some(slot) => slot.1 = c.py_add(&slot.1, &v)?,
            None => self.0.push((k.clone(), c.py_add(&c.zero(), &v)?)),
        }
        Ok(())
    }
}

pub(crate) fn list_str(v: &[Expr]) -> String {
    let parts: Vec<String> = v.iter().map(|e| e.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesContext {
    /// `e.asymptotic_series(x, x0, n, dir, logx, cdir)` with `n` given (bela has no
    /// lazy `lseries`). `x = None` takes the only free symbol.
    #[allow(clippy::too_many_arguments)]
    fn asymptotic_series(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e._eval_nseries(x, n, logx, cdir)` called directly (without
    /// `nseries`'s shortcut for an `e` free of `x`).
    fn asymptotic_eval_nseries_direct(
        &self,
        e: &Expr,
        x: &Expr,
        n: i64,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e.asymptotic_nseries(x, x0, n, dir, logx, cdir)`.
    #[allow(clippy::too_many_arguments)]
    fn asymptotic_nseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e.asymptotic_nseries(x, n=n, logx=logx, cdir=cdir)` at 0 from the right.
    fn asymptotic_nser(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e._eval_nseries(x, n, logx, cdir)`.
    fn asymptotic_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticNseriesContext for crate::Context {
    #[allow(clippy::too_many_arguments)]
    fn asymptotic_series(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        if let Some(v) = x {
            if crate::indexed::kind(v).is_some() {
                return crate::indexed::integration::series(e, v, x0, n, dir, logx, cdir);
            }
        }
        let x = match x {
            Some(x) => x.clone(),
            None => {
                let syms = self.free_symbols_sorted(e);
                match syms.len() {
                    0 => return Ok(e.clone()),
                    1 => syms[0].clone(),
                    _ => {
                        return Err(value_err("x must be given for multivariate functions."));
                    }
                }
            }
        };
        let dep = if is_symbol(&x) {
            self.has_free(e, &x)
        } else {
            let d = self.new_dummy(None, &[]);
            let r = self.series_xreplace1(e, &x, &d)?;
            self.has_free(&r, &d)
        };
        if !dep {
            return Ok(e.clone());
        }
        if dir != "+" && dir != "-" {
            return Err(value_err("Dir must be '+' or '-'"));
        }
        if n < 0 {
            return Err(value_err("Number of terms should be nonnegative"));
        }
        let ni = self.int_(n);
        let mut dir = dir.to_string();
        let mut cdir = cdir.clone();
        if zero(&cdir) != Some(true) {
            dir = if facts(&cdir).real() == Some(true) {
                if positive(&cdir) == Some(true) {
                    "+"
                } else {
                    "-"
                }
            } else if positive(&self.im_(&cdir)) == Some(true) {
                "+"
            } else {
                "-"
            }
            .to_string();
        } else if truthy(x0) && infinite(x0) == Some(true) {
            cdir = self.func_r(Func::Sign, vec![x0.clone()])?;
        } else if dir == "+" {
            cdir = self.one();
        } else {
            cdir = self.int(-1);
        }
        let _ = dir;
        cdir = self.div_r(&cdir, &self.func_r(Func::Abs, vec![cdir.clone()])?)?;

        if truthy(x0) && infinite(x0) == Some(true) {
            // Pair the cancelling exponentials before the reciprocal
            // substitution. Otherwise Mul._eval_nseries can drop the
            // e**(-x) factor as flat before it is multiplied by Ei(x).
            let scaled;
            let e = if matches!(x0.node(), Node::Special(Special::Infinity))
                && matches!(e.node(), Node::Mul(_))
            {
                let decay = self.func_r(Func::Exp, vec![self.neg_(&x)])?;
                let ei = self.func_r(Func::Ei, vec![x.clone()])?;
                if e.args().contains(&ei) && e.args().contains(&decay) {
                    let mut args: Vec<_> = e
                        .args()
                        .iter()
                        .filter(|a| **a != ei && **a != decay)
                        .cloned()
                        .collect();
                    args.push(self.func_r(Func::Eis, vec![x.clone()])?);
                    scaled = self.mul_r(args)?;
                    &scaled
                } else {
                    e
                }
            } else {
                e
            };
            let scaled = scale_bessel_i(self, e, &x, x0)?;
            let e = &scaled;
            let inv = self.div_r(&cdir, &x)?;
            let r = self.subs1(e, &x, &inv).and_then(|s| {
                self.asymptotic_series(&s, Some(&x), &self.zero(), n, "+", None, &self.one())
            });
            return match r {
                Ok(s) => self.subs1(&s, &x, &inv),
                Err(Error::Pole(_)) => {
                    let cx = self.mul_r(vec![cdir.clone(), x.clone()])?;
                    let s = self.asymptotic_aseries(&self.subs1(e, &x, &cx)?, &x, n, 0, false)?;
                    self.subs1(&s, &x, &cx)
                }
                Err(err) => Err(err),
            };
        }
        if let Some(near) = super::hidden_zeros::centered(self, e, &x, x0)? {
            let s = self.asymptotic_series(&near, Some(&x), &self.zero(), n, "+", logx, &cdir)?;
            return self.subs_map(&s, &[(x.clone(), self.sub_r(&x, x0)?)]);
        }
        if truthy(x0) || !cdir.is_one() {
            let to = self.add_r(vec![x0.clone(), self.mul_r(vec![cdir.clone(), x.clone()])?])?;
            let s = if let Node::Compound(Compound::Derivative, a) = e.node()
                && a[1..].iter().all(|vc| {
                    vc.args()[0] == x
                        || (is_symbol(&vc.args()[0]) && !self.has_free(&to, &vc.args()[0]))
                }) {
                // Change the differentiation coordinate as well as the
                // argument: d/d(old x) = (1/cdir) d/d(new x). Substituting
                // into a held derivative instead creates a Subs node whose
                // body is subsequently expanded at the wrong center.
                let arg = self.subs_map(&a[0], &[(x.clone(), to)])?;
                let vars: Vec<_> = a[1..]
                    .iter()
                    .map(|vc| (vc.args()[0].clone(), vc.args()[1].clone()))
                    .collect();
                let count = self.add_r(
                    vars.iter()
                        .filter(|(v, _)| *v == x)
                        .map(|(_, k)| k.clone())
                        .collect(),
                )?;
                self.div_r(
                    &self.derivative(&arg, &vars, false)?,
                    &self.pow_r(&cdir, &count)?,
                )?
            } else {
                self.subs_map(e, &[(x.clone(), to)])?
            };
            let s =
                self.asymptotic_series(&s, Some(&x), &self.zero(), n, "+", logx, &self.one())?;
            let back = self.sub_r(&self.div_r(&x, &cdir)?, &self.div_r(x0, &cdir)?)?;
            return self.subs_map(&s, &[(x.clone(), back)]);
        }

        // From here on x0 = 0 and dir = '+'.
        if (positive(&x).is_none() && negative(&x).is_none()) || !is_symbol(&x) {
            let positive = [(crate::assume::Fact::Positive, true)];
            let xpos = super::auxiliary::auxiliary(self, Some("x"), &positive, &[e, &x]);
            let s = self.subs1(e, &x, &xpos)?;
            let rv = self.asymptotic_series(&s, Some(&xpos), x0, n, "+", logx, &cdir)?;
            return self.subs1(&rv, &xpos, &x);
        }

        let mut s1 = self.asymptotic_eval_nseries(e, &x, &ni, logx, &cdir)?;
        let mut o = self.get_o(&s1);
        if let Some(oo) = o.clone() {
            let ngot = self.asymptotic_getn(&oo)?.expect("an Order term");
            if !has(&ngot, &x) && self.sub_r(&ngot, &ni)?.as_number().is_none() && has_symbol(&ngot)
            {
                // `x**a*(1 + ...)`: no more terms reach a fixed power of `x`.
                return Ok(s1);
            }
            if self.py_gt(&ngot, &ni)? {
                if n != 0 {
                    // Expr.series uses Rational(n, ngot), not n/ngot.
                    // Symbolic/irrational orders fail at Rational's input
                    // conversion, while Float orders are made exact first.
                    let denominator = match ngot.as_number() {
                        Some(Number::Float(f)) => {
                            let (p, q) = bela_mp::mpf::to_rational(f.mpf()).map_err(Error::from)?;
                            self.rational(Integer::from_big(p), Integer::from_big(q))?
                        }
                        Some(_) => ngot.clone(),
                        None => return Err(type_err(format!("invalid input: {ngot}"))),
                    };
                    let r = self.div_r(&ni, &denominator)?;
                    let sub = self.subs1(&oo, &x, &self.pow_r(&x, &r)?)?;
                    s1 = self.add_r(vec![s1, sub])?;
                } else {
                    s1 = self.add_r(vec![s1, self.asymptotic_order_x(&self.one(), &x)?])?;
                }
            } else if self.py_lt(&ngot, &ni)? {
                let mut found = false;
                for more in 1..9 {
                    s1 = self.asymptotic_eval_nseries(e, &x, &self.int_(n + more), logx, &cdir)?;
                    let newn = self
                        .asymptotic_getn(&s1)?
                        .ok_or_else(|| type_err("unsupported operand type(s) for -: 'NoneType'"))?;
                    if newn != ngot {
                        // ndo = n + ceiling((n - ngot)*more/(newn - ngot))
                        let q = self.div_r(
                            &self.mul_r(vec![self.sub_r(&ni, &ngot)?, self.int_(more)])?,
                            &self.sub_r(&newn, &ngot)?,
                        )?;
                        let mut ndo = self.add_r(vec![ni.clone(), self.ceiling_(&q)?])?;
                        s1 = self.asymptotic_eval_nseries(e, &x, &ndo, logx, &cdir)?;
                        loop {
                            let g = self.asymptotic_getn(&s1)?.ok_or_else(|| {
                                type_err("'<' not supported between instances of 'NoneType'")
                            })?;
                            if !self.py_lt(&g, &ni)? {
                                break;
                            }
                            s1 = self.asymptotic_eval_nseries(e, &x, &ndo, logx, &cdir)?;
                            ndo = self.add_r(vec![ndo, self.one()])?;
                        }
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(value_err(format!(
                        "Could not calculate {n} terms for {}",
                        Excerpt(e)
                    )));
                }
                s1 = self.add_r(vec![
                    s1,
                    self.asymptotic_order_x(&self.pow_r(&x, &ni)?, &x)?,
                ])?;
            }
            o = self.get_o(&s1);
            s1 = self.remove_o(&s1);
        } else if has_order(&s1) {
            return Ok(s1);
        } else {
            let oo = self.asymptotic_order_x(&self.pow_r(&x, &ni)?, &x)?;
            let s1done = self.doit(&s1)?;
            match self.add_r(vec![s1done.clone(), oo.clone()]) {
                Ok(sum) => {
                    o = if self.remove_o(&sum) == s1done {
                        None
                    } else {
                        Some(oo)
                    };
                }
                // Whether the terms are in the `O` isn't known, or can't be
                // asked in a branch that is `zoo`: they stay.
                Err(err) if matches!(exc(&err), Exc::NotImpl | Exc::Type) => return Ok(s1),
                Err(err) => return Err(err),
            }
        }
        let o = o.unwrap_or_else(|| self.zero());
        let c = match self.collect(&s1, std::slice::from_ref(&x), true, Some(false)) {
            Ok(Ok(c)) => c,
            Ok(Err(_)) => unreachable!("evaluated collect"),
            Err(err) if exc(&err) == Exc::NotImpl => s1,
            Err(err) => return Err(err),
        };
        self.py_add(&c, &o)
    }
    fn asymptotic_eval_nseries_direct(
        &self,
        e: &Expr,
        x: &Expr,
        n: i64,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        self.asymptotic_eval_nseries(e, x, &self.int_(n), logx, cdir)
    }
    #[allow(clippy::too_many_arguments)]
    fn asymptotic_nseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        if let Some(x) = x {
            if !self.has_free(e, x) {
                return Ok(e.clone());
            }
        }
        match x {
            Some(x) if !truthy(x0) && dir == "+" => {
                let n = self.int_(n);
                if let Node::Func(Func::Piecewise, pairs) = e.node() {
                    // A direct nseries request expands the arms, not just
                    // the punctured germ. In particular the caller can still
                    // substitute the expansion point and select its arm.
                    return super::with_stack(|| {
                        let _depth = super::enter()?;
                        self.func_eval_nseries(e, Func::Piecewise, pairs, x, &n, logx, cdir)
                    });
                }
                self.asymptotic_eval_nseries(e, x, &n, logx, cdir)
            }
            _ => self.asymptotic_series(e, x, x0, n, dir, None, cdir),
        }
    }
    fn asymptotic_nser(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        if !self.has_free(e, x) {
            return Ok(e.clone());
        }
        self.asymptotic_eval_nseries(e, x, n, logx, cdir)
    }
    fn asymptotic_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        super::with_stack(|| self.eval_nseries_value(e, x, n, logx, cdir))
    }
}

/// Internal series evaluation, after the caller has ensured stack space.
pub(crate) trait AsymptoticNseriesContextInternal {
    fn eval_nseries_value(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// Min, Max, bounds and unevaluated Expr containers inherit the required
    /// cdir argument; elementary/Function overrides normally supply a default.
    fn eval_nseries_omitted_cdir(&self, e: &Expr, x: &Expr, n: &Expr, logx: Logx) -> Result<Expr>;
}

impl AsymptoticNseriesContextInternal for crate::Context {
    fn eval_nseries_value(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let _depth = super::enter()?;
        let _binder = super::local_minmax::BinderScope::enter(e);
        let local = self.localize_minmax(e, x, logx, cdir)?;
        if local != *e {
            // Function's constant Taylor series retains the requested order
            // even if rebuilding its now-constant argument evaluated it to
            // a Number (e.g. fibonacci(Max(1,x))). Min/Max themselves keep
            // their exact locally selected branch.
            if matches!(e.node(), Node::Func(f, _) if !matches!(f, Func::Min | Func::Max))
                && matches!(local.node(), Node::Number(_))
            {
                return self.add_r(vec![local, self.asymptotic_order_x(&self.pow_r(x, n)?, x)?]);
            }
            return match self.asymptotic_eval_nseries(&local, x, n, logx, cdir) {
                Ok(series) if arithmetic_with_off_center_switch(self, e, x, cdir) => {
                    // The arithmetic expansion is local, not an exact
                    // polynomial: a discarded arm can still apply elsewhere.
                    self.add_r(vec![
                        series,
                        self.asymptotic_order_x(&self.pow_r(x, n)?, x)?,
                    ])
                }
                // A proof-only local rewrite must not change an existing
                // diagnostic to name an intermediate rather than the input.
                Err(Error::Pole(message))
                    if message == format!("Cannot expand {local} around 0") =>
                {
                    Err(pole(format!("Cannot expand {} around 0", Excerpt(e))))
                }
                result => result,
            };
        }
        match e.node() {
            Node::Compound(Compound::Tuple | Compound::TupleArg, _) => {
                Err(crate::Error::Attribute(format!(
                    "'{}' object has no attribute '_eval_nseries'",
                    crate::order::class_name(e)
                )))
            }
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => Ok(e.clone()),
            Node::Add(_) => {
                let terms = sympy_args(e)
                    .iter()
                    .map(|t| self.asymptotic_nser(t, x, n, logx, cdir))
                    .collect::<Result<Vec<_>>>()?;
                self.add_r(terms)
            }
            Node::Mul(_) => self.mul_eval_nseries(e, x, n, logx, cdir),
            Node::Pow(_) => self.pow_eval_nseries(e, x, n, logx, cdir),
            Node::Func(f, args) => {
                if super::branch_cuts::series_is_elsewhere(self, e, x, cdir)? {
                    return Err(value_err("a series beside a branch cut"));
                }
                self.func_eval_nseries(e, *f, args, x, n, logx, cdir)
            }
            // Away from zero, a function's series comes from its derivatives,
            // which may be the class's own.
            Node::Apply(h, a)
                if h.base().is_some()
                    && h.def().is_some_and(|d| {
                        (0..a.len()).any(|i| d.fdiff(self, a, i).is_some())
                            || d.eval_derivative(e, x).is_some()
                    })
                    && !matches!(&a[..], [one] if self.series_xreplace1(one, x, &self.zero())?.is_zero()) =>
            {
                self.asymptotic_function_eval_nseries(e, x, n, logx)
            }
            // A subclass of a built-in function: its base's series.
            Node::Apply(h, a) if h.base().is_some() => {
                let b = self.as_base(e).expect("a subclass of a built-in function");
                let r = self.asymptotic_eval_nseries(&b, x, n, logx, cdir)?;
                Ok(self.rewrap_base_result(h, &r, a))
            }
            Node::Apply(..) => self.asymptotic_function_eval_nseries(e, x, n, logx),
            Node::Compound(Compound::Order, _) => Ok(e.clone()),
            Node::Compound(Compound::Derivative, a) => {
                // Derivative._eval_nseries
                let arg = self.asymptotic_nser(&a[0], x, n, logx, &self.zero())?;
                let o = self.get_o(&arg);
                let mut vars = vec![];
                let mut x_order = self.zero();
                for vc in &a[1..] {
                    let k = self
                        .to_int(&vc.args()[1])
                        .map_err(|_| type_err("Cannot give expansion for symbolic count."))?;
                    if vc.args()[0] == *x {
                        x_order = self.add_r(vec![x_order, vc.args()[1].clone()])?;
                    }
                    for _ in 0..k {
                        vars.push((vc.args()[0].clone(), self.one()));
                    }
                }
                let mut rv = vec![];
                for t in self.make_add_args(&self.remove_o(&arg)) {
                    rv.push(self.derivative(&t, &vars, false)?);
                }
                if let Some(o) = o {
                    // Each x derivative lowers the remainder's valuation once.
                    // Other independent variables do not lower its x order.
                    // A fixed o/x makes higher derivatives claim coefficients
                    // that were never computed from the original series.
                    rv.push(self.div_r(&o, &self.pow_r(x, &x_order)?)?);
                }
                self.add_r(rv)
            }
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                self.integral_eval_nseries(e, x, n, logx)
            }
            Node::Compound(Compound::Subs, a) => {
                // Subs._eval_nseries
                let (vars, pts) = (a[1].args(), a[2].args());
                let other = match pts.iter().position(|p| p == x) {
                    Some(i) => vars[i].clone(),
                    None => x.clone(),
                };
                let arg = self.asymptotic_nser(&a[0], &other, n, logx, &self.zero())?;
                let o = self.get_o(&arg);
                let mut terms = vec![];
                for t in self.make_add_args(&self.remove_o(&arg)) {
                    terms.push(self.subs_node(&t, vars, pts)?);
                }
                let mut rv = self.add_r(terms)?;
                if let Some(o) = o {
                    rv = self.add_r(vec![rv, self.subs1(&o, &other, x)?])?;
                }
                Ok(rv)
            }
            _ => Err(Error::NotImplemented(crate::error_text::filldedent(
                &format!(
                    "The _eval_nseries method should be added to {} to give terms up to O(x**n) at x=0 from the positive direction so it is available when nseries calls it.",
                    crate::build::logic::type_repr(e)
                ),
            ))),
        }
    }

    fn eval_nseries_omitted_cdir(&self, e: &Expr, x: &Expr, n: &Expr, logx: Logx) -> Result<Expr> {
        if crate::calculus::accumbounds::is_accum(e)
            || matches!(e.node(), Node::Func(Func::Min | Func::Max, _))
            || matches!(
                e.node(),
                Node::Compound(
                    Compound::Sum
                        | Compound::Product
                        | Compound::Limit
                        | Compound::UnevaluatedExpr
                        | Compound::Lambda,
                    _
                )
            )
        {
            return Err(type_err(
                "Expr._eval_nseries() missing 1 required positional argument: 'cdir'",
            ));
        }
        self.asymptotic_eval_nseries(e, x, n, logx, &self.zero())
    }
}
