use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

/// An unresolved, varying Min/Max may switch branches at the Taylor centre.
/// Its symbolic derivative at the tie uses Heaviside(0), not a punctured jet.
fn extremum_can_switch_at_zero(c: &Context, e: &Expr, x: &Expr) -> bool {
    bela_core::traverse::has_where(e, |e| {
        let Node::Func(Func::Min | Func::Max, arms) = e.node() else {
            return false;
        };
        arms.iter().enumerate().any(|(i, a)| {
            arms[i + 1..].iter().any(|b| {
                c.sub_r(a, b).map_or(true, |gap| {
                    c.has_free(&gap, x)
                        && c.subs1(&gap, x, &c.zero())
                            .map_or(true, |at_zero| zero(&at_zero) != Some(false))
                })
            })
        })
    })
}

/// Whether a Taylor coefficient has a term that is infinite, as in
/// `zoo + lowergamma(0, 1)`: the point is singular, not a Taylor centre. An
/// infinity in several factors, `zoo*q/(1 + zoo*q**2)`, decides nothing.
fn has_infinite_part(c: &Context, e: &Expr) -> bool {
    let contains_infinity = |factor: &Expr| {
        [
            Special::Infinity,
            Special::NegativeInfinity,
            Special::ComplexInfinity,
        ]
        .iter()
        .any(|s| has_special(factor, *s))
    };
    c.make_add_args(e).iter().any(|term| {
        let factors = c.make_mul_args(term);
        factors.iter().any(|f| infinite(f) == Some(true))
            && factors.iter().filter(|f| contains_infinity(f)).count() <= 1
    })
}

/// Whether `e` has a root, such as `x**(3/2)`, of something that is 0 or
/// singular at `x = 0`. Its series there may have fractional powers.
fn has_root_at_zero(c: &Context, e: &Expr, x: &Expr) -> bool {
    bela_core::traverse::has_where(e, |p| {
        let Node::Pow([base, exponent]) = p.node() else {
            return false;
        };
        exponent
            .as_number()
            .is_some_and(|q| !matches!(q, Number::Integer(_)))
            && c.has_free(base, x)
            && c.subs1(base, x, &c.zero()).map_or(true, |at_zero| {
                // A symbol stands for a generic value: `sqrt(a + x)` is regular.
                has_illegal(&at_zero)
                    || match zero(&at_zero) {
                        Some(is_zero) => is_zero,
                        None => c.free_symbols(&at_zero).is_empty(),
                    }
            })
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesFunctionsContext {
    fn asymptotic_function_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr>;
}

impl AsymptoticNseriesFunctionsContext for crate::Context {
    fn asymptotic_function_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        self.function_eval_nseries_direction(e, x, n, logx, &self.zero())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesFunctionsContextInternal {
    /// `Function._eval_nseries`.
    /// Ordinary numeric arithmetic, excluding polar/opaque coefficients.
    /// The polynomial predicate separately checks the expansion variable's
    /// exponents. These jets admit exact real/imaginary projection.
    fn numeric_arithmetic_jet(e: &Expr, x: &Expr) -> bool;
    /// At a regular outer point an argument's polynomial n-jet determines
    /// the composition's n-jet. This removes artificial poles in closed-form
    /// derivatives of removable inner singularities, without evaluating a
    /// recursive derivative limit. Unknown/nonpolynomial proofs use the usual
    /// algorithm instead. Merely pointwise parameter jets are not uniform
    /// under integration or summation.
    fn regular_argument_jet(
        &self,
        e: &Expr,
        at: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    fn function_eval_nseries_direction(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// The series of a function with value `at_zero` at `x = 0` if the series
    /// of its argument has fractional powers: a Taylor series in the argument,
    /// as derivatives in `x` don't show such powers. `None` where the argument
    /// has integer powers only, or where more than one argument has `x`.
    fn fractional_argument_series(
        &self,
        e: &Expr,
        at_zero: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
}

impl AsymptoticNseriesFunctionsContextInternal for crate::Context {
    fn numeric_arithmetic_jet(e: &Expr, x: &Expr) -> bool {
        if e == x {
            return true;
        }
        match e.node() {
            Node::Number(_) => finite(e) == Some(true),
            Node::Special(Special::ImaginaryUnit) => true,
            Node::Add(args) | Node::Mul(args) => {
                args.iter().all(|a| Self::numeric_arithmetic_jet(a, x))
            }
            Node::Pow([b, p]) => {
                Self::numeric_arithmetic_jet(b, x) && Self::numeric_arithmetic_jet(p, x)
            }
            _ => false,
        }
    }
    fn regular_argument_jet(
        &self,
        e: &Expr,
        at: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        let Node::Func(f, args) = e.node() else {
            return Ok(None);
        };
        let projection = matches!(f, Func::Re | Func::Im);
        if args.len() != 1
            || positive(n) != Some(true)
            || (!projection
                && (self.is_singular(*f, at)? != Some(false)
                    || self.asymptotic_is_meromorphic(&args[0], x, &self.zero())? != Some(true)))
            || self.is_polynomial(&args[0], x)
            || (super::super::local_minmax::bound_scope_active()
                && self.free_symbols_sorted(&args[0]).iter().any(|s| s != x))
        {
            return Ok(None);
        }
        let (variable, argument, direction) = if projection {
            let direction = if cdir.is_zero() {
                self.one()
            } else {
                cdir.clone()
            };
            if finite(&direction) != Some(true)
                || zero(&direction) != Some(false)
                || !Self::numeric_arithmetic_jet(&direction, x)
                || self.has_free(&direction, x)
            {
                return Ok(None);
            }
            // The API's ray, not a new assumption on the caller's x.
            // Substituting FIRST also handles nonholomorphic inner arguments
            // (e.g. Abs(x)) correctly on a complex ray.
            let radius = self.new_dummy(None, &[(crate::assume::Fact::Positive, true)]);
            let path = self.mul_r(vec![direction.clone(), radius.clone()])?;
            let argument = self.subs1(&args[0], x, &path)?;
            (radius, argument, Some(direction))
        } else {
            (x.clone(), args[0].clone(), None)
        };
        let Ok(argument) =
            self.asymptotic_eval_nseries(&argument, &variable, n, logx, &self.zero())
        else {
            return Ok(None);
        };
        let jet = self.remove_o(&argument);
        if has_illegal(&jet) || !self.is_polynomial(&jet, &variable) {
            return Ok(None);
        }
        if projection && !Self::numeric_arithmetic_jet(&jet, &variable) {
            return Ok(None);
        }
        let composed = self.rebuild_r(e, vec![jet])?;
        let result = if let Some(direction) = direction {
            // Re/Im are bounded real-linear maps. Project coefficients along
            // x=direction*radius; |Re(R)|, |Im(R)| <= |R| preserves the error.
            // Never treat an arbitrary complex x as globally real.
            let result = self.subs1(&composed, &variable, &self.div_r(x, &direction)?)?;
            self.expand_r(&result)?
        } else {
            self.asymptotic_eval_nseries(&composed, x, n, logx, &self.zero())?
        };
        Ok(Some(self.add_r(vec![
            result,
            self.asymptotic_order_x(&self.pow_r(x, n)?, x)?,
        ])?))
    }
    fn fractional_argument_series(
        &self,
        e: &Expr,
        at_zero: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        // These have no Taylor series in a complex argument.
        if matches!(
            e.node(),
            Node::Func(
                Func::Re
                    | Func::Im
                    | Func::Abs
                    | Func::Arg
                    | Func::Sign
                    | Func::Conjugate
                    | Func::Min
                    | Func::Max
                    | Func::Piecewise
                    | Func::Floor
                    | Func::Ceiling
                    | Func::Heaviside,
                _
            )
        ) {
            return Ok(None);
        }
        let args = sympy_args(e);
        let mut varying = args.iter().enumerate().filter(|(_, a)| self.has_free(a, x));
        let (Some((place, arg)), None) = (varying.next(), varying.next()) else {
            return Ok(None);
        };
        if matches!(arg.node(), Node::Compound(Compound::TupleArg, _))
            || positive(n) != Some(true)
            || !has_root_at_zero(self, arg, x)
        {
            return Ok(None);
        }
        let center = self.series_arg_limit(arg, x, &self.zero(), "+")?;
        let inner = self.asymptotic_eval_nseries(arg, x, n, logx, &self.zero())?;
        let inner_order = self.get_o(&inner);
        // All other terms tend to 0 (see `exponent`), so those without `x`
        // are the value `center`.
        let shift = self.expand_r(&self.remove_o(&inner))?;
        let shift: Vec<Expr> = self
            .make_add_args(&shift)
            .iter()
            .filter(|t| has(t, x) || logx.is_some_and(|lx| has(t, lx)))
            .cloned()
            .collect();
        let shift = self.add_r(shift)?;
        if self.is_polynomial(&shift, x) {
            return Ok(None);
        }
        let order = self.asymptotic_order_x(&self.pow_r(x, n)?, x)?;
        let leading = self.asymptotic_lterm(&shift, x, logx, &self.zero())?;
        let exponent = self
            .asymptotic_getn(&self.asymptotic_order_x(&leading, x)?)?
            .filter(|p| positive(p) == Some(true))
            .ok_or_else(|| not_impl("series cannot certify the order of an argument"))?;
        let count = self.ceiling_(&self.div_r(n, &exponent)?)?;
        let mut count = self.to_int(&count)?;
        if has_func(&shift, Func::Log) || logx.is_some_and(|lx| has(&shift, lx)) {
            // `x**n*log(x)` is larger than `x**n`.
            count = count
                .checked_add(1)
                .ok_or_else(|| not_impl("too many terms"))?;
        }
        let xi = self.uniquely_named_symbol("xi", e);
        let mut outer = args.clone();
        outer[place] = xi.clone();
        let mut derivative = self.rebuild_r(e, outer)?;
        let mut series = at_zero.clone();
        let mut power = self.one();
        let mut factorial = self.one();
        for i in 1..count {
            factorial = self.mul_r(vec![factorial, self.int_(i)])?;
            derivative = self.diff1(&derivative, &xi)?;
            let mut value = self.subs1(&derivative, &xi, &center)?;
            if is_nan(&value) {
                value = self.asymptotic_limit(&derivative, &xi, &center, "+")?;
            }
            if is_nan(&value) || has_infinite_part(self, &value) {
                return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
            }
            power = self.expand_r(&self.mul_r(vec![power, shift.clone()])?)?;
            power = self.remove_o(&self.add_r(vec![power, order.clone()])?);
            if power.is_zero() {
                break;
            }
            let term = self.mul_r(vec![self.div_r(&value, &factorial)?, power.clone()])?;
            series = self.py_add(&series, &self.expand_r(&term)?)?;
        }
        if let Some(inner_order) = inner_order {
            series = self.py_add(&series, &inner_order)?;
        }
        Ok(Some(self.py_add(&series, &order)?))
    }
    fn function_eval_nseries_direction(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let args = sympy_args(e);
        let one = self.one();
        let side = if cdir.is_zero() { &one } else { cdir };
        for t in &args {
            // The value at the point itself is that of another branch in
            // `cos(Piecewise((1, x > 0), (0, True)))`.
            if matches!(t.node(), Node::Func(Func::Piecewise, _))
                && self.free_symbols(t).iter().all(|s| s == x)
                && let Some(branch) = self.piecewise_branch_for_dominance(t, x, side)
                && self.subs1(&branch, x, &self.zero())? != self.subs1(t, x, &self.zero())?
            {
                let e = self.xreplace1(e, t, &branch);
                return self.asymptotic_eval_nseries(&e, x, n, logx, cdir);
            }
        }
        let args0 = args
            .iter()
            .map(|t| {
                // The standalone limit can now select ordered Piecewise
                // germs. Do not let that extension bypass Function's
                // reference diagnostic for multivariate ordered boundaries.
                if let Node::Func(Func::Piecewise, pairs) = t.node()
                    && pairs.iter().any(|pair| {
                        let condition = &pair.args()[1];
                        matches!(
                            condition.node(),
                            Node::Compound(
                                Compound::StrictLessThan
                                    | Compound::LessThan
                                    | Compound::StrictGreaterThan
                                    | Compound::GreaterThan,
                                _
                            )
                        ) && self.free_symbols_sorted(condition).len() > 1
                    })
                    && self
                        .piecewise_branch_for_dominance(t, x, &self.one())
                        .is_some()
                {
                    self.asymptotic_is_meromorphic(t, x, &self.zero())?;
                }
                self.series_arg_limit(t, x, &self.zero(), "+")
            })
            .collect::<Result<Vec<_>>>()?;
        if matches!(e.node(), Node::Func(Func::Lowergamma, _))
            && let [order, endpoint] = args.as_slice()
            && has(order, x)
            && let Some(pole) = gamma_pole(&args0[0])
            && !has(endpoint, x)
            && zero(endpoint) != Some(true)
            && finite(endpoint) != Some(false)
        {
            // Gamma(a) = Gamma(a+n+1)/(a*(a+1)*...*(a+n)), while the upper
            // incomplete gamma at a fixed nonzero endpoint is entire in a.
            // Expose the single pole to the Laurent-series multiplication.
            let shifted = self.add_r(vec![self.int_(pole + 1), order.clone()])?;
            let regular = self.func(Func::Gamma, &[shifted])?;
            let upper = self.func(Func::Uppergamma, &args)?;
            let factors = (0..=pole)
                .map(|j| self.add_r(vec![order.clone(), self.int_(j)]))
                .collect::<Result<Vec<_>>>()?;
            let laurent = self.sub_r(&self.div_r(&regular, &self.mul_r(factors)?)?, &upper)?;
            return self.asymptotic_eval_nseries(&laurent, x, n, logx, cdir);
        }
        if args0.iter().any(|t| finite(t) == Some(false)) {
            let a = args
                .iter()
                .map(|t| self.asymptotic_lterm(t, x, logx, &self.zero()))
                .collect::<Result<Vec<_>>>()?;
            let a0 = a
                .iter()
                .map(|t| self.series_arg_limit(t, x, &self.zero(), "+"))
                .collect::<Result<Vec<_>>>()?;
            if a0.iter().any(has_illegal) {
                return self.eval_aseries(e, n, &args0, x, logx);
            }
            if args
                .iter()
                .any(|t| matches!(t.node(), Node::Compound(Compound::TupleArg, _)))
            {
                // A parameter list has no series of its own.
                return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
            }
            let a = args
                .iter()
                .map(|t| self.asymptotic_eval_nseries(t, x, n, logx, &self.zero()))
                .collect::<Result<Vec<_>>>()?;
            let mut q = vec![];
            let mut v: Option<Expr> = None;
            let mut zlast: Option<Expr> = None;
            for (ai, r) in a0.iter().zip(&a) {
                let zi = self.sub_r(r, ai)?;
                let pi = self.new_dummy(None, &[]);
                if has(&zi, x) {
                    if v.is_some() {
                        return Err(not_impl(""));
                    }
                    q.push(self.add_r(vec![ai.clone(), pi.clone()])?);
                    v = Some(pi);
                } else {
                    q.push(ai.clone());
                }
                zlast = Some(zi);
            }
            let e1 = self.rebuild_r(e, q)?;
            let Some(v) = v else { return Ok(e1) };
            let zi = zlast.expect("an argument");
            let s = self.asymptotic_eval_nseries(&e1, &v, n, logx, &self.zero())?;
            let o = self.get_o(&s);
            let s = self.remove_o(&s);
            let s = self.expand_r(&self.subs1(&s, &v, &zi)?)?;
            let o = o.ok_or_else(|| not_impl("no Order term"))?;
            let oe = self.subs1(order_expr(&o)?, &v, &zi)?;
            return self.add_r(vec![s, self.asymptotic_order_x(&oe, x)?]);
        }
        let nargs_multi = match e.node() {
            Node::Apply(h, _) => match h.nargs() {
                None => true,
                Some(ns) => ns.iter().any(|&c| c > 1) || (ns == [1] && truthy(&args0[0])),
            },
            // exp_polar inherits ExpBase's unrestricted nargs (Naturals0),
            // despite its usual unary representation. Its Taylor expansion
            // uses the general algorithm even when the argument tends to 0.
            Node::Func(f, _) => {
                *f == Func::ExpPolar || f.max_arity() > 1 || f.arity() != 1 || truthy(&args0[0])
            }
            _ => false,
        };
        if nargs_multi {
            let mut ex = e.clone();
            let e1 = self.expand_r(&ex)?;
            if ex == e1 {
                if args.len() == 1 {
                    ex = self.rebuild_r(&ex, vec![self.cancel_(&args[0])?])?;
                }
                let term = self.subs1(&ex, x, &self.zero())?;
                if has_infinite_part(self, &term) || is_nan(&term) {
                    return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
                }
                let regular_point = finite(&term) == Some(true);
                if regular_point
                    && matches!(e.node(), Node::Func(Func::Re | Func::Im, _))
                    && let Some(jet) = self.regular_argument_jet(e, &args0[0], x, n, logx, cdir)?
                {
                    return Ok(jet);
                }
                // Nothing is known of `besselj(0, 1)` here. An infinite value or
                // derivative is an error there.
                if finite(&term) != Some(false)
                    && let Some(series) = self.fractional_argument_series(&ex, &term, x, n, logx)?
                {
                    return Ok(series);
                }
                let order = self.to_int(n)?;
                if order > 1 && extremum_can_switch_at_zero(self, &ex, x) {
                    // Proven local branches were already substituted. Do not
                    // turn an unresolved extremum into a spurious half slope.
                    return Err(type_err(
                        "Expr._eval_nseries() missing 1 required positional argument: 'cdir'",
                    ));
                }
                let mut series = term;
                let mut fact = self.one();
                let xi = self.uniquely_named_symbol("xi", e);
                let mut ee = self.subs1(&ex, x, &xi)?;
                for i in 1..order {
                    fact = self.mul_r(vec![fact, self.int_(i)])?;
                    ee = self.diff1(&ee, &xi)?;
                    let mut subs = self.subs1(&ee, &xi, &self.zero())?;
                    if is_nan(&subs) {
                        if regular_point
                            && let Some(jet) =
                                self.regular_argument_jet(e, &args0[0], x, n, logx, cdir)?
                        {
                            return Ok(jet);
                        }
                        subs = self.asymptotic_limit(&ee, &xi, &self.zero(), "+")?;
                    }
                    if has_infinite_part(self, &subs) {
                        return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
                    }
                    // subs*x**i/fact and series += term use the operand's
                    // arithmetic (notably AccumBounds), not bare constructors.
                    let term = self.py_mul(&subs, &self.pow_r(x, &self.int_(i))?)?;
                    let term = self.py_div(&term, &fact)?;
                    let term = self.expand_r(&term)?;
                    if has_infinite_part(self, &term) {
                        return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
                    }
                    series = self.py_add(&series, &term)?;
                }
                return self.py_add(&series, &self.asymptotic_order_x(&self.pow_r(x, n)?, x)?);
            }
            // The callers of these look after the side of the branch cut. Asked
            // for the series of `e1` as a whole, they would do it twice.
            if let (Node::Func(f, _), Node::Func(expanded, _)) = (e.node(), e1.node())
                && f == expanded
                && matches!(
                    f,
                    Func::Asin
                        | Func::Acos
                        | Func::Atan
                        | Func::Acot
                        | Func::Asec
                        | Func::Acsc
                        | Func::Asinh
                        | Func::Acosh
                        | Func::Atanh
                        | Func::Acoth
                        | Func::Asech
                        | Func::Acsch
                )
            {
                return self.function_eval_nseries_direction(&e1, x, n, logx, cdir);
            }
            return self.asymptotic_nser(&e1, x, n, logx, &self.zero());
        }
        let arg = &args[0];
        let mut l = vec![];
        let mut g: Option<Expr> = None;
        let mut nterms = self.add_r(vec![n.clone(), self.int(2)])?;
        let cf = self
            .asymptotic_getn(&self.asymptotic_order_x(&self.asymptotic_lt0(arg, x)?, x)?)?
            .unwrap_or_else(|| self.zero());
        if !cf.is_zero() {
            let quotient = self.div_r(n, &cf)?;
            // The Taylor loop needs a concrete term count. A symbolic
            // ceiling is not a count, and guessing can drop a needed term.
            if !matches!(
                quotient.node(),
                Node::Number(_)
                    | Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
            ) {
                return Err(not_impl(
                    "series cannot certify a numeric Taylor term count",
                ));
            }
            nterms = self.number_floor(&quotient, true)?;
        }
        let mut count = self.to_int(&nterms)?;
        // The first term is `1/arg`, larger than any `O(x**n)`.
        if matches!(
            e.node(),
            Node::Func(Func::Cot | Func::Csc | Func::Coth | Func::Csch, _)
        ) {
            count = count.max(1);
        }
        for i in 0..count {
            let t = match e.node() {
                Node::Func(f, _) => self.taylor_term(*f, i, arg, g.as_ref())?,
                // an undefined or user-defined function: Function.taylor_term
                _ => self.generic_taylor_term(e, i, arg)?,
            };
            let t = self.asymptotic_nser(&t, x, n, logx, &self.zero())?;
            l.push(t.clone());
            g = Some(t);
        }
        self.add_r(vec![
            self.add_r(l)?,
            self.asymptotic_order_x(&self.pow_r(x, n)?, x)?,
        ])
    }
}
