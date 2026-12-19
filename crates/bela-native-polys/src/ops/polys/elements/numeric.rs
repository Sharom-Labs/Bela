//! The domains' numeric element methods: `abs`, `almosteq`, the integer
//! ring's `log` and `factorial` (and the composite domains' `factorial`),
//! `GF(p).to_int`, and the float fields' `dtype` and `to_rational`.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::atomic::{AtomicUsize, Ordering};

use num_bigint::BigInt;
use num_traits::{One as _, Signed as _, ToPrimitive as _};
use bela_core::bela_mp::mpc::mpc_abs;
use bela_core::bela_mp::mpf::{Rnd, to_float};
use bela_core::{Error, Integer};
use bela_polys::domain::{Coef, Dom};

use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

use super::super::domains::perr;
use super::{A, AB, SELF, out, py_int, this};

const TOLERANCE: &[Param] = &[
    SELF,
    pos("a", Ty::Any),
    pos("b", Ty::Any),
    opt("tolerance", Ty::Any, Lit::None),
];
const ELEMENT: &[Param] = &[SELF, pos("element", Ty::Any)];

/// `method!(STAT, "module", "Class", "name", PARAMS, kernel)`.
macro_rules! method {
    ($stat:ident, $module:literal, $class:literal, $name:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.domains.", $module, ".", $class, ".", $name),
            $class,
            $params,
            Ty::Any,
            $kernel,
        );
    };
}

method!(ABS, "domain", "Domain", "abs", A, abs);
method!(
    ALMOSTEQ, "domain", "Domain", "almosteq", TOLERANCE, almosteq
);
method!(
    REAL_ALMOSTEQ,
    "realfield",
    "RealField",
    "almosteq",
    TOLERANCE,
    almosteq
);
method!(
    COMPLEX_ALMOSTEQ,
    "complexfield",
    "ComplexField",
    "almosteq",
    TOLERANCE,
    almosteq
);
method!(
    INTEGER_LOG,
    "integerring",
    "IntegerRing",
    "log",
    AB,
    int_log
);
method!(
    INTEGER_FACTORIAL,
    "integerring",
    "IntegerRing",
    "factorial",
    A,
    int_factorial
);
method!(
    FRACTION_FIELD_FACTORIAL,
    "fractionfield",
    "FractionField",
    "factorial",
    A,
    composite_factorial
);
method!(
    POLYNOMIAL_RING_NEW,
    "polynomialring",
    "PolynomialRing",
    "new",
    ELEMENT,
    new
);
method!(
    FRACTION_FIELD_NEW,
    "fractionfield",
    "FractionField",
    "new",
    ELEMENT,
    new
);
method!(
    FINITE_FIELD_TO_INT,
    "finitefield",
    "FiniteField",
    "to_int",
    A,
    to_int
);
method!(
    REAL_DTYPE,
    "realfield",
    "RealField",
    "dtype",
    &[SELF, pos("arg", Ty::Any)],
    real_dtype
);
method!(
    COMPLEX_DTYPE,
    "complexfield",
    "ComplexField",
    "dtype",
    &[SELF, pos("x", Ty::Any), opt("y", Ty::Any, Lit::Int(0))],
    complex_dtype
);
method!(
    REAL_TO_RATIONAL,
    "realfield",
    "RealField",
    "to_rational",
    &[
        SELF,
        pos("element", Ty::Any),
        opt("limit", Ty::Any, Lit::Bool(true))
    ],
    to_rational
);

fn type_error(msg: String) -> NativeError {
    NativeError::Core(Error::Type(msg))
}

/// `K.new(element)` of a composite domain, and `RR.dtype(arg)`: `K(element)`.
fn new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let argument = a.value(1);
    let coefficient = elements::new_element(ctx, &k, std::slice::from_ref(&argument))
        .map_err(|error| elements::composite_expression_error(ctx, &k, &argument, error))?;
    Ok(out(&k, coefficient))
}

/// `RR.dtype(arg)`: mpmath's `mpf(arg)`, which takes no rational or
/// Gaussian element.
fn real_dtype(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(1);
    if !matches!(v, Value::Int(_))
        && let Some((dom, coef)) = elements::element_of(ctx, &v)?
        && matches!(dom, Dom::QQ | Dom::ZZ_I | Dom::QQ_I)
    {
        let shown = elements::repr(&crate::value::Element {
            rational_source: Default::default(),
            parent: None,
            dom,
            coef,
        })?;
        return Err(type_error(format!("cannot create mpf from {shown}")));
    }
    new(ctx, a)
}

/// `CC.dtype(x, y=0)`: `x + y*I`.
fn complex_dtype(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let Dom::CC(p) = k else {
        return new(ctx, a);
    };
    if a.given(2).is_none() {
        return new(ctx, a);
    }
    let rr = Dom::RR(p);
    let part = |v: Value| match elements::new_element(ctx, &rr, &[v])? {
        Coef::Real(x, _) => Ok(*x),
        _ => Err(type_error("expected a real number".into())),
    };
    let z = (part(a.value(1))?, part(a.value(2))?);
    Ok(out(&k, Coef::Cplx(Box::new(z), p)))
}

/// `K.abs(a)`: Python's `abs(a)`.
fn abs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    // Domain.abs is the operand's absolute-value protocol, not a conversion
    // into the domain of the receiver. Its own coefficient carriers use
    // the shared numeric implementation (including the canonical name in
    // the unsupported ANP diagnostic); foreign operands use their own slot.
    if !elements::of_type(ctx, &k, &v)?
        && let Some(result) = ctx.host.unary_object("abs", &v)?
    {
        return Ok(result);
    }
    let x = elements::elem(ctx, &v, &k)?;
    Ok(match &x {
        Coef::Cplx(z, p) => {
            let m = mpc_abs(z, *p, Rnd::Nearest)
                .map_err(|_| NativeError::Core(Error::Overflow("abs".into())))?;
            out(&Dom::RR(*p), Coef::Real(Box::new(m), *p))
        }
        // The element types without `__abs__`: every polynomial-like
        // one but the old global ring's `DMP`.
        Coef::GInt(_)
        | Coef::GRat(_)
        | Coef::Poly(_)
        | Coef::BigPoly(_)
        | Coef::Frac(_)
        | Coef::BigFrac(_)
        | Coef::Mod(_)
        | Coef::Alg(_)
            if !matches!(&k, Dom::Agca(r) if matches!(**r, bela_polys::agca::AgcaRing::Global(_))) =>
        {
            return Err(type_error(format!(
                "bad operand type for abs(): '{}'",
                ctx.host.type_name(&v)
            )));
        }
        _ => out(&k, k.abs(&x)),
    })
}

/// `K.almosteq(a, b, tolerance=None)`: equality, or for the float fields
/// mpmath's `almosteq` with both epsilons the tolerance (`2**(4 - prec)`
/// by default).
fn almosteq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let y = elements::elem(ctx, &a.value(2), &k)?;
    let parts = |c: &Coef| -> Option<(f64, f64, i64)> {
        match c {
            Coef::Real(m, p) => Some((to_float(m, Rnd::Nearest), 0.0, *p)),
            Coef::Cplx(z, p) => Some((
                to_float(&z.0, Rnd::Nearest),
                to_float(&z.1, Rnd::Nearest),
                *p,
            )),
            _ => None,
        }
    };
    let (Some((ar, ai, prec)), Some((br, bi, _))) = (parts(&x), parts(&y)) else {
        return Ok(Value::Bool(x == y));
    };
    let eps = match a.value(3) {
        Value::None => 2f64.powi((4 - prec) as i32),
        t => float_of(ctx, &t)?,
    };
    let diff = (ar - br).hypot(ai - bi);
    if diff <= eps {
        return Ok(Value::Bool(true));
    }
    let (abs_a, abs_b) = (ar.hypot(ai), br.hypot(bi));
    Ok(Value::Bool(diff / abs_a.max(abs_b) <= eps))
}

/// Python's `float(v)` of a number.
fn float_of(ctx: &Ctx<'_>, v: &Value) -> Result<f64> {
    match v {
        Value::Float(x) => Ok(*x),
        Value::Int(n) => Ok(n.to_big().to_f64().unwrap_or(f64::INFINITY)),
        Value::Expr(e) => match e.as_number() {
            Some(n) => Ok(n.to_f64()),
            None => Err(type_error("Cannot convert expression to float".into())),
        },
        v => match elements::element_of(ctx, v)? {
            Some((_, Coef::Real(m, _))) => Ok(to_float(&m, Rnd::Nearest)),
            Some((_, Coef::Rat(q))) => Ok(q.to_f64().unwrap_or(f64::NAN)),
            _ => Err(type_error(format!(
                "must be real number, not {}",
                ctx.host.type_name(v)
            ))),
        },
    }
}

/// Python's `math.log(n)` of an integer: the float's logarithm, or for
/// an integer beyond the floats `log(m) + e*log(2)` of `n = m * 2**e`.
fn ln_int(n: &BigInt) -> Result<f64> {
    if !n.is_positive() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "math domain error".into(),
        )));
    }
    match n.to_f64() {
        Some(x) if x.is_finite() => Ok(x.ln()),
        _ => {
            let bits = n.bits();
            let top = (n >> (bits - 64)).to_u64().unwrap_or(u64::MAX);
            let m = top as f64 / 2f64.powi(64);
            Ok(m.ln() + 2f64.ln() * bits as f64)
        }
    }
}

/// `ZZ.log(a, b)`: `int(math.log(int(a), b))`, Python's float logarithm
/// as in SymPy.
fn int_log(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = ln_int(&py_int(ctx, &a.value(1))?.to_big())?;
    let base = match a.value(2) {
        Value::Int(n) => ln_int(&n.to_big())?,
        Value::Bool(b) => ln_int(&BigInt::from(u8::from(b)))?,
        b => {
            let f = float_of(ctx, &b)?;
            if f <= 0.0 {
                return Err(NativeError::Core(Error::InvalidArgument(
                    "math domain error".into(),
                )));
            }
            f.ln()
        }
    };
    if base == 0.0 {
        return Err(NativeError::Core(Error::ZeroDivision(
            "float division by zero".into(),
        )));
    }
    let q = (x / base).trunc();
    let n = BigInt::from(q as i64);
    Ok(out(&k, Coef::Int(n)))
}

/// The largest factorial mpmath has memoized (`150!` once mpmath is
/// imported; at most `MAX_FACTORIAL_CACHE = 1000`).
static IFAC_MEMO_TOP: AtomicUsize = AtomicUsize::new(150);

/// mpmath's pure-Python `ifac(n)` (SymPy's `ZZ.factorial` with Python
/// ground types): `n!`, memoizing up to `1000!`; a negative `n` finds no
/// memo entry, skips the loop and gives the largest memoized factorial.
fn ifac(n: Option<usize>) -> BigInt {
    let n = match n {
        None => IFAC_MEMO_TOP.load(Ordering::Relaxed),
        Some(n) => {
            IFAC_MEMO_TOP.fetch_max(n.min(1000), Ordering::Relaxed);
            n
        }
    };
    let mut f = BigInt::one();
    for i in 2..=n {
        f *= i;
    }
    f
}

fn factorial_of(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    let n = py_int(ctx, v)?.to_big();
    let n = if n.is_negative() {
        None
    } else {
        Some(n.to_usize().ok_or_else(|| {
            NativeError::Core(Error::Overflow(
                "factorial() argument should not exceed 9223372036854775807".into(),
            ))
        })?)
    };
    Ok(ifac(n))
}

/// `ZZ.factorial(a)`.
fn int_factorial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    Ok(out(&k, Coef::Int(factorial_of(ctx, &a.value(1))?)))
}

/// SymPy's class of a ground domain (an `AttributeError`'s subject).
fn class_name(k: &Dom) -> String {
    match k {
        Dom::QQ => "RationalField".into(),
        Dom::FF(_) => "FiniteField".into(),
        Dom::RR(_) => "RealField".into(),
        Dom::CC(_) => "ComplexField".into(),
        Dom::EX(_) => "ExpressionDomain".into(),
        Dom::EXRAW(_) => "ExpressionRawDomain".into(),
        Dom::Alg(_) => "AlgebraicField".into(),
        Dom::ZZ_I => "GaussianIntegerRing".into(),
        Dom::QQ_I => "GaussianRationalField".into(),
        k => k.name(),
    }
}

/// `K.domain.factorial(a)` as an element of the ground domain `k`.
fn ground_factorial(ctx: &Ctx<'_>, k: &Dom, v: &Value) -> Result<Coef> {
    match k {
        Dom::ZZ => Ok(Coef::Int(factorial_of(ctx, v)?)),
        Dom::Frac(r) => {
            let c = ground_factorial(ctx, &r.dom, v)?;
            k.convert_from(&c, &r.dom).map_err(perr)
        }
        Dom::Poly(r) => {
            // SymPy builds the ring's element class of the ground
            // factorial, which reads it as a dictionary of terms.
            ground_factorial(ctx, &r.dom, v)?;
            let ty = if matches!(r.dom, Dom::Frac(_)) {
                "FracElement"
            } else {
                "int"
            };
            Err(type_error(format!("'{ty}' object is not iterable")))
        }
        k => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'factorial'",
            class_name(k)
        )))),
    }
}

/// `K.factorial(a)` of `K[x]` and `K(x)`: `K.dtype(K.domain.factorial(a))`.
fn composite_factorial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    Ok(out(&k, ground_factorial(ctx, &k, &a.value(1))?))
}

/// `GF(p).to_int(a)`: the symmetric (or nonnegative) representative.
fn to_int(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    match (&k, elements::elem(ctx, &a.value(1), &k)?) {
        (Dom::FF(f), Coef::Mod(v)) => Ok(Value::Int(Integer::from(f.to_int(&v)))),
        _ => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'to_int'",
            class_name(&k)
        )))),
    }
}

/// `RR.to_rational(element, limit=True)`: `(p, q)` of the element's
/// exact value, or of its best approximation with a denominator up to
/// the field's limit.
fn to_rational(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    // SymPy reads `element._mpf_`.
    let (Dom::RR(prec), Some((Dom::RR(_), Coef::Real(m, _)))) =
        (&k, elements::element_of(ctx, &v)?)
    else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute '_mpf_'",
            ctx.host.type_name(&v)
        ))));
    };
    let limit = a.truthy(ctx, 2)?;
    let (p, q) =
        bela_polys::floats::to_rational(&m, &bela_polys::floats::max_denom(*prec), limit)
            .map_err(perr)?;
    Ok(Value::Tuple(vec![
        Value::Int(Integer::from(p)),
        Value::Int(Integer::from(q)),
    ]))
}
