//! Symbolic differentiation on the DAG.
//!
//! Every pass visits each distinct node once, so the cost of a derivative is
//! proportional to the DAG size even when the written-out tree is
//! exponentially larger.
//!
//! - [`diff`] is forward mode: one pass per variable.
//!
//! Batched/reverse Jacobian orchestration belongs to the codegen subsystem.

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

/// Nodes in the DAG of `roots` that depend on any of `vars`.
#[doc(hidden)]
pub fn dependents(order: &[Expr], vars: &ExprSet) -> ExprSet {
    let mut dep = ExprSet::default();
    for e in order {
        if vars.contains(e) || e.args().iter().any(|a| dep.contains(a)) {
            dep.insert(e.clone());
        }
    }
    dep
}

/// Validate a scalar differentiation variable for DAG algorithms.
#[doc(hidden)]
pub fn check_var(x: &Expr) -> Result<()> {
    match x.node() {
        Node::Symbol(_) => Ok(()),
        _ => Err(Error::InvalidArgument(format!(
            "can only differentiate with respect to a symbol, not {x}"
        ))),
    }
}

/// `d e / d x`.
pub fn diff(e: &Expr, x: &Expr) -> Result<Expr> {
    Ok(diff_many(std::slice::from_ref(e), x)?.pop().unwrap())
}

/// `d e / d x` for each `e` in `roots`, sharing work between them.
///
/// The fast pass covers the elementary rules. Where a rule would need more
/// (a non-real argument of `Abs`, `re`, `im`, `arg` and the like, a
/// `Piecewise`, a relational, a step function), the whole call falls back to
/// the SymPy-compatible [`Context::derivative`], so the answer is always the
/// one `diff` gives.
pub fn diff_many(roots: &[Expr], x: &Expr) -> Result<Vec<Expr>> {
    check_var(x)?;
    let ctx = x.context();
    ctx.check_all(roots)?;
    let full = || -> Result<Vec<Expr>> {
        roots
            .iter()
            .map(|e| ctx.derivative(e, &[(x.clone(), ctx.one())], true))
            .collect()
    };
    // Scalar DAG partials/adjoints assume multiplication commutes. Share
    // the compatibility engine's ordered rules for noncommuting outputs,
    // including its unevaluated-power policy (#28893).
    if roots.iter().any(|e| !crate::assume::commutes(e)) {
        return full();
    }
    match diff_many_fast(roots, x, &ctx) {
        Err(Error::Unsupported(_)) => full(),
        r => r,
    }
}

/// The forward-mode DAG pass of [`diff_many`]; `Unsupported` where a node
/// needs the full derivative.
fn diff_many_fast(roots: &[Expr], x: &Expr, ctx: &Context) -> Result<Vec<Expr>> {
    let order = post_order(roots);
    let vars: ExprSet = std::iter::once(x.clone()).collect();
    let dep = dependents(&order, &vars);
    let zero = ctx.zero();
    let mut d: ExprMap<Expr> = ExprMap::default();
    for e in order.iter().filter(|e| dep.contains(*e)) {
        let get = |a: &Expr| d.get(a).cloned().unwrap_or_else(|| zero.clone());
        let de = if e == x {
            ctx.one()
        } else {
            derivative(ctx, e, &get, &|a| dep.contains(a))?
        };
        d.insert(e.clone(), de);
    }
    Ok(roots
        .iter()
        .map(|r| d.get(r).cloned().unwrap_or_else(|| zero.clone()))
        .collect())
}

/// Forward-mode derivative of one node, given its arguments' derivatives.
fn derivative(
    ctx: &Context,
    e: &Expr,
    d: &dyn Fn(&Expr) -> Expr,
    depends: &dyn Fn(&Expr) -> bool,
) -> Result<Expr> {
    match e.node() {
        Node::Add(args) => ctx.add(args.iter().filter(|a| depends(a)).map(d)),
        Node::Mul(args) => {
            let mut terms = Vec::new();
            for (i, a) in args.iter().enumerate() {
                if !depends(a) {
                    continue;
                }
                let mut f: Vec<Expr> = Vec::with_capacity(args.len());
                f.extend(
                    args.iter()
                        .enumerate()
                        .filter(|&(j, _)| j != i)
                        .map(|(_, t)| t.clone()),
                );
                f.push(d(a));
                terms.push(ctx.mul(f)?);
            }
            ctx.add(terms)
        }
        Node::Pow([b, x]) => {
            let mut terms = Vec::with_capacity(2);
            if depends(b) {
                terms.push(ctx.mul([pow_partial_base(ctx, b, x)?, d(b)])?);
            }
            if depends(x) {
                terms.push(ctx.mul([pow_partial_exp(ctx, e, b)?, d(x)])?);
            }
            ctx.add(terms)
        }
        Node::Func(f, args) => {
            let mut terms = Vec::with_capacity(args.len());
            for (i, a) in args.iter().enumerate() {
                if depends(a) {
                    terms.push(ctx.mul([func_partial(ctx, *f, args, i)?, d(a)])?);
                }
            }
            ctx.add(terms)
        }
        Node::Apply(h, args) => {
            let mut terms = Vec::with_capacity(args.len());
            for (i, a) in args.iter().enumerate() {
                if depends(a) {
                    terms.push(ctx.mul([apply_partial(ctx, h, args, i)?, d(a)])?);
                }
            }
            ctx.add(terms)
        }
        Node::Compound(k, _) => Err(Error::Unsupported(format!(
            "the fast derivative of {}; use the SymPy-compatible derivative",
            k.name()
        ))),
        // A native object over the variable: its own derivative hook, in
        // the full derivative.
        Node::Opaque(c, _) => Err(Error::Unsupported(format!(
            "the fast derivative of {}",
            c.name()
        ))),
        // Leaves other than the variable itself are constant.
        _ => Ok(ctx.zero()),
    }
}

/// `∂(b**x)/∂b = x * b**(x - 1)`
fn pow_partial_base(ctx: &Context, b: &Expr, x: &Expr) -> Result<Expr> {
    let xm1 = ctx.add([x.clone(), ctx.integer(-1)])?;
    ctx.mul([x.clone(), ctx.pow(b, &xm1)?])
}

/// `∂(b**x)/∂x = b**x * log(b)`, where `e = b**x`.
fn pow_partial_exp(ctx: &Context, e: &Expr, b: &Expr) -> Result<Expr> {
    ctx.mul([e.clone(), ctx.func(Func::Log, std::slice::from_ref(b))?])
}

/// Partial derivative of a user function `h(args)` with respect to
/// `args[i]`, from its `fdiff`.
fn apply_partial(
    ctx: &Context,
    h: &crate::function::FunctionHead,
    args: &[Expr],
    i: usize,
) -> Result<Expr> {
    h.def()
        .and_then(|d| d.fdiff(ctx, args, i))
        .filter(|p| ctx.owns(p))
        .map(Ok)
        .or_else(|| {
            let f = h.base()?;
            Some(func_partial(ctx, f, args, i).map(|r| ctx.rewrap_base_result(h, &r, args)))
        })
        .transpose()?
        .ok_or_else(|| {
            Error::Unsupported(format!(
                "the derivative of {}() (it would be a Derivative, which isn't implemented yet)",
                h.name()
            ))
        })
}

/// Partial derivative of `f(args)` with respect to `args[i]`.
fn func_partial(ctx: &Context, f: Func, args: &[Expr], i: usize) -> Result<Expr> {
    let a = &args[0];
    let one = || ctx.one();
    let neg_one = || ctx.integer(-1);
    let sq = |e: &Expr| ctx.pow(e, &ctx.integer(2));
    // 1/sqrt(1 - a**2)
    let inv_sqrt_one_minus_sq = || -> Result<Expr> {
        let inner = ctx.add([one(), ctx.neg(&sq(a)?)?])?;
        ctx.pow(&inner, &ctx.rational(-1, 2)?)
    };
    let f1 = |g: Func| ctx.func(g, std::slice::from_ref(a));
    // Rules below that only hold for a real argument (`re(a)' = 1` and so
    // on) decline otherwise, so `diff_many` falls back to the full
    // derivative (held `Derivative`s or the re/im forms).
    let real = || crate::assume::ask(a, crate::assume::Fact::ExtendedReal) == Some(true);
    let needs_real = || {
        Error::Unsupported(format!(
            "the fast derivative of {}() of a possibly non-real argument",
            f.name()
        ))
    };
    match f {
        f if f.is_special_fn() || f.is_codegen_fn() || f.is_transform() => {
            let e = ctx.func(f, args)?;
            ctx.function_fdiff(&e, i)
        }
        Func::Sin => f1(Func::Cos),
        Func::Cos => ctx.neg(&f1(Func::Sin)?),
        // SymPy's form: tan(a)**2 + 1
        Func::Tan => ctx.add([sq(&f1(Func::Tan)?)?, one()]),
        Func::Asin => inv_sqrt_one_minus_sq(),
        Func::Acos => ctx.neg(&inv_sqrt_one_minus_sq()?),
        Func::Atan => ctx.pow(&ctx.add([sq(a)?, one()])?, &neg_one()),
        Func::Sinh => f1(Func::Cosh),
        Func::Cosh => f1(Func::Sinh),
        Func::Tanh => ctx.add([one(), ctx.neg(&sq(&f1(Func::Tanh)?)?)?]),
        Func::Exp => f1(Func::Exp),
        Func::Log => ctx.pow(a, &neg_one()),
        // sign(a) for real a; not holomorphic otherwise.
        Func::Abs if real() => f1(Func::Sign),
        Func::Abs => Err(needs_real()),
        Func::Asinh => ctx.pow(&ctx.add([sq(a)?, one()])?, &ctx.rational(-1, 2)?),
        Func::Acosh => {
            // 1/(sqrt(a - 1)*sqrt(a + 1))
            let m = ctx.sqrt(&ctx.add([a.clone(), neg_one()])?)?;
            let p = ctx.sqrt(&ctx.add([a.clone(), one()])?)?;
            ctx.pow(&ctx.mul([m, p])?, &neg_one())
        }
        Func::Atanh => ctx.pow(&ctx.add([one(), ctx.neg(&sq(a)?)?])?, &neg_one()),
        // A commuting scalar is its own transpose.
        Func::Transpose => Ok(one()),
        // For real a: re(a) = conjugate(a) = adjoint(a) = a, im(a) = 0 and
        // arg(a) is piecewise constant (SymPy's re/im formula gives 0 too).
        Func::Re | Func::Conjugate | Func::Adjoint if real() => Ok(one()),
        Func::Im | Func::Arg if real() => Ok(ctx.zero()),
        // sign(a)' = 2*DiracDelta(a) for real a.
        Func::Sign if real() => ctx.mul([ctx.integer(2), f1(Func::DiracDelta)?]),
        Func::Re | Func::Conjugate | Func::Adjoint | Func::Im | Func::Arg | Func::Sign => {
            Err(needs_real())
        }
        // -1 - cot(a)**2
        Func::Cot => ctx.sub(&neg_one(), &sq(&f1(Func::Cot)?)?),
        // -1/sinh(a)**2
        Func::Coth => ctx.neg(&ctx.pow(&f1(Func::Sinh)?, &ctx.integer(-2))?),
        // -1/(1 + a**2)
        Func::Acot => ctx.neg(&ctx.pow(&ctx.add([one(), sq(a)?])?, &neg_one())?),
        // 1/(1 - a**2)
        Func::Acoth => ctx.pow(&ctx.sub(&one(), &sq(a)?)?, &neg_one()),
        // tan(a)*sec(a)
        Func::Sec => ctx.mul([f1(Func::Tan)?, f1(Func::Sec)?]),
        // -cot(a)*csc(a)
        Func::Csc => ctx.mul([neg_one(), f1(Func::Cot)?, f1(Func::Csc)?]),
        // -tanh(a)*sech(a)
        Func::Sech => ctx.mul([neg_one(), f1(Func::Tanh)?, f1(Func::Sech)?]),
        // -coth(a)*csch(a)
        Func::Csch => ctx.mul([neg_one(), f1(Func::Coth)?, f1(Func::Csch)?]),
        // (-)1/(a**2*sqrt(1 - 1/a**2))
        Func::Asec | Func::Acsc => {
            let r = ctx.sqrt(&ctx.sub(&one(), &ctx.pow(a, &ctx.integer(-2))?)?)?;
            let d = ctx.pow(&ctx.mul([sq(a)?, r])?, &neg_one())?;
            if f == Func::Asec { Ok(d) } else { ctx.neg(&d) }
        }
        // Keep principal roots separate: SymPy #30454 fixes a < -1.
        Func::Asech => {
            let root = ctx.sqrt(&ctx.pow(&ctx.add([a.clone(), one()])?, &neg_one())?)?;
            let denominator = ctx.mul([a.clone(), ctx.sqrt(&ctx.sub(&one(), a)?)?])?;
            ctx.div(&ctx.neg(&root)?, &denominator)
        }
        // -1/(a**2*sqrt(1 + 1/a**2))
        Func::Acsch => {
            let r = ctx.sqrt(&ctx.add([one(), ctx.pow(a, &ctx.integer(-2))?])?)?;
            ctx.neg(&ctx.pow(&ctx.mul([sq(a)?, r])?, &neg_one())?)
        }
        // Step functions: zero (or one) only almost everywhere, which would
        // make floor look constant to monotonicity checks. The full
        // derivative keeps them held.
        Func::Floor | Func::Ceiling | Func::Frac => Err(Error::Unsupported(format!(
            "the fast derivative of {}()",
            f.name()
        ))),
        // Mod(p, q) = p - q*floor(p/q) jumps where floor does; the full
        // derivative keeps it held.
        Func::Mod => Err(Error::Unsupported("the fast derivative of Mod()".into())),
        Func::Atan2 => {
            // atan2(y, x): ∂/∂y = x/(x²+y²), ∂/∂x = -y/(x²+y²)
            let (y, x) = (&args[0], &args[1]);
            let inv = ctx.pow(&ctx.add([sq(x)?, sq(y)?])?, &neg_one())?;
            if i == 0 {
                ctx.mul([x.clone(), inv])
            } else {
                ctx.mul([neg_one(), y.clone(), inv])
            }
        }
        Func::Heaviside | Func::DiracDelta if i > 0 => Err(Error::Unsupported(format!(
            "the derivative of {}() in its second argument",
            f.name()
        ))),
        Func::Heaviside => f1(Func::DiracDelta),
        Func::Min | Func::Max => Ok(ctx.minmax_fdiff(f, args, i)),
        Func::Factorial
        | Func::Factorial2
        | Func::Binomial
        | Func::RisingFactorial
        | Func::FallingFactorial
        | Func::Gamma
        | Func::LogGamma
        | Func::Polygamma
        | Func::Zeta
        | Func::Beta
        | Func::Catalan
        | Func::Harmonic
        | Func::Jacobi
        | Func::Gegenbauer
        | Func::ChebyshevT
        | Func::ChebyshevU
        | Func::ChebyshevTRoot
        | Func::ChebyshevURoot
        | Func::Legendre
        | Func::AssocLegendre
        | Func::Hermite
        | Func::HermiteProb
        | Func::Laguerre
        | Func::AssocLaguerre
        | Func::Fibonacci
        | Func::Lucas
        | Func::Tribonacci
        | Func::Bernoulli
        | Func::Bell
        | Func::Euler
        | Func::Genocchi
        | Func::Andre
        | Func::Partition
        | Func::Motzkin
        | Func::Totient
        | Func::ReducedTotient
        | Func::Mobius
        | Func::Primenu
        | Func::Primeomega
        | Func::Primepi
        | Func::DivisorSigma
        | Func::UdivisorSigma
        | Func::LegendreSymbol
        | Func::JacobiSymbol
        | Func::KroneckerSymbol
        | Func::KroneckerDelta => {
            let e = ctx.func(f, args)?;
            ctx.function_fdiff(&e, i)
        }
        Func::Piecewise => Err(Error::Unsupported(
            "the fast derivative of Piecewise".into(),
        )),
        Func::DiracDelta => {
            let k = match args.get(1) {
                Some(k) => ctx.add([k.clone(), one()])?,
                None => one(),
            };
            ctx.func(Func::DiracDelta, &[a.clone(), k])
        }
        _ => unreachable!("special functions are handled above"),
    }
}

/// `∂e/∂args[i]` for each argument that depends on the inputs (`None` otherwise).
#[doc(hidden)]
pub fn local_partials(
    ctx: &Context,
    e: &Expr,
    depends: &dyn Fn(&Expr) -> bool,
) -> Result<Vec<Option<Expr>>> {
    let args = e.args();
    let mut out = Vec::with_capacity(args.len());
    for (i, a) in args.iter().enumerate() {
        if !depends(a) {
            out.push(None);
            continue;
        }
        let p = match e.node() {
            Node::Add(_) => ctx.one(),
            Node::Mul(_) => ctx.mul(
                args.iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i)
                    .map(|(_, t)| t.clone()),
            )?,
            Node::Pow([b, x]) => {
                if i == 0 {
                    pow_partial_base(ctx, b, x)?
                } else {
                    pow_partial_exp(ctx, e, b)?
                }
            }
            Node::Func(f, fargs) => func_partial(ctx, *f, fargs, i)?,
            Node::Apply(h, fargs) => apply_partial(ctx, h, fargs, i)?,
            Node::Compound(k, _) => {
                return Err(Error::Unsupported(format!(
                    "the Jacobian through {}",
                    k.name()
                )));
            }
            Node::Opaque(c, _) => {
                return Err(Error::Unsupported(format!(
                    "the Jacobian through {}",
                    c.name()
                )));
            }
            _ => unreachable!("leaves have no arguments"),
        };
        out.push(Some(p));
    }
    Ok(out)
}
