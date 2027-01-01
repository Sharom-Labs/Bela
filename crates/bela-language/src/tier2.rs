//! Core-math adapters specified from public Wolfram documentation.
use super::*;
use bela_assumptions::prelude::RefineContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_core::Compound;
use bela_core::Func;
use bela_core::Special;
use bela_core::matrix_data::Matrix;
use bela_integrals::prelude::*;
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::JordanContext as _;
use bela_matrix::prelude::ReduceContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::InequalitiesReductionContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
use bela_solvers::prelude::RecurrContext as _;
use bela_solvers::prelude::SolveContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

pub(super) const NAMES: &[&str] = &[
    "AppellF1",
    "Hypergeometric2F1",
    "HypergeometricPFQ",
    "Re",
    "Im",
    "Sign",
    "MachinePrecision",
    "Derivative",
    "C",
    "LeafCount",
    "FromAbove",
    "FromBelow",
    "TwoSided",
    "FullSimplify",
    "Assumptions",
    "ComplexityFunction",
    "GenerateConditions",
    "Direction",
    "Extension",
    "GaussianIntegers",
    "Reals",
    "Integers",
    "Complexes",
    "Element",
    "ConditionalExpression",
    "SeriesData",
    "Normal",
    "Root",
    "Product",
    "DSolve",
    "RSolve",
    "Reduce",
    "IdentityMatrix",
    "DiagonalMatrix",
    "Eigenvalues",
    "Eigenvectors",
    "LinearSolve",
    "RowReduce",
    "MatrixRank",
    "NullSpace",
    "CharacteristicPolynomial",
    "Gamma",
    "Beta",
    "Zeta",
    "PolyLog",
    "Erf",
    "Erfc",
    "FresnelS",
    "FresnelC",
    "ExpIntegralE",
    "SinIntegral",
    "CosIntegral",
    "SinhIntegral",
    "CoshIntegral",
    "PolyGamma",
    "ProductLog",
    "Erfi",
    "ExpIntegralEi",
    "LogIntegral",
    "BesselJ",
    "BesselY",
    "BesselI",
    "BesselK",
    "LegendreP",
    "HermiteH",
    "ChebyshevT",
    "Binomial",
    "Factorial",
    "Fibonacci",
    "Infinity",
    "ComplexInfinity",
    "Indeterminate",
    "Degree",
    "GoldenRatio",
    "EulerGamma",
    "Catalan",
];
pub(super) fn function(h: &str) -> Option<Func> {
    Some(match h {
        "Re" => Func::Re,
        "Im" => Func::Im,
        "Sign" => Func::Sign,
        "Gamma" => Func::Gamma,
        "Beta" => Func::Beta,
        "Zeta" => Func::Zeta,
        "PolyLog" => Func::Polylog,
        "Erf" => Func::Erf,
        "Erfc" => Func::Erfc,
        "FresnelS" => Func::Fresnels,
        "FresnelC" => Func::Fresnelc,
        "ExpIntegralE" => Func::Expint,
        "SinIntegral" => Func::Si,
        "CosIntegral" => Func::Ci,
        "SinhIntegral" => Func::Shi,
        "CoshIntegral" => Func::Chi,
        "PolyGamma" => Func::Polygamma,
        "ProductLog" => Func::LambertW,
        "Erfi" => Func::Erfi,
        "OwenT" => Func::OwensT,
        "ExpIntegralEi" => Func::Ei,
        "LogIntegral" => Func::LogIntegral,
        "BesselJ" => Func::Besselj,
        "BesselY" => Func::Bessely,
        "BesselI" => Func::Besseli,
        "BesselK" => Func::Besselk,
        "LegendreP" => Func::Legendre,
        "HermiteH" => Func::Hermite,
        "ChebyshevT" => Func::ChebyshevT,
        "Binomial" => Func::Binomial,
        "Factorial" => Func::Factorial,
        "Fibonacci" => Func::Fibonacci,
        _ => return None,
    })
}
pub(super) fn constant(h: &str) -> Option<Special> {
    Some(match h {
        "True" => Special::True,
        "False" => Special::False,
        "Pi" => Special::Pi,
        "E" => Special::E,
        "I" => Special::ImaginaryUnit,
        "Infinity" => Special::Infinity,
        "ComplexInfinity" => Special::ComplexInfinity,
        "Indeterminate" => Special::NaN,
        "GoldenRatio" => Special::GoldenRatio,
        "EulerGamma" => Special::EulerGamma,
        "Catalan" => Special::Catalan,
        _ => return None,
    })
}
impl Session {
    pub(super) fn install_tier2(&mut self) {
        for n in NAMES {
            self.system_symbols.insert((*n).into());
            self.symbols.borrow_mut().insert((*n).into());
            self.attrs
                .entry((*n).into())
                .or_default()
                .insert("Protected".into());
        }
        for n in ["Expand", "Factor"] {
            self.attrs
                .entry(n.into())
                .or_default()
                .insert("Listable".into());
        }
        for n in ["Sum", "Product"] {
            self.attrs
                .entry(n.into())
                .or_default()
                .insert("HoldAll".into());
        }
        for n in NAMES {
            if function(n).is_some() {
                self.attrs
                    .entry((*n).into())
                    .or_default()
                    .extend(["Listable".into(), "NumericFunction".into()]);
            }
        }
    }
    pub(super) fn math_tier2(
        &mut self,
        h: &str,
        a: &[Value],
    ) -> std::result::Result<Option<Value>, Flow> {
        let need = |n| {
            if a.len() < n {
                Err(Flow::Error(format!(
                    "{h}::argx: At least {n} arguments expected."
                )))
            } else {
                Ok(())
            }
        };
        if let Some(f) = function(h) {
            need(1)?;
            let xs = a
                .iter()
                .map(|v| self.native(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(Value::Expr(self.special_value(h, f, &xs)?)));
        }
        let v = match h {
            "Dot" => {
                need(2)?;
                let mut v = a[0].clone();
                for b in &a[1..] {
                    v = self.dot_pair(&v, b)?;
                }
                v
            }
            "IdentityMatrix" => {
                need(1)?;
                let n = a[0].integer()?;
                if !(0..=1000).contains(&n) {
                    return Err("IdentityMatrix::intnn: Nonnegative dimension expected.".into());
                }
                self.matrix_value(&Matrix::eye(&self.context, n as usize))
            }
            "DiagonalMatrix" => {
                need(1)?;
                if !a[0].is("List") {
                    return Err("DiagonalMatrix::list: List expected.".into());
                }
                let k = a.get(1).map(Value::integer).transpose()?.unwrap_or(0);
                let n = a[0].args().len() + k.unsigned_abs() as usize;
                if n > 1000 {
                    return Err("DiagonalMatrix::dims: Matrix too large.".into());
                }
                let mut m = Matrix::zeros(&self.context, n, n);
                for (i, x) in a[0].args().iter().enumerate() {
                    let (r, c) = if k >= 0 {
                        (i, i + k as usize)
                    } else {
                        (i + (-k) as usize, i)
                    };
                    m.data[r * n + c] = self.native(x)?;
                }
                self.matrix_value(&m)
            }
            "RowReduce"
            | "MatrixRank"
            | "NullSpace"
            | "LinearSolve"
            | "CharacteristicPolynomial"
            | "Eigenvalues"
            | "Eigenvectors" => {
                need(1)?;
                let m = self.matrix(&a[0])?;
                match h {
                    "RowReduce" => self.matrix_value(
                        &self
                            .context
                            .matrix_rref(&m, true)
                            .map_err(|e| e.to_string())?
                            .0,
                    ),
                    "MatrixRank" => {
                        self.num(self.context.matrix_rank(&m).map_err(|e| e.to_string())? as i64)
                    }
                    "NullSpace" => {
                        let ns = self
                            .context
                            .matrix_nullspace(&m)
                            .map_err(|e| e.to_string())?;
                        self.list(
                            ns.iter()
                                .map(|v| {
                                    self.list(v.data.iter().cloned().map(Value::Expr).collect())
                                })
                                .collect(),
                        )
                    }
                    "LinearSolve" => {
                        need(2)?;
                        let b = if a[1].args().iter().any(|x| x.is("List")) {
                            self.matrix(&a[1])?
                        } else {
                            Matrix::new(
                                a[1].args().len(),
                                1,
                                a[1].args()
                                    .iter()
                                    .map(|x| self.native(x))
                                    .collect::<Result<Vec<_>>>()?,
                            )
                        };
                        let solved = bela_matrix::prelude::SolveContext::matrix_gauss_jordan_solve(
                            &self.context,
                            &m,
                            &b,
                        )
                        .map_err(|e| e.to_string())?;
                        let mut r = solved.solution;
                        for p in solved.params.data {
                            for e in &mut r.data {
                                *e = self.context.subs(e, &p, &self.context.zero())?;
                            }
                        }
                        if b.cols == 1 {
                            self.list(r.data.into_iter().map(Value::Expr).collect())
                        } else {
                            self.matrix_value(&r)
                        }
                    }
                    "CharacteristicPolynomial" => {
                        need(2)?;
                        let x = self.native(&a[1])?;
                        let (cs, _) = self
                            .context
                            .matrix_charpoly(&m)
                            .map_err(|e| e.to_string())?;
                        let mut e = self.context.zero();
                        for c in cs {
                            e = self
                                .context
                                .add(vec![self.context.mul(vec![e, x.clone()])?, c])?;
                        }
                        Value::Expr(self.context.expand(&e)?)
                    }
                    _ => {
                        let mut parts = self
                            .context
                            .matrix_eigenvects(&m)
                            .map_err(|e| e.to_string())?;
                        let magnitude = |e: &Expr| -> Option<f64> {
                            let abs = self.context.func(Func::Abs, std::slice::from_ref(e)).ok()?;
                            let n = self.context.evalf(&abs, 16, &Default::default()).ok()?;
                            n.as_number().map(|x| x.to_f64())
                        };
                        parts.sort_by(|(x, _, _), (y, _, _)| match (magnitude(x), magnitude(y)) {
                            (Some(x), Some(y)) => y.total_cmp(&x),
                            _ => y.to_string().cmp(&x.to_string()),
                        });
                        let mut out = vec![];
                        for (e, mul, basis) in parts {
                            if h == "Eigenvalues" {
                                for _ in 0..mul {
                                    out.push(Value::Expr(e.clone()));
                                }
                            } else {
                                for b in &basis {
                                    out.push(
                                        self.list(
                                            b.data.iter().cloned().map(Value::Expr).collect(),
                                        ),
                                    );
                                }
                                for _ in basis.len()..mul {
                                    out.push(self.list((0..m.rows).map(|_| self.num(0)).collect()));
                                }
                            }
                        }
                        self.list(out)
                    }
                }
            }
            _ => return self.calculus_tier2(h, a),
        };
        Ok(Some(v))
    }
}
impl Session {
    pub(super) fn native_structural(&self, h: &str, a: &[Expr]) -> Result<Expr> {
        let c = &self.context;
        let kind = match h {
            "Equal" => Some(Compound::Equality),
            "Unequal" => Some(Compound::Unequality),
            "Less" => Some(Compound::StrictLessThan),
            "LessEqual" => Some(Compound::LessThan),
            "Greater" => Some(Compound::StrictGreaterThan),
            "GreaterEqual" => Some(Compound::GreaterThan),
            _ => None,
        };
        if let Some(k) = kind
            && a.len() == 2
        {
            return c.relational(k, &a[0], &a[1]).map_err(|e| e.to_string());
        }
        if h == "And" || h == "Or" || h == "Not" {
            return c
                .logic_unevaluated(
                    match h {
                        "And" => Compound::And,
                        "Or" => Compound::Or,
                        _ => Compound::Not,
                    },
                    a.to_vec(),
                )
                .map_err(|e| e.to_string());
        }
        if self.system_symbols.contains(h) && h != "C" {
            return Err(format!("not a native math head: {h}"));
        }
        let f = bela_core::function::FunctionHead::undefined(h, &[]).map_err(|e| e.to_string())?;
        c.apply(&f, a).map_err(|e| e.to_string())
    }
    fn split_math_options<'a>(
        &self,
        h: &str,
        a: &'a [Value],
    ) -> Result<(Vec<&'a Value>, HashMap<String, &'a Value>)> {
        let mut args = vec![];
        let mut options = HashMap::new();
        for (i, v) in a.iter().enumerate() {
            if !(h == "Limit" && i == 1)
                && v.is("Rule")
                && v.args().len() == 2
                && let Some(n) = v.args()[0].name()
            {
                if options.insert(n.into(), &v.args()[1]).is_some() {
                    return Err(format!("{h}: unsupported duplicate option {n}"));
                }
            } else {
                args.push(v);
            }
        }
        Ok((args, options))
    }
    fn math_assumptions(&self, v: &Value) -> Result<Expr> {
        use bela_core::predicate::Pred;
        if let Value::Expr(e) = v
            && matches!(e.node(), Node::Compound(Compound::AppliedPredicate, _))
        {
            return Ok(e.clone());
        }
        let structured = if matches!(v,Value::Expr(e) if matches!(e.node(),Node::Compound(Compound::And|Compound::Or|Compound::Not,_)))
        {
            self.lower_runtime(&self.math_print(v, true))?
        } else {
            self.structure(v)?
        };
        let v = &structured;
        if v.is("And") || v.is("Or") {
            return self
                .context
                .logic_unevaluated(
                    if v.is("And") {
                        Compound::And
                    } else {
                        Compound::Or
                    },
                    v.args()
                        .iter()
                        .map(|v| self.math_assumptions(v))
                        .collect::<Result<Vec<_>>>()?,
                )
                .map_err(|e| e.to_string());
        }
        if matches!(
            v.head(),
            Some("Greater" | "GreaterEqual" | "Less" | "LessEqual")
        ) && v.args().len() == 2
        {
            let left = self.native(&v.args()[0])?;
            let right = self.native(&v.args()[1])?;
            let difference = self.context.sub(&left, &right).map_err(|e| e.to_string())?;
            let predicate = match v.head().unwrap() {
                "Greater" => Pred::Positive,
                "GreaterEqual" => Pred::NonNegative,
                "Less" => Pred::Negative,
                _ => Pred::NonPositive,
            };
            return Ok(self
                .context
                .applied(&self.context.predicate(predicate), &[difference]));
        }
        if v.is("List") {
            return self
                .context
                .logic_unevaluated(
                    Compound::And,
                    v.args()
                        .iter()
                        .map(|x| self.math_assumptions(x))
                        .collect::<Result<Vec<_>>>()?,
                )
                .map_err(|e| e.to_string());
        }
        if v.is("Element") && v.args().len() == 2 {
            let p = match v.args()[1].name() {
                Some("Reals") => Pred::Real,
                Some("Integers") => Pred::Integer,
                _ => return Err("unsupported assumption domain".into()),
            };
            return Ok(self
                .context
                .applied(&self.context.predicate(p), &[self.native(&v.args()[0])?]));
        }
        if v.name() == Some("True") {
            return Ok(self.context.boolean(true));
        }
        self.native(v)
    }
    fn calculus_tier2(&mut self, h: &str, a: &[Value]) -> std::result::Result<Option<Value>, Flow> {
        if ![
            "Simplify",
            "FullSimplify",
            "Expand",
            "Factor",
            "Integrate",
            "Limit",
            "Series",
            "Sum",
            "Product",
            "Solve",
            "DSolve",
            "RSolve",
            "Reduce",
            "Normal",
            "LeafCount",
        ]
        .contains(&h)
        {
            return Ok(None);
        }
        let (args, opts) = self.split_math_options(h, a)?;
        if args.is_empty() {
            return Err(format!("{h}::argx: Argument expected.").into());
        }
        let arity = match h {
            "Simplify" | "FullSimplify" | "Expand" => (1, 2),
            "Factor" | "Normal" | "LeafCount" => (1, 1),
            "Series" | "Limit" => (2, 2),
            "Solve" => (2, 3),
            "DSolve" | "RSolve" => (3, 3),
            "Reduce" => (1, 3),
            _ => (2, usize::MAX),
        };
        if !(arity.0..=arity.1).contains(&args.len()) {
            return Err(format!("{h}::argx: Incorrect argument count.").into());
        }
        let allowed: &[&str] = match h {
            "Simplify" | "FullSimplify" => &["Assumptions", "ComplexityFunction"],
            "Integrate" => &["Assumptions", "GenerateConditions"],
            "Limit" => &["Direction", "Assumptions"],
            "Factor" => &["Extension", "GaussianIntegers"],
            _ => &[],
        };
        for k in opts.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("{h}::optx: Unknown option {k}.").into());
            }
        }
        let v = match h {
            "Simplify" | "FullSimplify" => {
                if args.len() == 2 && opts.contains_key("Assumptions") {
                    return Err(
                        format!("{h}: unsupported conflicting assumptions arguments").into(),
                    );
                }
                let value = self.eval(args[0].clone())?;
                if value.is("List") {
                    let mut out = vec![];
                    for x in value.args() {
                        let mut xs = vec![x.clone()];
                        xs.extend_from_slice(&a[1..]);
                        out.push(self.eval(self.call(h, xs))?);
                    }
                    return Ok(Some(self.list(out)));
                }
                let original = self.native(&value)?;
                let assumptions = opts
                    .get("Assumptions")
                    .copied()
                    .or_else(|| args.get(1).copied());
                let mut e = if let Some(p) = assumptions {
                    self.context
                        .refine(&original, &self.math_assumptions(p)?, &[])?
                } else {
                    original.clone()
                };
                e = self.context.simplify(&e, Default::default())?;
                if h == "FullSimplify" {
                    e = self.context.simplify(
                        &self.context.trigsimp(&e, "matching", false)?,
                        Default::default(),
                    )?;
                }
                if let Some(f) = opts.get("ComplexityFunction")
                    && f.name() != Some("Automatic")
                {
                    let mut best = e.clone();
                    let mut cost = self.invoke(f, vec![Value::Expr(best.clone())])?.integer()?;
                    for candidate in [original, self.context.expand(&e)?] {
                        let n = self
                            .invoke(f, vec![Value::Expr(candidate.clone())])?
                            .integer()?;
                        if n < cost {
                            cost = n;
                            best = candidate;
                        }
                    }
                    e = best;
                }
                Value::Expr(e)
            }
            "Expand" => {
                let v = self.eval(args[0].clone())?;
                if let Some(p) = args.get(1) {
                    self.expand_matching(&v, p)?
                } else {
                    self.expand_matching(&v, &self.call("Blank", vec![]))?
                }
            }
            "Factor" => {
                if opts
                    .get("GaussianIntegers")
                    .is_some_and(|v| !matches!(v.name(), Some("True" | "False")))
                {
                    return Err("Factor: unsupported GaussianIntegers option".into());
                }
                let v = self.eval(args[0].clone())?;
                let e = self.native(&v)?;
                let mut options = bela_polytools::options::PolyOpts::default();
                if opts.contains_key("Extension")
                    || opts
                        .get("GaussianIntegers")
                        .is_some_and(|v| v.name() == Some("True"))
                {
                    options.extension = true;
                }
                if opts
                    .get("GaussianIntegers")
                    .is_some_and(|v| v.name() == Some("True"))
                {
                    options.domain = Some(bela_polytools::options::domain_from_name(
                        &self.context,
                        "QQ_I",
                    )?);
                }
                if let Some(ext) = opts.get("Extension")
                    && ext.name() != Some("Automatic")
                    && ext.name() != Some("True")
                {
                    let extensions = if ext.is("List") {
                        ext.args()
                            .iter()
                            .map(|x| self.native(x))
                            .collect::<Result<Vec<_>>>()?
                    } else {
                        vec![self.native(ext)?]
                    };
                    let name = format!(
                        "QQ<{}>",
                        extensions
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(",")
                    );
                    options.domain = Some(bela_polytools::options::domain_from_name(
                        &self.context,
                        &name,
                    )?);
                }
                Value::Expr(self.context.factor_opts(&e, &options, false)?)
            }
            "Limit" => {
                if args.len() != 2 || !args[1].is("Rule") {
                    return Err("Limit::argx: Expected x -> point.".into());
                }
                let rule = args[1].args();
                let direction_value = if let Some(v) = opts.get("Direction") {
                    let v = self.eval((*v).clone())?;
                    Some(if let Value::Str(s) = v {
                        s
                    } else {
                        self.input_form(&v)
                    })
                } else {
                    None
                };
                let direction = match direction_value.as_deref() {
                    None | Some("Automatic") | Some("Reals") => "+-",
                    Some("1") | Some("FromBelow") => "-",
                    Some("-1") | Some("FromAbove") => "+",
                    Some("TwoSided") => "+-",
                    _ => return Err("Limit::ldir: Invalid direction.".into()),
                };
                let assumptions = opts
                    .get("Assumptions")
                    .map(|v| self.math_assumptions(v))
                    .transpose()?;
                let mut e = self.native(args[0])?;
                if let Some(a) = &assumptions {
                    e = self.context.refine(&e, a, &[])?;
                }
                let mut result = self.context.limit(
                    &e,
                    &self.native(&rule[0])?,
                    &self.native(&rule[1])?,
                    direction,
                )?;
                if let Some(a) = &assumptions {
                    result = self.context.refine(&result, a, &[])?;
                }
                Value::Expr(result)
            }
            "Series" => {
                if args.len() != 2 || args[1].args().len() != 3 {
                    return Err("Series::argx: Expected {x,x0,n}.".into());
                }
                self.series_value(args[0], args[1])?
            }
            "Normal" => {
                let v = self.eval(args[0].clone())?;
                if v.is("SeriesData") {
                    Value::Expr(self.series_normal(&v)?)
                } else {
                    v
                }
            }
            "Sum" | "Product" => {
                if args.len() < 2 {
                    return Err("Sum::argx: Iterator expected.".into());
                }
                // Explicit finite iterators evaluate the held body for each
                // value. Lowering it first is invalid for index-dependent
                // operations such as Coefficient[..., i] and user definitions.
                let mut prepared_bounds = None;
                if args.len() == 2 && args[1].args().len() == 3 {
                    let spec = args[1].args();
                    let lo = self.eval(spec[1].clone())?;
                    let hi = self.eval(spec[2].clone())?;
                    // With an integer start and unit step, an exact rational
                    // upper endpoint includes integers only up to its floor.
                    // Keep the body held: Rubi uses Coeff[..., 2*k] here.
                    let upper = hi.integer().ok().or_else(|| {
                        let e = self.native(&hi).ok()?;
                        let Node::Number(n) = e.node() else {
                            return None;
                        };
                        if !n.is_exact() {
                            return None;
                        }
                        let q = n.to_big_rational()?;
                        num_traits::ToPrimitive::to_i64(&q.floor().to_integer())
                    });
                    if let (Ok(lower), Some(upper)) = (lo.integer(), upper)
                        && upper.checked_sub(lower).is_some_and(|n| n <= 1000)
                    {
                        let iterator =
                            self.call("List", vec![spec[0].clone(), lo, self.num(upper)]);
                        let values = self.iterate(args[0].clone(), &[iterator], false)?;
                        let combined = self.call(
                            if h == "Sum" { "Plus" } else { "Times" },
                            values.args().to_vec(),
                        );
                        return self.eval(combined).map(Some);
                    }
                    prepared_bounds = Some((lo, hi));
                }
                let mut saved = vec![];
                let evaluated = (|| -> std::result::Result<(Expr, Vec<Expr>), Flow> {
                    let mut limits = vec![];
                    for spec in &args[1..] {
                        let p = spec.args();
                        if p.len() != 3 {
                            return Err(format!("{h}::iterb: Expected {{i,a,b}}.").into());
                        }
                        let name = p[0].name().ok_or("iterator symbol expected")?.to_owned();
                        let (lo, hi) = if let Some(bounds) = prepared_bounds.take() {
                            bounds
                        } else {
                            (self.eval(p[1].clone())?, self.eval(p[2].clone())?)
                        };
                        limits.push(self.context.tuple(&[
                            self.native(&p[0])?,
                            self.native(&lo)?,
                            self.native(&hi)?,
                        ])?);
                        saved.push((name.clone(), self.own.remove(&name)));
                    }
                    let body = self.eval(args[0].clone())?;
                    Ok((self.native(&body)?, limits))
                })();
                for (name, old) in saved.into_iter().rev() {
                    self.own.remove(&name);
                    if let Some(value) = old {
                        self.own.insert(name, value);
                    }
                }
                let (e, mut limits) = evaluated?;
                limits.reverse();
                let e = if h == "Product" {
                    self.context.factor(&e, &[])?
                } else {
                    e
                };
                if h == "Product"
                    && limits.len() == 1
                    && limits[0].args().len() == 3
                    && matches!(limits[0].args()[2].node(), Node::Special(Special::Infinity))
                {
                    let upper = self.context.symbol(&self.fresh_name("$productLimit"));
                    let p = limits[0].args();
                    let finite =
                        self.context
                            .tuple(&[p[0].clone(), p[1].clone(), upper.clone()])?;
                    let product = self.context.limits_new_evaluate(
                        Compound::Product,
                        &e,
                        &[finite],
                        1,
                        true,
                    )?;
                    let product = self.context.limits_doit(&product, false)?;
                    if !matches!(product.node(), Node::Compound(Compound::Product, _)) {
                        let reduced = self.context.combsimp(&product)?;
                        let reduced = self.context.simplify(&reduced, Default::default())?;
                        if let Ok(limit) = self.context.limit(
                            &reduced,
                            &upper,
                            &self.context.special(Special::Infinity),
                            "-",
                        ) {
                            return Ok(Some(Value::Expr(limit)));
                        }
                    }
                }
                let node = self.context.limits_new_evaluate(
                    if h == "Sum" {
                        Compound::Sum
                    } else {
                        Compound::Product
                    },
                    &e,
                    &limits,
                    1,
                    true,
                )?;
                Value::Expr(self.context.limits_doit(&node, false)?)
            }
            "Integrate" => {
                if opts
                    .get("GenerateConditions")
                    .is_some_and(|v| !matches!(v.name(), Some("True" | "False" | "Automatic")))
                {
                    return Err("Integrate: unsupported GenerateConditions option".into());
                }
                if args.len() < 2 {
                    return Err("Integrate::argx: Variable expected.".into());
                }
                let value = self.eval(args[0].clone())?;
                let mut e = self.native(&value)?;
                if let Some(p) = opts.get("Assumptions") {
                    e = self.context.refine(&e, &self.math_assumptions(p)?, &[])?;
                }
                let mut limits = vec![];
                for v in args[1..].iter().rev() {
                    let xs = if v.is("List") {
                        v.args()
                            .iter()
                            .map(|x| self.native(x))
                            .collect::<Result<Vec<_>>>()?
                    } else {
                        vec![self.native(v)?]
                    };
                    limits.push(self.context.tuple(&xs)?);
                }
                let integral =
                    self.context
                        .limits_new_evaluate(Compound::Integral, &e, &limits, 1, true)?;
                let hints = bela_integrals::IntegralHints {
                    deep: false,
                    conds: if opts
                        .get("GenerateConditions")
                        .is_some_and(|v| v.name() == Some("False"))
                    {
                        bela_integrals::Conds::None
                    } else {
                        bela_integrals::Conds::Separate
                    },
                    ..Default::default()
                };
                let result = self.context.integral_doit(&integral, &hints)?;
                self.integral_result(
                    &result,
                    opts.get("Assumptions").copied(),
                    opts.get("GenerateConditions")
                        .is_some_and(|v| v.name() == Some("False")),
                )?
            }
            "Solve" => self.solve_tier2(&args)?,
            "Reduce" => {
                if args.get(2).is_some_and(|v| v.name() != Some("Reals")) {
                    return Err(
                        "Reduce::bdomv: Native polynomial inequality reduction uses Reals.".into(),
                    );
                }
                let es = if args[0].is("List") {
                    args[0]
                        .args()
                        .iter()
                        .map(|v| self.native(v))
                        .collect::<Result<Vec<_>>>()?
                } else {
                    vec![self.native(args[0])?]
                };
                let xs = if let Some(x) = args.get(1) {
                    if x.is("List") {
                        x.args()
                            .iter()
                            .map(|v| self.native(v))
                            .collect::<Result<Vec<_>>>()?
                    } else {
                        vec![self.native(x)?]
                    }
                } else {
                    vec![]
                };
                Value::Expr(self.context.reduce_inequalities(&es, &xs)?)
            }
            "LeafCount" => self.num(Self::leaf_count(args[0]) as i64),
            "DSolve" | "RSolve" => self.difference_solution(h, &args)?,
            _ => unreachable!(),
        };
        Ok(Some(v))
    }
    fn leaf_count(v: &Value) -> usize {
        fn expr(e: &Expr) -> usize {
            if e.is_number() || e.args().is_empty() {
                1
            } else {
                1 + e.args().iter().map(expr).sum::<usize>()
            }
        }
        match v {
            Value::Expr(e) => expr(e),
            Value::Str(_) => 1,
            Value::Call(h, a) => {
                Self::leaf_count(h) + a.iter().map(Self::leaf_count).sum::<usize>()
            }
        }
    }
    fn expand_matching(&mut self, v: &Value, p: &Value) -> Eval {
        fn contains(s: &mut Session, v: &Value, p: &Value) -> Result<bool> {
            if s.matches(p, v, &mut HashMap::new())? {
                return Ok(true);
            }
            let v = s.structure(v)?;
            if let Value::Call(h, a) = v {
                if contains(s, &h, p)? {
                    return Ok(true);
                }
                for x in a {
                    if contains(s, &x, p)? {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
        fn freeze(
            s: &mut Session,
            v: &Value,
            p: &Value,
            held: &mut Vec<(Expr, Expr)>,
        ) -> Result<Expr> {
            let e = s.native(v)?;
            let structural = s.structure(v)?;
            let opaque = if let Value::Call(h, a) = &structural {
                let name = h.name().unwrap_or("");
                !matches!(name, "Plus" | "Times" | "Power")
                    || (name == "Power" && (a.len() != 2 || a[1].integer().map_or(true, |n| n < 1)))
            } else {
                false
            };
            if opaque {
                let name = s.fresh_name("$expand");
                let t = s.context.symbol(&name);
                held.push((t.clone(), e));
                return Ok(t);
            }
            if e.is_number() {
                return Ok(e);
            }
            if !contains(s, v, p)? {
                let name = s.fresh_name("$expand");
                let t = s.context.symbol(&name);
                held.push((t.clone(), e));
                return Ok(t);
            }
            let v = s.structure(v)?;
            if let Value::Call(h, a) = v {
                let args = a
                    .iter()
                    .map(|v| freeze(s, v, p, held).map(Value::Expr))
                    .collect::<Result<Vec<_>>>()?;
                s.native(&Value::Call(h, args))
            } else {
                Ok(e)
            }
        }
        let mut held = vec![];
        let frozen = freeze(self, v, p, &mut held)?;
        let mut result = self.context.expand(&frozen)?;
        for (x, value) in held {
            result = self.context.subs(&result, &x, &value)?;
        }
        Ok(Value::Expr(result))
    }
}
impl Session {
    fn series_value(&self, v: &Value, spec: &Value) -> Result<Value> {
        let a = spec.args();
        let x = self.native(&a[0])?;
        let x0 = self.native(&a[1])?;
        let n = a[2].integer()?;
        if !(0..=1000).contains(&n) {
            return Err("Series::serlim: Order outside supported safety range.".into());
        }
        let t = self.context.symbol(&self.fresh_name("$seriesVariable"));
        let shifted = self
            .context
            .subs(
                &self.native(v)?,
                &x,
                &self
                    .context
                    .add(vec![t.clone(), x0.clone()])
                    .map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        let series = self
            .context
            .series(
                &shifted,
                Some(&t),
                &self.context.zero(),
                n + 1,
                "+",
                None,
                &self.context.one(),
            )
            .map_err(|e| e.to_string())?;
        let order = self
            .context
            .getn(&series)
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| self.context.integer(n + 1));
        let polynomial = self
            .context
            .expand(&self.context.remove_o(&series))
            .map_err(|e| e.to_string())?;
        fn fraction(e: &Expr) -> Result<(i64, i64)> {
            let s = e.to_string();
            let (a, b) = s.split_once('/').unwrap_or((&s, "1"));
            Ok((
                a.parse()
                    .map_err(|_| "Series::esss: Rational powers expected.")?,
                b.parse().map_err(|_| "series denominator")?,
            ))
        }
        let (on, od) = fraction(&order)?;
        let terms = if let Node::Add(a) = polynomial.node() {
            a.to_vec()
        } else {
            vec![polynomial]
        };
        let mut data = vec![];
        let mut den = od;
        use num_integer::Integer;
        for term in terms {
            if term.is_zero() {
                continue;
            }
            let (c, p) = self
                .context
                .as_coeff_exponent(&term, &t)
                .map_err(|e| e.to_string())?;
            let (p, q) = fraction(&p)?;
            den = den.lcm(&q);
            data.push((c, p, q));
        }
        let min = data
            .iter()
            .map(|(_, p, q)| p * (den / q))
            .min()
            .unwrap_or(on * (den / od));
        let max = on * (den / od);
        if max - min > 10000 {
            return Err("Series::serlim: Coefficient span too large.".into());
        }
        let mut coeff = vec![self.context.zero(); (max - min).max(0) as usize];
        for (c, p, q) in data {
            let i = p * (den / q) - min;
            if i >= 0 && (i as usize) < coeff.len() {
                coeff[i as usize] = self
                    .context
                    .add(vec![coeff[i as usize].clone(), c])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(self.call(
            "SeriesData",
            vec![
                Value::Expr(x),
                Value::Expr(x0),
                self.list(coeff.into_iter().map(Value::Expr).collect()),
                self.num(min),
                self.num(max),
                self.num(den),
            ],
        ))
    }
    fn series_normal(&self, v: &Value) -> Result<Expr> {
        let a = v.args();
        if a.len() != 6 {
            return Err("SeriesData::argx: Six arguments expected.".into());
        }
        let x = self
            .context
            .sub(&self.native(&a[0])?, &self.native(&a[1])?)
            .map_err(|e| e.to_string())?;
        let min = a[3].integer()?;
        let den = a[5].integer()?;
        let mut terms = vec![];
        for (i, c) in a[2].args().iter().enumerate() {
            let p = self
                .context
                .rational(min + i as i64, den)
                .map_err(|e| e.to_string())?;
            terms.push(
                self.context
                    .mul(vec![
                        self.native(c)?,
                        self.context.pow(&x, &p).map_err(|e| e.to_string())?,
                    ])
                    .map_err(|e| e.to_string())?,
            );
        }
        self.context.add(terms).map_err(|e| e.to_string())
    }
    fn solve_tier2(&self, a: &[&Value]) -> Result<Value> {
        if a.len() < 2 {
            return Err("Solve::argx: Variables expected.".into());
        }
        let eqs = if a[0].is("List") {
            a[0].args()
        } else {
            std::slice::from_ref(a[0])
        };
        let vars = if a[1].is("List") {
            a[1].args()
        } else {
            std::slice::from_ref(a[1])
        };
        let xs = vars
            .iter()
            .map(|v| self.native(v))
            .collect::<Result<Vec<_>>>()?;
        let mut es = vec![];
        for e in eqs {
            es.push(if e.is("Equal") {
                self.context
                    .sub(&self.native(&e.args()[0])?, &self.native(&e.args()[1])?)
                    .map_err(|e| e.to_string())?
            } else {
                self.native(e)?
            });
        }
        let flags = bela_solvers::solve::SolveFlags {
            dict: true,
            ..Default::default()
        };
        let result = self
            .context
            .solve(es, !a[0].is("List"), xs, true, flags)
            .map_err(|e| e.to_string())?;
        use bela_solvers::solve::SolveOutput;
        let solutions = match result {
            SolveOutput::Dict(v) => vec![v],
            SolveOutput::Dicts(v) => v,
            _ => return Err("Solve::nsmet: Unsupported native solution shape.".into()),
        };
        let domain = match a.get(2) {
            None => None,
            Some(v) => match v.name() {
                Some("Complexes") => None,
                Some("Reals") => Some(Compound::Reals),
                Some("Integers") => Some(Compound::Integers),
                _ => return Err("Solve: unsupported domain argument".into()),
            },
        };
        let mut out = vec![];
        for solution in solutions {
            let mut rules = vec![];
            let mut valid = true;
            for (x, v) in solution {
                let mut value = Value::Expr(v.clone());
                if let Some(d) = domain {
                    let condition = self
                        .context
                        .contains_new(&v, &self.context.set_singleton(d), true)
                        .map_err(|e| e.to_string())?;
                    if condition == self.context.boolean(false) {
                        valid = false;
                        break;
                    }
                    if condition != self.context.boolean(true) {
                        value =
                            self.call("ConditionalExpression", vec![value, Value::Expr(condition)]);
                    }
                }
                rules.push(self.call("Rule", vec![Value::Expr(x), value]));
            }
            if valid {
                out.push(self.list(rules));
            }
        }
        Ok(self.list(out))
    }
    fn difference_solution(&self, h: &str, a: &[&Value]) -> Result<Value> {
        if a.len() < 3 {
            return Err(format!(
                "{h}::argx: Equation, function and variable expected."
            ));
        }
        let variable = self.native(a[2])?;
        let fun = if a[1].name().is_some() {
            self.call(a[1].name().unwrap(), vec![a[2].clone()])
        } else {
            a[1].clone()
        };
        let native_fun = self.native(&fun)?;
        let eqs = if a[0].is("List") {
            a[0].args()
        } else {
            std::slice::from_ref(a[0])
        };
        let mut primary = None;
        let mut initial = vec![];
        for eq in eqs {
            if !eq.is("Equal") || eq.args().len() != 2 {
                return Err(format!("{h}::deqn: Equation expected."));
            }
            let lhs = self.native(&eq.args()[0])?;
            let rhs = self.native(&eq.args()[1])?;
            let zero = self.context.sub(&lhs, &rhs).map_err(|e| e.to_string())?;
            let free = self.context.free_symbols(&zero);
            if free.contains(&variable) {
                primary = Some(zero);
            } else {
                let lhs = if h == "DSolve" {
                    self.ode_initial(&eq.args()[0], &variable)?
                } else {
                    lhs
                };
                initial.push((lhs, rhs));
            }
        }
        let equation = primary.ok_or("No equation containing the independent variable")?;
        let solutions = if h == "DSolve" {
            let opts = bela_ode::ode::OdeOpts {
                ics: initial,
                ..Default::default()
            };
            match bela_ode::ode::dsolve(&self.context, &equation, Some(&native_fun), true, &opts)
                .map_err(|e| e.to_string())?
            {
                bela_ode::ode::DsolveOut::Sols(es) => es
                    .into_iter()
                    .map(|e| {
                        e.args()
                            .get(1)
                            .cloned()
                            .ok_or("ODE did not return an equality".into())
                    })
                    .collect::<Result<Vec<_>>>()?,
                _ => return Err("DSolve::nsmet: Unsupported ODE result.".into()),
            }
        } else {
            self.context
                .rsolve(&equation, &native_fun, &initial)
                .map_err(|e| e.to_string())?
                .into_iter()
                .collect()
        };
        let mut out = vec![];
        for mut e in solutions {
            for s in self.context.free_symbols(&e) {
                if let Some(i) = s
                    .to_string()
                    .strip_prefix('C')
                    .and_then(|s| s.parse::<i64>().ok())
                {
                    let index = if h == "RSolve" { i + 1 } else { i };
                    let head = bela_core::function::FunctionHead::undefined("C", &[])
                        .map_err(|e| e.to_string())?;
                    let c = self
                        .context
                        .apply(&head, &[self.context.integer(index)])
                        .map_err(|e| e.to_string())?;
                    e = self.context.subs(&e, &s, &c).map_err(|e| e.to_string())?;
                }
            }
            let value = if a[1].name().is_some() {
                self.call(
                    "Function",
                    vec![self.list(vec![a[2].clone()]), Value::Expr(e)],
                )
            } else {
                Value::Expr(e)
            };
            out.push(self.list(vec![self.call("Rule", vec![a[1].clone(), value])]));
        }
        Ok(self.list(out))
    }
}

impl Session {
    pub(super) fn precision_spec(&self, spec: &Value, value: &Value) -> Result<(u32, bool)> {
        let bound = |v: &Value| -> Result<f64> {
            if v.name() == Some("Infinity") {
                return Ok(10000.);
            }
            if v.name() == Some("MachinePrecision") {
                return Ok(15.);
            }
            self.native(v)?
                .as_number()
                .map(|n| n.to_f64())
                .filter(|n| n.is_finite())
                .ok_or_else(|| "N::precbd: Numeric target expected.".into())
        };
        if !spec.is("List") {
            let p = bound(spec)?.floor();
            if !(1.0..=10000.).contains(&p) {
                return Err("N::precbd: Precision must be between 1 and 10000.".into());
            }
            return Ok((p as u32, false));
        }
        if spec.args().len() != 2 {
            return Err("N::precbd: Expected {precision,accuracy}.".into());
        }
        let p = bound(&spec.args()[0])?;
        let accuracy = bound(&spec.args()[1])?;
        if !(1.0..=10000.).contains(&p) || !(-10000.0..=10000.).contains(&accuracy) {
            return Err("N::precbd: Target outside safety range.".into());
        }
        let e = self.native(value)?;
        if !Self::native_numeric(&e) {
            return Ok((p.floor() as u32, false));
        }
        let abs = self
            .context
            .func(Func::Abs, std::slice::from_ref(&e))
            .map_err(|e| e.to_string())?;
        let logarithm = self
            .context
            .func(Func::Log, &[abs])
            .map_err(|e| e.to_string())?;
        let log_value = self
            .context
            .evalf(&logarithm, 16, &Default::default())
            .map_err(|e| format!("{e:?}"))?;
        let magnitude = log_value
            .as_number()
            .map(|n| n.to_f64() * std::f64::consts::LOG10_E);
        if e.is_zero() || matches!(e.as_number(),Some(bela_core::Number::Float(f)) if f.mpf().bc==0)
        {
            return Ok((accuracy.floor().clamp(1., 10000.) as u32, true));
        }
        let digits = magnitude
            .map(|m| p.min(accuracy + m).floor())
            .ok_or("N::nnum: Numeric magnitude expected.")?;
        if digits < 1. {
            return Ok((accuracy.floor().clamp(1., 10000.) as u32, true));
        }
        Ok((digits.clamp(1., 10000.) as u32, false))
    }
}
impl Session {
    pub(super) fn wolfram_number(&self, s: &str) -> Result<Expr> {
        if !s.contains('`') && !s.contains("*^") {
            return crate::functions::number(&self.context, s).map_err(|e| format!("{e:?}"));
        }
        let (base, exponent) = s.split_once("*^").unwrap_or((s, "0"));
        let (mantissa, precision) = base
            .split_once('`')
            .map(|(m, p)| (m, Some(p)))
            .unwrap_or((base, None));
        let n: i64 = exponent.parse().map_err(|_| "invalid numeric exponent")?;
        if n.unsigned_abs() > 10000 {
            return Err("numeric exponent safety limit".into());
        }
        let exact = format!("{mantissa}e{n}");
        let (num, den) =
            bela_core::number::decimal::decimal_fraction(&exact).ok_or("invalid decimal number")?;
        let rational = self
            .context
            .rational(bela_core::Integer::from(num), bela_core::Integer::from(den))
            .map_err(|e| e.to_string())?;
        if precision.is_none() && !mantissa.contains('.') {
            return Ok(rational);
        }
        if rational.is_zero()
            && let Some(p) = precision
        {
            let p = p.strip_prefix('`').unwrap_or(p);
            let p: f64 = p.parse().map_err(|_| "invalid zero precision/accuracy")?;
            if !(1.0..=10000.).contains(&p) {
                return Err("zero accuracy safety limit".into());
            }
            let bits = ((p + 1.) * std::f64::consts::LOG2_10).round() as i64;
            let f = bela_core::Float::from_mpf(bela_core::bela_mp::Mpf::zero(), bits)
                .ok_or("invalid zero")?;
            return Ok(self.context.number(bela_core::Number::Float(f)));
        }
        let p = if let Some(p) = precision {
            if let Some(acc) = p.strip_prefix('`') {
                let a: f64 = acc.parse().map_err(|_| "invalid accuracy")?;
                let magnitude = mantissa
                    .parse::<f64>()
                    .map_err(|_| "invalid mantissa")?
                    .abs()
                    .log10()
                    + n as f64;
                (a + magnitude).ceil() as i64
            } else if p.is_empty() {
                15
            } else {
                p.parse::<f64>().map_err(|_| "invalid precision")?.ceil() as i64
            }
        } else {
            15
        };
        if !(1..=10000).contains(&p) {
            return Err("precision safety limit".into());
        }
        self.context
            .evalf(&rational, p, &Default::default())
            .map_err(|e| format!("{e:?}"))
    }
}
impl Session {
    fn dot_pair(&self, a: &Value, b: &Value) -> Result<Value> {
        if !a.is("List") || !b.is("List") {
            return Err("Dot::dotsh: Lists with compatible dimensions expected.".into());
        }
        let av = a.args().iter().all(|v| !v.is("List"));
        let bv = b.args().iter().all(|v| !v.is("List"));
        if av && bv {
            if a.args().len() != b.args().len() {
                return Err("Dot::dotsh: Incompatible dimensions.".into());
            }
            let terms = a
                .args()
                .iter()
                .zip(b.args())
                .map(|(a, b)| {
                    self.context
                        .mul(vec![self.native(a)?, self.native(b)?])
                        .map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(
                self.context.add(terms).map_err(|e| e.to_string())?,
            ));
        }
        let left = if av {
            Matrix::new(
                1,
                a.args().len(),
                a.args()
                    .iter()
                    .map(|x| self.native(x))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            self.matrix(a)?
        };
        let right = if bv {
            Matrix::new(
                b.args().len(),
                1,
                b.args()
                    .iter()
                    .map(|x| self.native(x))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            self.matrix(b)?
        };
        if left.cols != right.rows {
            return Err("Dot::dotsh: Incompatible dimensions.".into());
        }
        let r = self.context.matrix_mul(&left, &right);
        if av || bv {
            Ok(self.list(r.data.into_iter().map(Value::Expr).collect()))
        } else {
            Ok(self.matrix_value(&r))
        }
    }
}

impl Session {
    pub(super) fn special_value(&self, h: &str, f: Func, a: &[Expr]) -> Result<Expr> {
        let c = &self.context;
        if h == "PolyLog"
            && a.len() == 2
            && a[0]
                .as_number()
                .is_some_and(|n| n.to_f64() <= 1. && n.to_f64().fract() == 0.)
        {
            let e = c.func(f, a).map_err(|e| e.to_string())?;
            return c.expand_func(&e, false).map_err(|e| e.to_string());
        }
        let e = match (h, a.len()) {
            // Wolfram ProductLog[k,z] orders the branch before the argument;
            // native LambertW(z,k) uses the SymPy order.
            ("ProductLog", 2) => c.func(Func::LambertW, &[a[1].clone(), a[0].clone()]),
            ("PolyGamma", 1) => c.func(Func::Polygamma, &[c.zero(), a[0].clone()]),
            ("Gamma", 2) => c.func(Func::Uppergamma, a),
            ("Gamma", 3) => {
                let left = if a[1].is_zero() {
                    c.func(Func::Gamma, &a[..1])
                } else {
                    c.func(Func::Uppergamma, &a[..2])
                }
                .map_err(|e| e.to_string())?;
                let right = c
                    .func(Func::Uppergamma, &[a[0].clone(), a[2].clone()])
                    .map_err(|e| e.to_string())?;
                c.sub(&left, &right)
            }
            ("Beta", 3) => c.func(
                Func::Betainc,
                &[a[1].clone(), a[2].clone(), c.zero(), a[0].clone()],
            ),
            ("Beta", 4) => c.func(
                Func::Betainc,
                &[a[2].clone(), a[3].clone(), a[0].clone(), a[1].clone()],
            ),
            ("LegendreP", 3) => c.func(Func::AssocLegendre, a),
            _ => c.func(f, a),
        };
        e.map_err(|e| e.to_string())
    }
}
impl Session {
    fn integral_result(
        &self,
        result: &Expr,
        assumptions: Option<&Value>,
        drop_conditions: bool,
    ) -> Result<Value> {
        let c = &self.context;
        let (mut value, mut conditions) = if let Node::Compound(Compound::Tuple, p) = result.node()
        {
            if p.len() == 2 {
                (p[0].clone(), vec![p[1].clone()])
            } else {
                (result.clone(), vec![])
            }
        } else {
            (result.clone(), vec![])
        };
        // The antiderivative/bounds path can retain 0^p or Infinity^p. Replace
        // these limits by zero only under their convergence conditions; don't
        // globally teach the native algebra that symbolic 0^p is always zero.
        fn endpoints(
            s: &Session,
            e: &Expr,
            map: &mut bela_core::hash::ExprMap<Expr>,
            conditions: &mut Vec<Expr>,
        ) -> Result<()> {
            if let Node::Pow([base, p]) = e.node() {
                let direction = if base.is_zero() {
                    Some(Compound::StrictGreaterThan)
                } else if matches!(base.node(), Node::Special(Special::Infinity)) {
                    Some(Compound::StrictLessThan)
                } else {
                    None
                };
                if let Some(direction) = direction {
                    let real = s
                        .context
                        .func(Func::Re, std::slice::from_ref(p))
                        .map_err(|e| e.to_string())?;
                    conditions.push(
                        s.context
                            .relational(direction, &real, &s.context.zero())
                            .map_err(|e| e.to_string())?,
                    );
                    map.insert(e.clone(), s.context.zero());
                    return Ok(());
                }
            }
            for a in e.args() {
                endpoints(s, a, map, conditions)?;
            }
            Ok(())
        }
        let mut map = bela_core::hash::ExprMap::default();
        endpoints(self, &value, &mut map, &mut conditions)?;
        value = bela_core::subs::xreplace(&[value], &map)
            .map_err(|e| e.to_string())?
            .remove(0);
        let mut cond = c
            .logic_rebuild_pub(Compound::And, conditions)
            .map_err(|e| e.to_string())?;
        if let Some(a) = assumptions {
            let a = self.math_assumptions(a)?;
            cond = c.refine(&cond, &a, &[]).map_err(|e| e.to_string())?;
            let predicate = self.math_assumptions(&Value::Expr(cond.clone()))?;
            if let Some(truth) = c.ask(&predicate, &a, &[], &[]).map_err(|e| e.to_string())? {
                cond = c.boolean(truth);
            }
        }
        cond = c
            .simplify(&cond, Default::default())
            .map_err(|e| e.to_string())?;
        if drop_conditions || cond == c.boolean(true) {
            Ok(Value::Expr(value))
        } else {
            Ok(self.call(
                "ConditionalExpression",
                vec![Value::Expr(value), Value::Expr(cond)],
            ))
        }
    }
}

impl Session {
    fn ode_initial(&self, v: &Value, variable: &Expr) -> Result<Expr> {
        if let Value::Call(h, args) = v
            && let Value::Call(d, functions) = h.as_ref()
            && d.is("Derivative")
            && d.args().len() == 1
            && functions.len() == 1
            && args.len() == 1
        {
            let order = d.args()[0].integer()?;
            let applied = self.native(&Value::Call(
                Box::new(functions[0].clone()),
                vec![Value::Expr(variable.clone())],
            ))?;
            let derivative = self
                .context
                .derivative(
                    &applied,
                    &[(variable.clone(), self.context.integer(order))],
                    true,
                )
                .map_err(|e| e.to_string())?;
            let point = self.native(&args[0])?;
            return self
                .context
                .subs_node(&derivative, std::slice::from_ref(variable), &[point])
                .map_err(|e| e.to_string());
        }
        self.native(v)
    }
}
