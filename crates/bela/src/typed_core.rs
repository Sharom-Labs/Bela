//! Typed core projection; the compatibility bindings do not call this module.
use crate::{
    Context, Envelope, Evidence, Expr,
    verified::{Request, report},
};
use bela_core::{Compound, EvalfOptions, Float, Node, Number, Special};
use bela_matrix::{
    Matrix,
    prelude::{DetContext, ReduceContext},
};
use bela_native::{Ctx, NativeHost, Value, bind::run_op};
use bela_operation_schema::core_typed::{Checker, Row, Ty};
use bela_result_checkers::{self as checks, LinearFamily, Verdict};
use bela_solvers::linsolve::LinsolveContext;

#[derive(Debug)]
pub enum Failure {
    Argument,
    Context,
    Domain,
    DomainInput(String),
    Budget,
    Verification,
    Kernel(String),
}
#[derive(Debug)]
pub enum NativeValue {
    Expr(Expr),
    Matrix(Matrix),
    List(Vec<Expr>),
    Text(String),
    Size(u32),
    Approx(Float),
}
type Result<T> = std::result::Result<T, Failure>;
fn kernel(e: impl std::fmt::Debug) -> Failure {
    Failure::Kernel(format!("{e:?}"))
}
fn valid_size(n: u32) -> Result<usize> {
    if (1..=6).contains(&n) {
        Ok(n as usize)
    } else {
        Err(Failure::Argument)
    }
}
fn exact(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}
fn bounded(ctx: &Context, e: &Expr, polynomial: bool) -> Result<()> {
    if !ctx.owns(e) {
        return Err(Failure::Context);
    }
    let mut stack = vec![(e, 0u32)];
    let mut fuel = 256u32;
    while let Some((x, d)) = stack.pop() {
        fuel = fuel.checked_sub(1).ok_or(Failure::Budget)?;
        if d > 24 {
            return Err(Failure::Budget);
        }
        match x.node() {
            Node::Number(n) => {
                if n.to_string().len() > 128 {
                    return Err(Failure::Budget);
                }
                if polynomial && !exact(x) {
                    return Err(Failure::Domain);
                }
            }
            Node::Symbol(s) => {
                if polynomial {
                    let b = s.name().as_bytes();
                    if b.len() > 64
                        || !b.first().is_some_and(u8::is_ascii_alphabetic)
                        || !b.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    {
                        return Err(Failure::Domain);
                    }
                }
            }
            Node::Add(_) | Node::Mul(_) => {}
            Node::Pow([_, p]) => {
                if let Some(n) = p
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .and_then(|n| n.to_i64())
                {
                    if !(-32..=32).contains(&n) {
                        return Err(Failure::Budget);
                    }
                    if polynomial && n < 0 {
                        return Err(Failure::Domain);
                    }
                } else if polynomial || p.as_number().is_some_and(|n| n.as_integer().is_some()) {
                    return Err(Failure::Domain);
                }
            }
            Node::Func(_, _) | Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit)
                if !polynomial => {}
            _ => return Err(Failure::Domain),
        }
        stack.extend(x.node().args().iter().map(|a| (a, d + 1)));
    }
    Ok(())
}
// Bound expansion by total degree and the sum-of-products term estimate.
fn handover_poly(e: &Expr) -> Option<(u32, u32)> {
    let cap = |d, n| (d <= 8 && n <= 64).then_some((d, n));
    match e.node() {
        Node::Number(_) if exact(e) => Some((0, 1)),
        Node::Symbol(_) if bela_core::assume::commutes(e) => Some((1, 1)),
        Node::Add(a) => a.iter().try_fold((0u32, 0u32), |(d, n), e| {
            let (de, ne) = handover_poly(e)?;
            cap(d.max(de), n + ne)
        }),
        Node::Mul(a) => a.iter().try_fold((0u32, 1u32), |(d, n), e| {
            let (de, ne) = handover_poly(e)?;
            cap(d + de, n * ne)
        }),
        Node::Pow([e, k]) => {
            let k = u32::try_from(k.as_number()?.as_integer()?.to_i64()?).ok()?;
            if k > 8 {
                return None;
            }
            let (d, n) = handover_poly(e)?;
            cap(d * k, n.checked_pow(k)?)
        }
        _ => None,
    }
}
fn handover_analytic(e: &Expr) -> bool {
    handover_poly(e).is_some()
        || matches!(e.node(), Node::Func(bela_core::Func::Sin | bela_core::Func::Cos | bela_core::Func::Exp,a) if a.len()==1 && handover_poly(&a[0]).is_some())
}
fn source(ctx: &Context, text: &str) -> Result<Expr> {
    // Recognize arithmetic tokens before invoking the compatibility parser.
    // In particular no call, attribute, string, namespace or keyword syntax.
    if text.len() > 128 || text.is_empty() {
        return Err(Failure::Budget);
    }
    let mut depth = 0;
    let mut end_atom = false;
    let source = text;
    let mut text = text.as_bytes();
    while let Some((&b, rest)) = text.split_first() {
        text = rest;
        match b {
            b' ' | b'\t' => {}
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => {
                if end_atom {
                    return Err(Failure::Argument);
                }
                let n = text
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                    .count();
                let token = &text[..n];
                if b.is_ascii_digit() && (n > 5 || !token.iter().all(u8::is_ascii_digit)) {
                    return Err(Failure::Domain);
                }
                text = &text[n..];
                end_atom = true;
            }
            b'(' => {
                if end_atom {
                    return Err(Failure::Argument);
                }
                depth += 1;
                if depth > 12 {
                    return Err(Failure::Budget);
                }
            }
            b')' => {
                if !end_atom || depth == 0 {
                    return Err(Failure::Argument);
                }
                depth -= 1;
            }
            b'+' | b'-' | b'*' | b'/' => end_atom = false,
            _ => return Err(Failure::Argument),
        }
    }
    if depth != 0 || !end_atom {
        return Err(Failure::Argument);
    }
    // Bound literal powers before the parser can materialize them. Restrict
    // exponent position to one small unsigned decimal token.
    if source.matches("**").count() > 2 {
        return Err(Failure::Budget);
    }
    for rhs in source.split("**").skip(1) {
        let rhs = rhs.trim_start();
        let len = rhs.bytes().take_while(u8::is_ascii_digit).count();
        if len == 0
            || rhs[..len].parse::<u32>().ok().is_none_or(|n| n > 12)
            || rhs[len..].trim_start().starts_with("**")
        {
            return Err(Failure::Budget);
        }
    }
    let e = crate::parse(ctx, source).map_err(|_| Failure::Argument)?;
    bounded(ctx, &e, false)?;
    Ok(e)
}
fn registered(ctx: &Context, name: &str, args: Vec<Value>) -> Result<Value> {
    let op = bela_native::find(name).ok_or(Failure::Domain)?;
    run_op(&Ctx::new(ctx, &NativeHost), op, args, vec![]).map_err(kernel)
}
// Only claim encoding lives here. Independent checking is delegated to the
// audited checkers; never call a producer to establish its own result.
fn check_claim(
    ctx: &Context,
    row: &Row,
    checker: Checker,
    args: &[NativeValue],
    out: &NativeValue,
) -> Verdict {
    use NativeValue::{Expr as E, List as L, Matrix as M};
    let unsupported = || Verdict::Unknown {
        reason: "unsupported typed proof fragment or output shape",
    };
    match (checker, args, out) {
        (Checker::ExactRewrite, [E(input)], E(candidate)) => {
            if bounded(ctx, candidate, false).is_err() {
                return unsupported();
            }
            checks::check_branch_equivalence(input, candidate)
        }
        (Checker::ScalarGcd, [E(a), E(b)], E(candidate))
            if [a, b].iter().all(|e| {
                e.as_number()
                    .and_then(Number::as_integer)
                    .and_then(|n| n.to_i64())
                    .is_some_and(|n| (1..=256).contains(&n))
            }) && candidate.as_number().and_then(Number::as_integer).is_some() =>
        {
            checks::check_gcd(a, b, candidate)
        }
        (Checker::Sylvester, [E(a), E(b), E(x)], E(candidate)) => {
            checks::check_resultant(a, b, x, candidate)
        }
        (Checker::MatrixRank, [M(a), M(b)], M(candidate)) => {
            let n = a.rows;
            if a.cols != n
                || b.rows != n
                || candidate.rows != n
                || candidate.cols != b.cols
                || !(1..=6).contains(&n)
                || !(1..=6).contains(&b.cols)
                || [a, b, candidate]
                    .iter()
                    .any(|m| m.data.len() != m.rows * m.cols)
            {
                return unsupported();
            }
            for j in 0..b.cols {
                let augmented: Vec<_> = a
                    .data
                    .chunks_exact(n)
                    .zip(b.data.chunks_exact(b.cols))
                    .map(|(row, rhs)| row.iter().cloned().chain([rhs[j].clone()]).collect())
                    .collect();
                let claim = LinearFamily {
                    rank: n,
                    particular: Some(
                        candidate
                            .data
                            .chunks_exact(b.cols)
                            .map(|row| row[j].clone())
                            .collect(),
                    ),
                    basis: vec![],
                };
                let v = checks::check_linear_family(&augmented, &claim);
                if !matches!(v, Verdict::Complete { .. }) {
                    return v;
                }
            }
            Verdict::ProvenByExactCheck {
                method: "exact rank and substitution for every RHS column",
            }
        }
        (Checker::LinearRank, [L(equations), L(vars)], L(candidate)) => {
            if vars.len() != candidate.len() || vars.is_empty() {
                return unsupported();
            }
            let Ok(dicts) = ctx.linear_eq_to_dict(equations, vars) else {
                return unsupported();
            };
            let mut augmented = Vec::with_capacity(dicts.len());
            for (equation, (constant, terms)) in equations.iter().zip(dicts) {
                let coefficients: Vec<_> = vars
                    .iter()
                    .map(|x| {
                        terms
                            .iter()
                            .find(|(v, _)| v == x)
                            .map_or_else(|| ctx.zero(), |(_, a)| a.clone())
                    })
                    .collect();
                if !exact(&constant) || !coefficients.iter().all(exact) {
                    return unsupported();
                }
                // Bind the structural extraction back to the original residual;
                // sharing the producer's extractor cannot silently drop a term.
                let rebuilt = ctx.add(
                    std::iter::once(constant.clone())
                        .chain(vars.iter().zip(&coefficients).map(|(x, a)| x * a)),
                );
                if !rebuilt.is_ok_and(|rhs| checks::check_exact_simplify(equation, &rhs)) {
                    return unsupported();
                }
                augmented.push(coefficients.into_iter().chain([-constant]).collect());
            }
            checks::check_linear_family(
                &augmented,
                &LinearFamily {
                    rank: vars.len(),
                    particular: Some(candidate.clone()),
                    basis: vec![],
                },
            )
        }
        (Checker::ScalarRootSet, [L(equations), L(vars)], L(candidate)) => {
            let ([equation], [x]) = (equations.as_slice(), vars.as_slice()) else {
                return unsupported();
            };
            if !candidate.iter().all(exact)
                || !candidate.windows(2).all(|pair| {
                    pair[0]
                        .as_number()
                        .unwrap()
                        .cmp_value(pair[1].as_number().unwrap())
                        .is_lt()
                })
            {
                return unsupported();
            }
            match checks::check_scalar_solveset(equation, x, candidate, false) {
                v @ (Verdict::Complete { .. } | Verdict::Refuted { .. }) => v,
                _ => unsupported(),
            }
        }
        (Checker::IntegerEnumeration, args, E(candidate)) => {
            let args: Option<Vec<_>> = args
                .iter()
                .map(|arg| if let E(e) = arg { Some(e) } else { None })
                .collect();
            let Some(args) = args else {
                return unsupported();
            };
            let claim = match row.id {
                "number.nextprime" => checks::IntegerClaim::NextPrime,
                "number.prevprime" => checks::IntegerClaim::PrevPrime,
                "number.prime" => checks::IntegerClaim::Prime,
                "number.primepi" => checks::IntegerClaim::PrimePi,
                "number.primorial" => checks::IntegerClaim::Primorial,
                "number.mod_inverse" => checks::IntegerClaim::ModInverse,
                "number.multiplicity" => checks::IntegerClaim::Multiplicity,
                "number.ilcm" => checks::IntegerClaim::Lcm,
                "number.divisor_count" => checks::IntegerClaim::DivisorCount,
                "number.trailing" => checks::IntegerClaim::Trailing,
                "number.mobius" => checks::IntegerClaim::Mobius,
                "number.reduced_totient" => checks::IntegerClaim::ReducedTotient,
                "number.totient" => checks::IntegerClaim::Totient,
                _ => return unsupported(),
            };
            checks::check_typed_integer(claim, &args, candidate)
        }
        (Checker::PolynomialScalar, args, E(candidate)) => {
            let args: Option<Vec<_>> = args
                .iter()
                .map(|arg| if let E(e) = arg { Some(e) } else { None })
                .collect();
            let Some(args) = args else {
                return unsupported();
            };
            let claim = match row.id {
                "polys.degree" => checks::PolynomialClaim::Degree,
                "polys.leading_coefficient" => checks::PolynomialClaim::LeadingCoefficient,
                "polys.quo" => checks::PolynomialClaim::Quotient,
                "polys.rem" => checks::PolynomialClaim::Remainder,
                "polys.exquo" => checks::PolynomialClaim::ExactQuotient,
                "polys.pquo" => checks::PolynomialClaim::PseudoQuotient,
                "polys.prem" => checks::PolynomialClaim::PseudoRemainder,
                "polys.pexquo" => checks::PolynomialClaim::ExactPseudoQuotient,
                "polys.invert" => checks::PolynomialClaim::Inverse,
                "polys.sqf_part" => checks::PolynomialClaim::SquareFreePart,
                _ => return unsupported(),
            };
            checks::check_typed_polynomial(claim, &args, candidate)
        }
        (Checker::RationalIdentity, args, E(candidate)) => {
            let args: Option<Vec<_>> = args
                .iter()
                .map(|arg| if let E(e) = arg { Some(e) } else { None })
                .collect();
            let Some(args) = args else {
                return unsupported();
            };
            let claim = match row.id {
                "polys.cancel" => checks::RationalClaim::Cancel,
                "polys.apart" => checks::RationalClaim::Apart,
                "polys.together" => checks::RationalClaim::Together,
                "core.factor_terms" => checks::RationalClaim::FactorTerms,
                _ => return unsupported(),
            };
            checks::check_rational_rewrite(claim, &args, candidate)
        }
        (Checker::RationalRoot, args, E(candidate)) => {
            let args: Option<Vec<_>> = args
                .iter()
                .map(|arg| if let E(e) = arg { Some(e) } else { None })
                .collect();
            let Some(args) = args else {
                return unsupported();
            };
            let claim = match row.id {
                "core.sqrt" => checks::RootClaim::Square,
                "core.cbrt" => checks::RootClaim::Cube,
                "core.root" => checks::RootClaim::Principal,
                "simplify.real_root" => checks::RootClaim::Real,
                _ => return unsupported(),
            };
            checks::check_typed_root(claim, &args, candidate)
        }
        (Checker::MatrixStructure, args, M(candidate)) => {
            use NativeValue::Size as S;
            use checks::TypedMatrixClaim as C;
            fn dense(m: &Matrix) -> checks::Dense<'_> {
                checks::Dense(m.rows, m.cols, &m.data)
            }
            if candidate.data.iter().any(|e| !ctx.owns(e)) {
                return unsupported();
            }
            let claim = match (row.id, args) {
                ("matrix.matrix", [M(a)]) => C::Copy(dense(a)),
                ("matrix.rref", [M(a)]) => C::Rref(dense(a)),
                ("matrix.eye", [S(n)]) => C::Eye(*n as usize),
                ("matrix.ones" | "matrix.zeros", [S(r), S(c)]) => {
                    C::Fill(*r as usize, *c as usize, row.id == "matrix.ones")
                }
                _ => return unsupported(),
            };
            checks::check_typed_matrix(claim, dense(candidate))
        }
        (Checker::ArithmeticText, args, out) => {
            use NativeValue::Text as T;
            use checks::ArithmeticText as A;
            let (text, expr, syntax) = match (row.id, args, out) {
                ("core.parse_expr" | "core.sympify", [T(text)], E(expr)) => (text, expr, A::Plain),
                ("printing.sstr", [E(expr)], T(text)) => (text, expr, A::Plain),
                ("printing.latex", [E(expr)], T(text)) => (text, expr, A::Latex),
                (
                    "printing.julia_code" | "printing.octave_code" | "printing.mathematica_code",
                    [E(expr)],
                    T(text),
                ) => (text, expr, A::Caret),
                (
                    "printing.ccode" | "printing.glsl_code" | "printing.rust_code",
                    [E(expr)],
                    T(text),
                ) => (text, expr, A::Infix),
                ("printing.fcode", [E(expr)], T(text)) => (text, expr, A::FixedFortran),
                _ => return unsupported(),
            };
            checks::check_arithmetic_text(ctx, text, syntax, expr)
        }
        (Checker::ScalarObligation, args, E(candidate)) => {
            use checks::ScalarObligation as C;
            let claim = match row.id {
                "polys.lcm" => C::Lcm,
                "polys.discriminant" => C::Discriminant,
                "core.count_ops" => C::CountOps,
                "core.xreplace" => C::Replace,
                "simplify.nsimplify" => C::ExactRational,
                "simplify.unpolarify" => C::OrdinaryPolynomial,
                "simplify.collect" => C::Collect,
                "simplify.separatevars" => C::Separate,
                _ => return unsupported(),
            };
            let Some(args) = args
                .iter()
                .map(|a| if let E(e) = a { Some(e) } else { None })
                .collect::<Option<Vec<_>>>()
            else {
                return unsupported();
            };
            checks::check_scalar_obligation(ctx, claim, &args, candidate)
        }
        _ => unsupported(),
    }
}

fn publish(
    ctx: &Context,
    row: &Row,
    args: &[NativeValue],
    result: NativeValue,
    minimum: Evidence,
) -> Result<Envelope<NativeValue>> {
    let request = Request {
        op: row.id,
        minimum,
        scope: row.checker.map_or("bounded native result", Checker::scope),
    };
    let evidence = row.checker.map_or_else(
        || {
            (
                Evidence::Unsupported,
                "no independent checker admitted".into(),
                None,
            )
        },
        |checker| report(check_claim(ctx, row, checker, args, &result)),
    );
    request
        .finish(result, vec![], evidence)
        .map_err(|_| Failure::Verification)
}

/// Independently verify a typed result, without invoking its producer.
/// Used for replay of the bounded wire projection.
pub fn verify_claim(
    ctx: &Context,
    row: &'static Row,
    args: &[NativeValue],
    claim: NativeValue,
    minimum: Evidence,
) -> Result<Envelope<NativeValue>> {
    if !bela_operation_schema::core_typed::declaration(row.id)
        .is_some_and(|d| std::ptr::eq(d, row))
    {
        return Err(Failure::Domain);
    }
    if row.checker.is_none() || !row.permits(minimum) {
        return Err(Failure::Verification);
    }
    publish(ctx, row, args, claim, minimum)
}

/// Execute only a row returned by the schema judge, not a caller-supplied name.
pub fn execute(
    ctx: &Context,
    row: &'static Row,
    args: &[NativeValue],
    minimum: Evidence,
) -> Result<Envelope<NativeValue>> {
    if !bela_operation_schema::core_typed::declaration(row.id)
        .is_some_and(|d| std::ptr::eq(d, row))
    {
        return Err(Failure::Domain);
    }
    if !row.permits(minimum) {
        return Err(Failure::Verification);
    }
    if args.len() != row.args.len() {
        return Err(Failure::Argument);
    }
    let polynomial = matches!(row.adapter, "print" | "lambdify" | "codegen");
    for ((_, t), a) in row.args.iter().zip(args) {
        match (t, a) {
            (Ty::Expr | Ty::Symbol, NativeValue::Expr(e)) => {
                bounded(ctx, e, polynomial)?;
                if *t == Ty::Symbol && !matches!(e.node(), Node::Symbol(_)) {
                    return Err(Failure::Argument);
                }
                if row.id.starts_with("number.")
                    && !e
                        .as_number()
                        .and_then(|n| n.as_integer())
                        .and_then(|n| n.to_i64())
                        .is_some_and(|n| (1..=256).contains(&n))
                {
                    return Err(Failure::Domain);
                }
            }
            (Ty::Matrix, NativeValue::Matrix(m)) => {
                if !(1..=6).contains(&m.rows)
                    || !(1..=6).contains(&m.cols)
                    || m.data.len() != m.rows * m.cols
                {
                    return Err(Failure::Argument);
                }
                for e in &m.data {
                    bounded(ctx, e, true)?;
                    if matches!(row.adapter, "handover_matrix_diff" | "handover_matrix_subs") {
                        handover_poly(e).ok_or(Failure::Domain)?;
                    } else if !exact(e) {
                        return Err(Failure::Domain);
                    }
                }
            }
            (Ty::List, NativeValue::List(items)) => {
                if !(1..=4).contains(&items.len()) {
                    return Err(Failure::Budget);
                }
                for e in items {
                    bounded(ctx, e, true)?;
                }
            }
            (Ty::Size, NativeValue::Size(_)) | (Ty::Text, NativeValue::Text(_)) => {}
            _ => return Err(Failure::Argument),
        }
    }
    bela_engine::install_all();
    let ex = |i: usize| match &args[i] {
        NativeValue::Expr(e) => e,
        _ => unreachable!(),
    };
    let mat = |i: usize| match &args[i] {
        NativeValue::Matrix(m) => m,
        _ => unreachable!(),
    };
    let list = |i: usize| match &args[i] {
        NativeValue::List(v) => v.as_slice(),
        _ => unreachable!(),
    };
    let size = |i: usize| match &args[i] {
        NativeValue::Size(v) => *v,
        _ => unreachable!(),
    };
    let text = |i: usize| match &args[i] {
        NativeValue::Text(v) => v.as_str(),
        _ => unreachable!(),
    };
    use NativeValue as V;
    let result = match row.adapter {
        "handover_diff" | "handover_poly_diff" | "handover_expand" | "handover_subs" => {
            handover_poly(ex(0)).ok_or(Failure::Domain)?;
            V::Expr(
                match row.adapter {
                    "handover_expand" => ctx.expand(ex(0)),
                    "handover_subs" if exact(ex(2)) => ctx.subs(ex(0), ex(1), ex(2)),
                    "handover_subs" => return Err(Failure::Domain),
                    "handover_poly_diff" if ctx.free_symbols(ex(0)).iter().any(|s| s != ex(1)) => {
                        return Err(Failure::Domain);
                    }
                    _ => ctx.diff1(ex(0), ex(1)),
                }
                .map_err(kernel)?,
            )
        }
        "handover_series" | "handover_leading" => {
            let series = row.adapter == "handover_series";
            if !handover_analytic(ex(0)) || ctx.free_symbols(ex(0)).iter().any(|s| s != ex(1)) {
                if series {
                    return Err(Failure::DomainInput(
                        "expr_series supports a bounded rational-coefficient polynomial in the given variable, or sin, cos or exp of one".into(),
                    ));
                }
                return Err(Failure::Domain);
            }
            V::Expr(
                if series {
                    if !ex(2).is_zero() || !exact(ex(2)) {
                        return Err(Failure::DomainInput(
                            "expr_series only supports the exact expansion point zero".into(),
                        ));
                    }
                    if !(1..=6).contains(&size(3)) {
                        return Err(Failure::DomainInput(
                            "expr_series supports orders 1 through 6".into(),
                        ));
                    }
                    ctx.series(
                        ex(0),
                        Some(ex(1)),
                        ex(2),
                        i64::from(size(3)),
                        "+",
                        None,
                        &ctx.one(),
                    )
                } else {
                    if ex(0).is_zero() {
                        return Err(Failure::Domain);
                    }
                    ctx.as_leading_term(ex(0), &[ex(1).clone()], None, &ctx.one())
                }
                .map_err(kernel)?,
            )
        }
        "handover_simplify" => {
            let square = |e: &Expr| matches!(e.node(), Node::Pow([b,n]) if n.as_number().and_then(Number::as_integer).and_then(|i| i.to_i64())==Some(2) && handover_analytic(b));
            if !handover_analytic(ex(0))
                && !matches!(ex(0).node(), Node::Add(a) if a.len()<=4 && a.iter().all(square))
            {
                let nodes = bela_core::traverse::post_order(std::slice::from_ref(ex(0)));
                let unsupported = nodes
                    .iter()
                    .find(|e| !handover_analytic(e) && !square(e))
                    .unwrap_or(ex(0));
                return Err(Failure::DomainInput(format!(
                    "basic_simplify does not support {unsupported}; expected a bounded rational-coefficient polynomial, sin, cos or exp of one, or a short sum of their squares"
                )));
            }
            let Value::Expr(v) = registered(ctx, row.legacy, vec![Value::Expr(ex(0).clone())])?
            else {
                return Err(Failure::Domain);
            };
            V::Expr(v)
        }
        "handover_matrix_diff" | "handover_matrix_subs" => {
            if row.adapter == "handover_matrix_subs" && !exact(ex(2)) {
                return Err(Failure::Domain);
            }
            let m = mat(0);
            let cells = m
                .data
                .iter()
                .map(|e| {
                    if row.adapter == "handover_matrix_diff" {
                        ctx.diff1(e, ex(1))
                    } else {
                        ctx.subs(e, ex(1), ex(2))
                    }
                })
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(kernel)?;
            V::Matrix(Matrix::new(m.rows, m.cols, cells))
        }
        "handover_array_diff" | "handover_quaternion_diff" => {
            let items = list(0);
            if row.adapter == "handover_quaternion_diff" && items.len() != 4 {
                return Err(Failure::Domain);
            }
            V::List(
                items
                    .iter()
                    .map(|e| {
                        handover_poly(e).ok_or(Failure::Domain)?;
                        ctx.diff1(e, ex(1)).map_err(kernel)
                    })
                    .collect::<Result<_>>()?,
            )
        }
        "handover_symbols" => {
            let names: Vec<_> = text(0).split(' ').collect();
            if !(2..=4).contains(&names.len())
                || names.iter().enumerate().any(|(i, n)| {
                    !n.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                        || !n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        || names[..i].contains(n)
                })
            {
                return Err(Failure::Domain);
            }
            V::List(names.into_iter().map(|n| ctx.symbol(n)).collect())
        }
        "handover_pretty" => {
            let m = bela_core::matrix_node::from_matrix(ctx, mat(0));
            let op = bela_native::find(row.legacy).ok_or(Failure::Domain)?;
            let r = run_op(
                &Ctx::new(ctx, &NativeHost),
                op,
                vec![Value::Expr(m)],
                vec![("use_unicode", Value::Bool(false))],
            )
            .map_err(kernel)?;
            let Value::Str(s) = r else {
                return Err(Failure::Domain);
            };
            if s.len() > 8192 || s.contains('\0') {
                return Err(Failure::Budget);
            }
            V::Text(s.to_string())
        }
        "parse" => V::Expr(source(ctx, text(0))?),
        "xreplace" => V::Expr(ctx.xreplace1(ex(0), ex(1), ex(2))),
        "matrix" => V::Matrix(mat(0).clone()),
        "rref" => V::Matrix(ctx.matrix_rref(mat(0), true).map_err(kernel)?.0),
        "matrix_solve" => {
            if mat(0).rows != mat(0).cols || mat(0).rows != mat(1).rows {
                return Err(Failure::Argument);
            }
            V::Matrix(ctx.matrix_lu_solve(mat(0), mat(1)).map_err(kernel)?)
        }
        "eye" | "matrix_fill" => {
            let r = valid_size(size(0))?;
            let c = if row.adapter == "eye" {
                r
            } else {
                valid_size(size(1))?
            };
            V::Matrix(Matrix::new(
                r,
                c,
                (0..r * c)
                    .map(|i| {
                        ctx.integer(i64::from(
                            row.name == "ones" || (row.adapter == "eye" && i / c == i % c),
                        ))
                    })
                    .collect(),
            ))
        }
        "linsolve" | "nonlinsolve" => {
            let (eqs, vars) = (list(0), list(1));
            if !vars.iter().all(|e| matches!(e.node(), Node::Symbol(_)))
                || vars.iter().collect::<std::collections::HashSet<_>>().len() != vars.len()
            {
                return Err(Failure::Argument);
            }
            let mut rows = if row.adapter == "linsolve" {
                bela_core::ext::solve::linsolve_eqs(ctx, eqs, vars)
                    .map_err(kernel)?
                    .into_iter()
                    .collect::<Vec<_>>()
            } else {
                let e = bela_core::ext::solve::nonlinsolve(ctx, eqs, vars).map_err(kernel)?;
                let Node::Compound(Compound::FiniteSet | Compound::EmptySet, rows) = e.node()
                else {
                    return Err(Failure::Domain);
                };
                rows.iter()
                    .map(|e| match e.node() {
                        Node::Compound(Compound::Tuple, x) => Ok(x.to_vec()),
                        _ => Err(Failure::Domain),
                    })
                    .collect::<Result<Vec<_>>>()?
            };
            if rows.len() > 16
                || rows
                    .iter()
                    .any(|r| r.len() != vars.len() || r.iter().any(|v| !exact(v)))
            {
                return Err(Failure::Domain);
            }
            rows.sort_by(|a, b| {
                a.iter()
                    .zip(b)
                    .find_map(|(a, b)| {
                        let ord = a.as_number()?.cmp_value(b.as_number()?);
                        ord.is_ne().then_some(ord)
                    })
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            V::List(rows.into_iter().flatten().collect())
        }
        "evalf" => {
            let digits = i64::from(size(1));
            if !(2..=50).contains(&digits) || !ctx.free_symbols(ex(0)).is_empty() {
                return Err(Failure::Domain);
            }
            let e = ctx
                .evalf(
                    ex(0),
                    digits,
                    &EvalfOptions {
                        strict: true,
                        ..Default::default()
                    },
                )
                .map_err(kernel)?;
            if let Some(Number::Float(f)) = e.as_number() {
                V::Approx(f.clone())
            } else if e.is_zero() {
                let bits = bela_core::build::evalf::dps_to_prec(digits);
                V::Approx(
                    Float::from_mpf(Number::zero().to_mpf(bits), bits).ok_or(Failure::Domain)?,
                )
            } else {
                return Err(Failure::Domain);
            }
        }
        "lambdify" => {
            if ctx.free_symbols(ex(1)).iter().any(|v| v != ex(0)) {
                return Err(Failure::Domain);
            }
            let s = ex(0).to_string();
            if matches!(
                s.as_str(),
                "and"
                    | "as"
                    | "assert"
                    | "async"
                    | "await"
                    | "break"
                    | "class"
                    | "continue"
                    | "def"
                    | "del"
                    | "elif"
                    | "else"
                    | "except"
                    | "False"
                    | "finally"
                    | "for"
                    | "from"
                    | "global"
                    | "if"
                    | "import"
                    | "in"
                    | "is"
                    | "lambda"
                    | "None"
                    | "nonlocal"
                    | "not"
                    | "or"
                    | "pass"
                    | "raise"
                    | "return"
                    | "True"
                    | "try"
                    | "while"
                    | "with"
                    | "yield"
            ) {
                return Err(Failure::Domain);
            }
            V::Text(format!("lambda {s}: {}", ex(1)))
        }
        "scalar" | "print" | "codegen" => {
            let name = if row.adapter == "codegen" {
                "sympy.printing.codeprinter.ccode"
            } else {
                row.legacy
            };
            match registered(
                ctx,
                name,
                (0..args.len())
                    .map(|i| Value::Expr(ex(i).clone()))
                    .collect(),
            )? {
                Value::Expr(e) if row.result == Ty::Expr => V::Expr(e),
                Value::Int(i) if row.result == Ty::Expr => V::Expr(ctx.integer(i)),
                Value::Str(s) if row.result == Ty::Text && s.len() <= 8192 && !s.contains('\0') => {
                    V::Text(s.to_string())
                }
                _ => return Err(Failure::Domain),
            }
        }
        _ => return Err(Failure::Domain),
    };
    publish(ctx, row, args, result, minimum)
}

include!(concat!(env!("OUT_DIR"), "/typed_core.rs"));

#[cfg(test)]
mod audit;
