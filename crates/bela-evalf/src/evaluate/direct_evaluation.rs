use super::*;

impl Evaluator<'_> {
    // -- _eval_evalf ------------------------------------------------------------

    /// `x._evalf(prec)`.
    fn evalf_or_self(self, x: &Expr, prec: i64) -> Expr {
        self.eval_evalf(x, prec).unwrap_or_else(|| x.clone())
    }

    pub(super) fn eval_evalf_uncached(self, x: &Expr, prec: i64) -> Option<Expr> {
        match x.node() {
            Node::Compound(kernel::Compound::Ext(h), _)
                if h.has(kernel::ext::flags::EVALF)
                    && let Some(r) = kernel::ext::family(h.family).evalf(self.0, x, prec) =>
            {
                r
            }
            Node::Special(Special::TribonacciConstant) => self.tribonacci_evalf(prec),
            Node::Number(_) | Node::Special(_) => self.direct_numeric_atom(x, prec).flatten(),
            Node::Add(_) => Some(self.assoc_eval_evalf(x, prec)),
            Node::Mul(_) => Some(self.mul_eval_evalf(x, prec)),
            Node::Pow([_, e]) => self.pow_eval_evalf(x, e, prec),
            // `AssocOp._eval_evalf` of `Max` and `Min` (`LatticeOp`s): each
            // argument evaluated where it can be.
            Node::Func(Func::Min | Func::Max, args) => {
                let a = args
                    .iter()
                    .map(|a| self.eval_evalf(a, prec).unwrap_or_else(|| a.clone()))
                    .collect();
                Some(self.rebuild_or_defer(x.node(), a))
            }
            Node::Func(f, args) => self.function_eval_evalf(*f, args, prec),
            // `Relational._eval_evalf`: the sides, re-evaluated.
            Node::Compound(k, args) if k.is_relational() => {
                let a = args.iter().map(|a| self.evalf_or_self(a, prec)).collect();
                Some(self.rebuild_or_defer(x.node(), a))
            }
            Node::Compound(
                kernel::expr::Compound::CRootOf | kernel::expr::Compound::RootSum,
                _,
            ) => kernel::ext::polys::polys().evalf(self.0, x, prec),
            // A user class's `_eval_evalf`.
            Node::Opaque(c, _) if c.has(kernel::opaque::hooks::EVALF) => {
                let p = u32::try_from(prec).ok()?;
                c.def().evalf(x, p).filter(|r| self.owns(r))
            }
            // `Number._eval_evalf`: `Float._new(self._as_mpf_val(prec), prec)`.
            Node::Opaque(c, _) if c.is_number_class() => {
                let m = kernel::build::evalf::foreign_mpf(x, prec);
                Some(Coeff::from_mpf(m, prec).expr(self.0))
            }
            Node::Opaque(c, _) if c.def().assoc_is_mul().is_some() => {
                let native = kernel::opaque::native_assoc(x)?;
                let result = self.eval_evalf(&native, prec)?;
                if matches!(result.node(), Node::Add(_)) && c.def().assoc_is_mul() == Some(false)
                    || matches!(result.node(), Node::Mul(_)) && c.def().assoc_is_mul() == Some(true)
                {
                    Some(self.opaque_rebuild(c, sympy_args(&result)))
                } else {
                    Some(result)
                }
            }
            // A user function's `_eval_evalf` (or `_imp_`).
            Node::Apply(h, _) if h.def().is_some() => {
                let p = u32::try_from(prec).ok()?;
                h.def()?.evalf(x, p).filter(|r| self.owns(r))
            }
            // A user subclass of `Symbol` with its own `_eval_evalf`.
            Node::Symbol(s)
                if s.subclass()
                    .is_some_and(|c| c.has(kernel::opaque::hooks::EVALF)) =>
            {
                let p = u32::try_from(prec).ok()?;
                let c = s.subclass()?;
                c.def().evalf(x, p).filter(|r| self.owns(r))
            }
            _ => None,
        }
    }

    /// `AssocOp._eval_evalf`.
    fn assoc_eval_evalf(self, x: &Expr, prec: i64) -> Expr {
        let is_add = matches!(x.node(), Node::Add(_));
        let build = |args: Vec<Expr>| {
            if is_add {
                self.add_(args.iter().map(|a| self.summand(a, prec)).collect())
            } else {
                self.mul_(args)
            }
        };
        let args = sympy_args(x);
        let (dep, indep): (Vec<Expr>, Vec<Expr>) = args.iter().cloned().partition(has_symbolic);
        let identity = if is_add { self.zero() } else { self.one() };
        let xi = build(indep);
        let tail_is_assoc = dep.len() > 1
            || dep
                .first()
                .is_some_and(|d| matches!(d.node(), Node::Add(_) | Node::Mul(_)));
        if !(dep.is_empty() || (xi == identity && tail_is_assoc)) {
            let xi = if xi == identity {
                identity
            } else {
                self.evalf_or_self(&xi, prec)
            };
            // `as_independent` rebuilds the dependent tail before
            // `self.func.make_args(tail)` walks it. In an unevaluated
            // product such as I*(-n), the tail is -n, whose factors are
            // -1 and n: evaluating the former must retain Float(-1).
            let tail = if is_add {
                self.unevaluated_add(dep)
            } else {
                self.unevaluated_mul(dep)
            };
            let tail_args = if matches!(
                (is_add, tail.node()),
                (true, Node::Add(_)) | (false, Node::Mul(_))
            ) {
                sympy_args(&tail)
            } else {
                vec![tail]
            };
            let mut out = vec![xi];
            out.extend(tail_args.iter().map(|a| self.evalf_or_self(a, prec)));
            return build(out);
        }
        build(args.iter().map(|a| self.evalf_or_self(a, prec)).collect())
    }

    /// A term of a sum with its polar factors as ordinary numbers: polar numbers
    /// have a product, but no sum.
    fn summand(self, term: &Expr, prec: i64) -> Expr {
        let ordinary = |e: &Expr| match e.node() {
            Node::Func(Func::ExpPolar, angle) if is_number(&angle[0]) => {
                let value = self.func_(Func::Exp, angle.to_vec());
                Some(self.evalf_or_self(&value, prec))
            }
            _ => None,
        };
        match term.node() {
            Node::Mul(factors) if factors.iter().any(|e| ordinary(e).is_some()) => self.mul_(
                factors
                    .iter()
                    .map(|e| ordinary(e).unwrap_or_else(|| e.clone()))
                    .collect(),
            ),
            _ => ordinary(term).unwrap_or_else(|| term.clone()),
        }
    }

    /// `Mul._eval_evalf`.
    fn mul_eval_evalf(self, x: &Expr, prec: i64) -> Expr {
        let (c, m) = self.as_coeff_mul(x);
        let rv = if c.as_number().is_some_and(Number::is_minus_one) {
            if matches!(m.node(), Node::Mul(_)) {
                self.neg_(&self.assoc_eval_evalf(&m, prec))
            } else {
                self.neg_(&self.evalf_or_self(&m, prec))
            }
        } else {
            self.assoc_eval_evalf(x, prec)
        };
        if is_number(&rv) {
            self.expand_(&rv)
        } else {
            rv
        }
    }

    /// `Pow._eval_evalf`.
    fn pow_eval_evalf(self, x: &Expr, e0: &Expr, prec: i64) -> Option<Expr> {
        let (base, exp) = self.as_base_exp(x);
        if matches!(base.node(), Node::Special(Special::E)) {
            return self.function_eval_evalf(Func::Exp, std::slice::from_ref(e0), prec);
        }
        let base = self.evalf_or_self(&base, prec);
        let mut exp = exp;
        if !matches!(exp.as_number(), Some(Number::Integer(_))) {
            exp = self.evalf_or_self(&exp, prec);
        }
        if facts(&exp).negative() == Some(true)
            && is_number(&base)
            && facts(&base).extended_real() == Some(false)
        {
            let conj = self.conjugate_(&base);
            let den = self.mul_(vec![base.clone(), conj.clone()]);
            let den = self.evalf_or_self(&den, prec);
            let nb = self.div_(&conj, &den);
            let ne = self.neg_(&exp);
            let p = self.pow_(&nb, &ne);
            return Some(self.expand_(&p));
        }
        Some(self.pow_(&base, &exp))
    }

    /// `Function._eval_evalf`: the mpmath function, with the arguments
    /// converted at five extra bits. A value that went past the range of
    /// an `Mpf` on the way (`airyai(2**64 + 1)` underflowing to 0) is no
    /// value; result exponents are unbounded.
    /// Function._eval_evalf catches ValueError while converting arguments,
    /// but not errors from the subsequent mpmath function call.
    pub fn function_mpmath_args(self, xs: &[Expr], prec: i64) -> Option<Vec<MpNum>> {
        let previous = kernel::build::take_deferred_error();
        // A value computed while measuring, without error, is the one this
        // conversion computes, also without error.
        let args = xs
            .iter()
            .map(|x| {
                super::function_accuracy::measured_argument(x, prec)
                    .or_else(|| self.to_mpmath(x, prec, true))
            })
            .collect();
        let failure = kernel::build::take_deferred_error();
        let failed = failure.is_some();
        if let Some(error) = previous {
            kernel::build::defer_error(error);
        }
        if let Some(error) = failure {
            if !matches!(error, kernel::Error::InvalidArgument(_)) {
                kernel::build::defer_error(error);
            }
        }
        if failed { None } else { args }
    }

    fn function_eval_evalf(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        // `log2`, `logaddexp`, ...: `self.rewrite(...).evalf(prec)`, the
        // binary precision taken as digits as SymPy passes it.
        if f.is_codegen_fn()
            && let Some(rw) =
                kernel::ext::codegen_functions::rules().rewrite_for_evalf(self.0, f, args)
        {
            return self.evalf(&rw, prec, &EvalfOptions::default()).ok();
        }
        if f == Func::Piecewise {
            return self.function_eval_evalf_in_range(f, args, prec);
        }
        self.measured_function_evalf(f, args, prec)
    }

    /// The function at arguments that aren't rounded, or whose rounding the
    /// caller measures, with guard bits for cancellation inside it.
    pub(super) fn conditioned_function_evalf(
        self,
        f: Func,
        args: &[Expr],
        prec: i64,
    ) -> Option<Expr> {
        let extra = self.conditioning_guard_bits(f, args);
        if extra == 0 {
            return self.function_eval_evalf_in_range(f, args, prec);
        }
        let work = prec.checked_add(extra)?;
        let value = self.function_eval_evalf_in_range(f, args, work)?;
        let Some((re, im)) = self.numeric_real_imag(&value) else {
            return Some(value);
        };
        let round = |part: &Expr| {
            let n = part.as_number()?;
            Some(mp::mpf_pos(&n.to_mpf(work), prec, RND))
        };
        Some(self.mpmath_expr(MpNum::C((round(&re)?, round(&im)?)), prec))
    }

    /// Fixed libmp guard bits do not cover conversion near a pole or
    /// cancellation in a small component. Estimate the loss before converting
    /// the original argument at working precision (not its rounded copy).
    pub(super) fn conditioning_guard_bits(self, f: Func, args: &[Expr]) -> i64 {
        use Func as F;
        let arg = match f {
            F::Hyper | F::Polygamma | F::Polylog | F::EllipticPi | F::EllipticK | F::EllipticE => {
                args.last()
            }
            // Branch points and singular points away from zero.
            F::Acosh
            | F::Asec
            | F::Asech
            | F::Atanh
            | F::Acoth
            | F::Asin
            | F::Acos
            | F::Acsc
            | F::LogIntegral
            | F::Erfinv
            | F::Erfcinv => args.first(),
            F::Atan
            | F::Acot
            | F::Asinh
            | F::Acsch
            | F::Gamma
            | F::LogGamma
            | F::Zeta
            | F::LambertW
            | F::Erf
            | F::Erfc
            | F::Erfi
            | F::Airyai
            | F::Airybi
            | F::Lerchphi => args.first(),
            _ => None,
        };
        let Some(arg) = arg.filter(|arg| is_number(arg)) else {
            return 0;
        };
        // A separate, bounded probe resolves distances up to ~110 digits.
        // It must not replace errors from the ordinary evaluation path.
        const PROBE: i64 = 384;
        let previous = kernel::build::take_deferred_error();
        let point = self.to_mpmath(arg, PROBE, true);
        let _ = kernel::build::take_deferred_error();
        if let Some(error) = previous {
            kernel::build::defer_error(error);
        }
        let Some(point) = point else { return 0 };
        let (re, im) = match point {
            MpNum::R(re) => (re, Mpf::zero()),
            MpNum::C((re, im)) => (re, im),
        };
        if is_inf_nan(&re) || is_inf_nan(&im) {
            return 0;
        }
        let size = |x: &Mpf| accuracy_bound(&fastlog(Some(x)));
        let re_size = size(&re);
        let mut loss = 0;
        if im != Mpf::zero() {
            let gap = re_size.max(0) - size(&im);
            if gap >= 12 {
                loss = gap;
            }
            if f == F::Atan && re_size >= 5 {
                loss = loss.max(2 * re_size - size(&im));
            }
            if f == F::Zeta && re_size >= 5 && re.sign == 0 {
                // The first imaginary contribution is from 2^-s, not 1.
                loss = loss.max(mp::to_float(&re, FAST).min(1024.0) as i64 + gap.max(0));
            }
        }
        // Poles, branch points and zeros near which a rounded argument
        // loses the distance that decides the value (`acosh(1 + 10**-30)`
        // would evaluate at exactly 1 and give 0).
        let one = Mpf::one();
        let minus_one = || mp::mpf_neg(&Mpf::one(), 0, FAST);
        let mut points = Vec::new();
        match f {
            F::Gamma | F::LogGamma | F::Polygamma if re.sign != 0 || re == Mpf::zero() => {
                points.push(mp::mpf_nint(&re, PROBE, RND));
            }
            F::Zeta => {
                points.push(one.clone());
                if re.sign == 1 {
                    // The zeros at -2, -4, ...
                    let half = mp::mpf_nint(&mp::mpf_shift(&re, -1), PROBE, RND);
                    if half != Mpf::zero() {
                        points.push(mp::mpf_shift(&half, 1));
                    }
                }
            }
            F::LambertW => {
                points.push(mp::mpf_neg(&ef::mpf_exp(&minus_one(), PROBE, RND), 0, FAST));
            }
            F::LogIntegral | F::EllipticK | F::EllipticE => points.push(one.clone()),
            F::Acosh | F::Asec | F::Asech | F::Atanh | F::Asin | F::Acos | F::Acsc | F::Erfinv => {
                points.push(one.clone());
                points.push(minus_one());
            }
            F::Acoth => {
                // At 0 the real part is tiny beside the imaginary pi/2.
                points.extend([one.clone(), minus_one(), Mpf::zero()]);
            }
            // The same at 0, with the parts exchanged.
            F::Acot => points.push(Mpf::zero()),
            F::Erfcinv => points.push(mp::mpf_add(&one, &one, PROBE, RND)),
            _ => {}
        }
        if matches!(f, F::Atan | F::Acot | F::Asinh | F::Acsch) && im != Mpf::zero() {
            // The points `I` and `-I`.
            let beside = mp::mpf_sub(&mp::mpf_abs(&im, 0, FAST), &one, PROBE, RND);
            if beside != Mpf::zero() || re != Mpf::zero() {
                let distance = size(&beside).max(size(&re));
                if distance <= -12 {
                    loss = loss.max(-distance);
                }
            }
        }
        if im == Mpf::zero() && re_size >= 12 && matches!(f, F::Atanh | F::Acoth) {
            // About `1/x` beside the imaginary `pi/2`.
            loss = loss.max(re_size);
        }
        if f == F::LogGamma && re.sign == 0 {
            // The real zeros of loggamma.
            points.push(one.clone());
            points.push(mp::mpf_add(&one, &one, PROBE, RND));
        }
        for pole in points {
            let delta = mp::mpf_sub(&re, &pole, PROBE, RND);
            if delta != Mpf::zero() || im != Mpf::zero() {
                let distance = size(&delta).max(size(&im));
                if distance <= -12 {
                    loss = loss.max(re_size.max(0) - distance);
                }
            }
        }
        if loss == 0 { 0 } else { loss.min(1024) + 48 }
    }

    pub(super) fn function_eval_evalf_in_range(
        self,
        f: Func,
        args: &[Expr],
        prec: i64,
    ) -> Option<Expr> {
        if f == Func::Atan && matches!(args[0].node(), Node::Special(Special::ComplexInfinity)) {
            // Keep the substituted symbolic value too: returning None here
            // would discard evalf(subs=...) at the outer fallback boundary.
            return Some(self.func_(f, args.to_vec()));
        }
        if f == Func::Piecewise {
            // `Piecewise._eval_evalf`: the expressions, not the conditions.
            let pairs = args
                .iter()
                .map(|p| {
                    let (e, c) = kernel::build::piecewise::pair(p).expect("pairs");
                    (self.evalf_or_self(e, prec), c.clone())
                })
                .collect();
            return Some(self.piecewise(pairs, true));
        }
        if matches!(
            f,
            Func::ExpPolar
                | Func::PolarLift
                | Func::PeriodicArgument
                | Func::PrincipalBranch
                | Func::Sinc
                | Func::Rem
        ) {
            return self.elementary_function_evalf(f, args, prec);
        }
        if (f.is_special_fn() || f.is_function_payload() || f.is_orthopoly())
            && let Some(value) = kernel::ext::special_functions::get()
                .and_then(|rules| rules.evalf(self.0, f, args, prec))
        {
            return value;
        }
        if f == Func::Atan2 && !args.iter().all(|a| facts(a).extended_real() == Some(true)) {
            return None;
        }
        let margs = self.function_mpmath_args(args, prec + 5)?;
        let v = mpmath::memo_mpmath_call(f, &margs, prec)?;
        Some(self.mpmath_expr(v, prec))
    }
}
