//! SymPy's per-source conversion methods `K1.from_<K0>(a, K0)`
//! (`IntegerRing.from_QQ`, `PolynomialRing.from_FractionField`, ...): the
//! element of `K1` that the element `a` of `K0` is, or `None` when there
//! is none. One kernel serves every class and source: the engine's
//! `convert_from` decides, as SymPy's `K1.convert_from(a, K0)` does by
//! calling these methods. Each class declares exactly the methods SymPy
//! defines on it; the base `Domain`'s are SymPy's (`None` for the ground
//! types, the ground coefficient of a polynomial, `from_sympy` of an
//! expression).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_polys::domain::{Coef, Dom};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

use super::{out, this};

const K1_A_K0: &[Param] = &[pos("K1", Ty::Any), pos("a", Ty::Any), pos("K0", Ty::Any)];
const K1_A_K0_NONE: &[Param] = &[
    pos("K1", Ty::Any),
    pos("a", Ty::Any),
    opt("K0", Ty::Any, Lit::None),
];
const SELF_ELEMENT_BASE: &[Param] = &[
    pos("self", Ty::Any),
    pos("element", Ty::Any),
    pos("base", Ty::Any),
];
const SELF_A_K0: &[Param] = &[pos("self", Ty::Any), pos("a", Ty::Any), pos("K0", Ty::Any)];

/// `<Class>.from_<name>` statics of one class, parameter shape and kernel:
/// `conversions!("module", "SymPyClass", "Receiver", PARAMS, kernel,
/// [STAT "name", ...])`.
macro_rules! conversions {
    ($module:literal, $class:literal, $recv:literal, $params:expr, $kernel:expr,
     [$($stat:ident $name:literal,)*]) => {
        $(
            pub static $stat: Op = Op::method(
                concat!($recv, ".from_", $name),
                concat!("sympy.polys.domains.", $module, ".", $class, ".from_", $name),
                $recv,
                $params,
                Ty::Any,
                $kernel,
            );
        )*
    };
}

/// The source element and its domain: `a` read as an element of `K0`, or
/// (without a `K0`, or when `a` is another domain's element) as the
/// element it is.
fn source(ctx: &Ctx<'_>, v: &Value, base: &Value) -> Result<Option<(Dom, Coef)>> {
    if let Some(k0) = ctx.domain(base)? {
        if let Some(c) = elements::from_value(ctx, v, &k0)? {
            return Ok(Some((k0, c)));
        }
    }
    Ok(match v {
        Value::Bool(b) => Some((Dom::ZZ, Coef::Int(u8::from(*b).into()))),
        v => elements::element_of(ctx, v)?,
    })
}

/// Resource failures pass through; any other failure is "no conversion".
fn or_none(k: &Dom, r: Result<Coef>) -> Result<Value> {
    match r {
        Ok(c) => Ok(out(k, c)),
        Err(e @ NativeError::Core(Error::Memory | Error::Overflow(_) | Error::ShiftOverflow)) => {
            Err(e)
        }
        Err(_) => Ok(Value::None),
    }
}

/// `K1.from_<K0>(a, K0)`: the conversion, or `None`.
fn from_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let Some((k0, c)) = source(ctx, &a.value(1), &a.value(2))? else {
        return Ok(Value::None);
    };
    or_none(&k, elements::convert_coef(ctx, &c, &k, &k0))
}

/// The new polynomial-ring override only accepts identical generators,
/// or a ground element whose coefficient domain is the target itself.
fn new_from_old_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let Some((k0, c)) = source(ctx, &a.value(1), &a.value(2))? else {
        return Ok(Value::None);
    };
    if let Dom::Poly(target) = &k
        && let Some(bela_polys::agca::AgcaRing::Global(old)) = k0.agca()
        && target.symbols != old.ring.symbols
        && !(old.dom == k && matches!(&c, Coef::Poly(p) if p.is_ground()))
    {
        return Ok(Value::None);
    }
    or_none(&k, elements::convert_coef(ctx, &c, &k, &k0))
}

/// The base `Domain`'s `from_FF`, `from_RealField`, ...: no conversion.
fn no_conversion(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// The base `Domain`'s `from_ExpressionDomain` and
/// `from_ExpressionRawDomain`: `K1.from_sympy` of the expression (its
/// `CoercionFailed` raised).
fn from_expression(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    let e = match source(ctx, &v, &a.value(2))? {
        Some((k0, c)) => Value::Expr(ctx.core.domain_to_sympy(&c, &k0)),
        None => v,
    };
    Ok(out(&k, elements::from_sympy_value(ctx, &e, &k)?))
}

/// The Gaussian domains' `from_ZZ`, `from_QQ`, ...: `K1(a)` (a rational
/// that is not an integer is no `ZZ_I` element: `CoercionFailed`).
fn from_new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    Ok(out(&k, elements::new_element(ctx, &k, &[a.value(1)])?))
}

/// `IntegerRing.from_EX(a, K0)`: `K1.from_sympy(a)` of an `Integer`,
/// `None` of another expression (SymPy reads `a.is_Integer`).
fn from_ex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    match a.value(1) {
        Value::Expr(e) => Ok(match e.as_number() {
            Some(bela_core::Number::Integer(_)) => out(&k, elements::from_sympy(ctx, &e, &k)?),
            _ => Value::None,
        }),
        v => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'is_Integer'",
            ctx.host.type_name(&v)
        )))),
    }
}

/// The domain of the coefficients of a composite domain.
fn ground_of(k: &Dom) -> Option<Dom> {
    match k {
        Dom::Poly(r) | Dom::Frac(r) => Some(r.dom.clone()),
        Dom::Agca(r) => Some(r.ground_dom().clone()),
        _ => None,
    }
}

/// The composite domains' `from_ZZ`, `from_RealField`, ...:
/// `K1(K1.domain.convert(a, K0))`, the ground conversion's failure raised
/// (`CoercionFailed`, or SymPy's `AttributeError` of a ground domain
/// without the method).
fn from_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let (Some(ground), Some(k0)) = (ground_of(&k), ctx.domain(&a.value(2))?) else {
        return from_domain(ctx, a);
    };
    let g = elements::convert_from(ctx, &a.value(1), &ground, &k0)?;
    or_none(&k, elements::convert_coef(ctx, &g, &k, &ground))
}

/// `FractionField.from_QQ`: a rational is the quotient of its numerator
/// and denominator over an integer ground domain, else as
/// [`from_ground`].
fn from_rational(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    if let Some((k0, c)) = source(ctx, &a.value(1), &a.value(2))?
        && let Ok(c) = elements::convert_coef(ctx, &c, &k, &k0)
    {
        return Ok(out(&k, c));
    }
    from_ground(ctx, a)
}

/// The old rings' `from_AlgebraicField`: an element of the ground
/// domain, `None` of any other field.
fn from_same_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    match (ground_of(&k), ctx.domain(&a.value(2))?) {
        (Some(ground), Some(k0)) if ground == k0 => from_domain(ctx, a),
        _ => Ok(Value::None),
    }
}

/// The old rings' `from_PolynomialRing`: a polynomial using a generator
/// the ring lacks raises `GeneratorsError`.
fn from_new_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = from_domain(ctx, a)?;
    if !r.is_none() {
        return Ok(r);
    }
    let k = this(ctx, a)?;
    if let (Dom::Agca(ring), Some(Dom::Poly(r0))) = (&k, ctx.domain(&a.value(2))?) {
        use bela_polys::agca::AgcaRing;
        if let AgcaRing::Global(old) | AgcaRing::Local(old) = &**ring
            && r0.symbols.iter().any(|g| !old.symbols().contains(g))
        {
            return Err(NativeError::Core(Error::Polynomial(
                "GeneratorsError: unable to drop generators".into(),
            )));
        }
    }
    Ok(Value::None)
}

/// The base `Domain`'s `from_GeneralizedPolynomialRing`:
/// `K1.from_FractionField(a, K0)`, which is `None` for the domains
/// without their own.
fn from_local_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    match this(ctx, a)? {
        Dom::EX(_) | Dom::Poly(_) | Dom::Frac(_) | Dom::Agca(_) => from_domain(ctx, a),
        _ => Ok(Value::None),
    }
}

/// A local ring's fraction conversion validates that the denominator is
/// a unit, raising CoercionFailed rather than returning None on failure.
fn local_from_fraction(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let k0 = this_source(ctx, a)?;
    match elements::convert_from(ctx, &a.value(1), &k, &k0) {
        Ok(c) => Ok(out(&k, c)),
        Err(e @ NativeError::Core(Error::Memory | Error::Overflow(_) | Error::ShiftOverflow)) => {
            Err(e)
        }
        Err(e) => {
            if let Some((_, Coef::Frac(f))) = source(ctx, &a.value(1), &a.value(2))? {
                let ground = ground_of(&k0).expect("fraction ground domain");
                let shown = crate::dense_fraction_format::dense_fraction_text(
                    &f.numer.to_dense(),
                    &f.denom.to_dense(),
                    &ground,
                )?;
                Err(elements::coercion_failed(format!(
                    "denominator {shown} not allowed in {}",
                    k.name()
                )))
            } else {
                Err(e)
            }
        }
    }
}

fn this_source(ctx: &Ctx<'_>, a: &Args) -> Result<Dom> {
    ctx.domain(&a.value(2))?
        .ok_or_else(|| NativeError::Core(Error::Type("expected a domain".into())))
}

/// `GaussianIntegerRing.from_GaussianRationalField`:
/// `K1.new(ZZ.convert(a.x), ZZ.convert(a.y))`.
fn from_gaussian_rational(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let Some((k0, c)) = source(ctx, &a.value(1), &a.value(2))? else {
        return Ok(Value::None);
    };
    if let Coef::GRat(g) = &c {
        for part in [&g.0, &g.1] {
            let q = Value::element(&Dom::QQ, Coef::Rat(part.clone()));
            elements::convert(ctx, &q, &Dom::ZZ)?;
        }
    }
    or_none(&k, elements::convert_coef(ctx, &c, &k, &k0))
}

/// `RealField.from_AlgebraicField`:
/// `self.from_sympy(base.to_sympy(element).evalf(self.dps))`.
fn real_from_algebraic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let Some((k0, c)) = source(ctx, &a.value(1), &a.value(2))? else {
        return Ok(Value::None);
    };
    if let Ok(c) = elements::convert_coef(ctx, &c, &k, &k0) {
        return Ok(out(&k, c));
    }
    let dps = match &k {
        Dom::RR(p) | Dom::CC(p) => {
            ((*p as f64 / 3.321_928_094_887_362_6).round() as i64 - 1).max(1)
        }
        _ => 15,
    };
    let e = ctx.core.domain_to_sympy(&c, &k0);
    let op = &crate::ops::basic::EVALF;
    let bound = bind(
        op,
        vec![Value::Expr(e), Value::int(dps)],
        Vec::<(String, Value)>::new(),
    )?;
    let v = op.run(ctx, &bound)?;
    Ok(out(&k, elements::from_sympy_value(ctx, &v, &k)?))
}

conversions!(
    "algebraicfield",
    "AlgebraicField",
    "AlgebraicField",
    K1_A_K0,
    from_domain,
    [
        ALGEBRAICFIELD_FROM_ZZ "ZZ",
        ALGEBRAICFIELD_FROM_ZZ_PYTHON "ZZ_python",
        ALGEBRAICFIELD_FROM_QQ "QQ",
        ALGEBRAICFIELD_FROM_QQ_PYTHON "QQ_python",
        ALGEBRAICFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        ALGEBRAICFIELD_FROM_QQ_GMPY "QQ_gmpy",
        ALGEBRAICFIELD_FROM_REALFIELD "RealField",
    ]
);
conversions!(
    "algebraicfield",
    "AlgebraicField",
    "AlgebraicField",
    K1_A_K0,
    from_expression,
    [
        ALGEBRAICFIELD_FROM_ALGEBRAICFIELD "AlgebraicField",
        ALGEBRAICFIELD_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        ALGEBRAICFIELD_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
    ]
);
conversions!(
    "complexfield",
    "ComplexField",
    "ComplexField",
    SELF_ELEMENT_BASE,
    from_domain,
    [
        COMPLEXFIELD_FROM_ZZ "ZZ",
        COMPLEXFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        COMPLEXFIELD_FROM_ZZ_PYTHON "ZZ_python",
        COMPLEXFIELD_FROM_QQ "QQ",
        COMPLEXFIELD_FROM_QQ_PYTHON "QQ_python",
        COMPLEXFIELD_FROM_QQ_GMPY "QQ_gmpy",
        COMPLEXFIELD_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        COMPLEXFIELD_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        COMPLEXFIELD_FROM_ALGEBRAICFIELD "AlgebraicField",
        COMPLEXFIELD_FROM_REALFIELD "RealField",
        COMPLEXFIELD_FROM_COMPLEXFIELD "ComplexField",
    ]
);
conversions!(
    "domain",
    "Domain",
    "Domain",
    K1_A_K0,
    no_conversion,
    [
        DOMAIN_FROM_FF "FF",
        DOMAIN_FROM_FF_PYTHON "FF_python",
        DOMAIN_FROM_ZZ_PYTHON "ZZ_python",
        DOMAIN_FROM_QQ_PYTHON "QQ_python",
        DOMAIN_FROM_FF_GMPY "FF_gmpy",
        DOMAIN_FROM_ZZ_GMPY "ZZ_gmpy",
        DOMAIN_FROM_QQ_GMPY "QQ_gmpy",
        DOMAIN_FROM_REALFIELD "RealField",
        DOMAIN_FROM_COMPLEXFIELD "ComplexField",
        DOMAIN_FROM_ALGEBRAICFIELD "AlgebraicField",
        DOMAIN_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "domain",
    "Domain",
    "Domain",
    K1_A_K0,
    from_domain,
    [
        DOMAIN_FROM_POLYNOMIALRING "PolynomialRing",
        DOMAIN_FROM_GLOBALPOLYNOMIALRING "GlobalPolynomialRing",
    ]
);
conversions!(
    "domain",
    "Domain",
    "Domain",
    K1_A_K0,
    from_local_ring,
    [
        DOMAIN_FROM_GENERALIZEDPOLYNOMIALRING "GeneralizedPolynomialRing",
    ]
);
conversions!(
    "domain",
    "Domain",
    "Domain",
    K1_A_K0,
    from_expression,
    [
        DOMAIN_FROM_EXPRESSIONDOMAIN "ExpressionDomain",
        DOMAIN_FROM_EXPRESSIONRAWDOMAIN "ExpressionRawDomain",
    ]
);
conversions!(
    "expressiondomain",
    "ExpressionDomain",
    "ExpressionDomain",
    K1_A_K0,
    from_domain,
    [
        EXPRESSIONDOMAIN_FROM_ZZ "ZZ",
        EXPRESSIONDOMAIN_FROM_ZZ_PYTHON "ZZ_python",
        EXPRESSIONDOMAIN_FROM_QQ "QQ",
        EXPRESSIONDOMAIN_FROM_QQ_PYTHON "QQ_python",
        EXPRESSIONDOMAIN_FROM_ZZ_GMPY "ZZ_gmpy",
        EXPRESSIONDOMAIN_FROM_QQ_GMPY "QQ_gmpy",
        EXPRESSIONDOMAIN_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        EXPRESSIONDOMAIN_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        EXPRESSIONDOMAIN_FROM_ALGEBRAICFIELD "AlgebraicField",
        EXPRESSIONDOMAIN_FROM_REALFIELD "RealField",
        EXPRESSIONDOMAIN_FROM_COMPLEXFIELD "ComplexField",
        EXPRESSIONDOMAIN_FROM_POLYNOMIALRING "PolynomialRing",
        EXPRESSIONDOMAIN_FROM_FRACTIONFIELD "FractionField",
        EXPRESSIONDOMAIN_FROM_EXPRESSIONDOMAIN "ExpressionDomain",
    ]
);
conversions!(
    "finitefield",
    "FiniteField",
    "FiniteField",
    K1_A_K0_NONE,
    from_domain,
    [
        FINITEFIELD_FROM_FF "FF",
        FINITEFIELD_FROM_FF_PYTHON "FF_python",
        FINITEFIELD_FROM_ZZ "ZZ",
        FINITEFIELD_FROM_ZZ_PYTHON "ZZ_python",
        FINITEFIELD_FROM_QQ "QQ",
        FINITEFIELD_FROM_QQ_PYTHON "QQ_python",
        FINITEFIELD_FROM_FF_GMPY "FF_gmpy",
        FINITEFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        FINITEFIELD_FROM_QQ_GMPY "QQ_gmpy",
    ]
);
conversions!(
    "finitefield",
    "FiniteField",
    "FiniteField",
    K1_A_K0,
    from_domain,
    [
        FINITEFIELD_FROM_REALFIELD "RealField",
    ]
);
conversions!(
    "fractionfield",
    "FractionField",
    "FractionField",
    K1_A_K0,
    from_domain,
    [
        FRACTIONFIELD_FROM_POLYNOMIALRING "PolynomialRing",
        FRACTIONFIELD_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "fractionfield",
    "FractionField",
    "FractionField",
    K1_A_K0,
    from_ground,
    [
        FRACTIONFIELD_FROM_ZZ "ZZ",
        FRACTIONFIELD_FROM_ZZ_PYTHON "ZZ_python",
        FRACTIONFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        FRACTIONFIELD_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        FRACTIONFIELD_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        FRACTIONFIELD_FROM_REALFIELD "RealField",
        FRACTIONFIELD_FROM_COMPLEXFIELD "ComplexField",
        FRACTIONFIELD_FROM_ALGEBRAICFIELD "AlgebraicField",
    ]
);
conversions!(
    "fractionfield",
    "FractionField",
    "FractionField",
    K1_A_K0,
    from_rational,
    [
        FRACTIONFIELD_FROM_QQ "QQ",
        FRACTIONFIELD_FROM_QQ_PYTHON "QQ_python",
        FRACTIONFIELD_FROM_QQ_GMPY "QQ_gmpy",
    ]
);
conversions!(
    "gaussiandomains",
    "GaussianDomain",
    "GaussianDomain",
    K1_A_K0,
    from_new,
    [
        GAUSSIANDOMAIN_FROM_ZZ_GMPY "ZZ_gmpy",
        GAUSSIANDOMAIN_FROM_ZZ "ZZ",
        GAUSSIANDOMAIN_FROM_ZZ_PYTHON "ZZ_python",
        GAUSSIANDOMAIN_FROM_QQ "QQ",
        GAUSSIANDOMAIN_FROM_QQ_GMPY "QQ_gmpy",
        GAUSSIANDOMAIN_FROM_QQ_PYTHON "QQ_python",
    ]
);
conversions!(
    "gaussiandomains",
    "GaussianDomain",
    "GaussianDomain",
    K1_A_K0,
    from_domain,
    [
        GAUSSIANDOMAIN_FROM_ALGEBRAICFIELD "AlgebraicField",
    ]
);
conversions!(
    "gaussiandomains",
    "GaussianIntegerRing",
    "GaussianIntegerRing",
    K1_A_K0,
    from_domain,
    [
        GAUSSIANINTEGERRING_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
    ]
);
conversions!(
    "gaussiandomains",
    "GaussianIntegerRing",
    "GaussianIntegerRing",
    K1_A_K0,
    from_gaussian_rational,
    [
        GAUSSIANINTEGERRING_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
    ]
);
conversions!(
    "gaussiandomains",
    "GaussianRationalField",
    "GaussianRationalField",
    K1_A_K0,
    from_domain,
    [
        GAUSSIANRATIONALFIELD_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        GAUSSIANRATIONALFIELD_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        GAUSSIANRATIONALFIELD_FROM_COMPLEXFIELD "ComplexField",
    ]
);
conversions!(
    "integerring",
    "IntegerRing",
    "IntegerRing",
    K1_A_K0,
    from_domain,
    [
        INTEGERRING_FROM_ALGEBRAICFIELD "AlgebraicField",
        INTEGERRING_FROM_FF "FF",
        INTEGERRING_FROM_FF_PYTHON "FF_python",
        INTEGERRING_FROM_ZZ "ZZ",
        INTEGERRING_FROM_ZZ_PYTHON "ZZ_python",
        INTEGERRING_FROM_QQ "QQ",
        INTEGERRING_FROM_QQ_PYTHON "QQ_python",
        INTEGERRING_FROM_FF_GMPY "FF_gmpy",
        INTEGERRING_FROM_ZZ_GMPY "ZZ_gmpy",
        INTEGERRING_FROM_QQ_GMPY "QQ_gmpy",
        INTEGERRING_FROM_REALFIELD "RealField",
        INTEGERRING_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
    ]
);
conversions!(
    "integerring",
    "IntegerRing",
    "IntegerRing",
    K1_A_K0,
    from_ex,
    [
        INTEGERRING_FROM_EX "EX",
    ]
);
conversions!(
    "old_fractionfield",
    "FractionField",
    "OldFractionField",
    K1_A_K0,
    from_ground,
    [
        OLDFRACTIONFIELD_FROM_ZZ "ZZ",
        OLDFRACTIONFIELD_FROM_ZZ_PYTHON "ZZ_python",
        OLDFRACTIONFIELD_FROM_QQ_PYTHON "QQ_python",
        OLDFRACTIONFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        OLDFRACTIONFIELD_FROM_QQ_GMPY "QQ_gmpy",
        OLDFRACTIONFIELD_FROM_REALFIELD "RealField",
    ]
);
conversions!(
    "old_fractionfield",
    "FractionField",
    "OldFractionField",
    K1_A_K0,
    from_domain,
    [
        OLDFRACTIONFIELD_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "old_polynomialring",
    "PolynomialRingBase",
    "PolynomialRingBase",
    K1_A_K0,
    from_ground,
    [
        POLYNOMIALRINGBASE_FROM_ZZ "ZZ",
        POLYNOMIALRINGBASE_FROM_ZZ_PYTHON "ZZ_python",
        POLYNOMIALRINGBASE_FROM_QQ "QQ",
        POLYNOMIALRINGBASE_FROM_QQ_PYTHON "QQ_python",
        POLYNOMIALRINGBASE_FROM_ZZ_GMPY "ZZ_gmpy",
        POLYNOMIALRINGBASE_FROM_QQ_GMPY "QQ_gmpy",
        POLYNOMIALRINGBASE_FROM_REALFIELD "RealField",
    ]
);
conversions!(
    "old_polynomialring",
    "PolynomialRingBase",
    "PolynomialRingBase",
    K1_A_K0,
    from_same_ground,
    [
        POLYNOMIALRINGBASE_FROM_ALGEBRAICFIELD "AlgebraicField",
    ]
);
conversions!(
    "old_polynomialring",
    "PolynomialRingBase",
    "PolynomialRingBase",
    K1_A_K0,
    from_new_ring,
    [
        POLYNOMIALRINGBASE_FROM_POLYNOMIALRING "PolynomialRing",
    ]
);
conversions!(
    "old_polynomialring",
    "GlobalPolynomialRing",
    "GlobalPolynomialRing",
    K1_A_K0,
    from_domain,
    [
        GLOBALPOLYNOMIALRING_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "old_polynomialring",
    "GeneralizedPolynomialRing",
    "GeneralizedPolynomialRing",
    K1_A_K0,
    local_from_fraction,
    [
        GENERALIZEDPOLYNOMIALRING_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "polynomialring",
    "PolynomialRing",
    "PolynomialRing",
    K1_A_K0,
    from_ground,
    [
        POLYNOMIALRING_FROM_ZZ "ZZ",
        POLYNOMIALRING_FROM_ZZ_PYTHON "ZZ_python",
        POLYNOMIALRING_FROM_QQ "QQ",
        POLYNOMIALRING_FROM_QQ_PYTHON "QQ_python",
        POLYNOMIALRING_FROM_ZZ_GMPY "ZZ_gmpy",
        POLYNOMIALRING_FROM_QQ_GMPY "QQ_gmpy",
        POLYNOMIALRING_FROM_GAUSSIANINTEGERRING "GaussianIntegerRing",
        POLYNOMIALRING_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        POLYNOMIALRING_FROM_REALFIELD "RealField",
        POLYNOMIALRING_FROM_COMPLEXFIELD "ComplexField",
        POLYNOMIALRING_FROM_ALGEBRAICFIELD "AlgebraicField",
    ]
);
conversions!(
    "polynomialring",
    "PolynomialRing",
    "PolynomialRing",
    K1_A_K0,
    from_domain,
    [
        POLYNOMIALRING_FROM_POLYNOMIALRING "PolynomialRing",
        POLYNOMIALRING_FROM_FRACTIONFIELD "FractionField",
    ]
);
conversions!(
    "quotientring",
    "QuotientRing",
    "QuotientRing",
    K1_A_K0,
    from_domain,
    [
        QUOTIENTRING_FROM_ZZ "ZZ",
    ]
);
conversions!(
    "quotientring",
    "QuotientRing",
    "QuotientRing",
    SELF_A_K0,
    from_domain,
    [
        QUOTIENTRING_FROM_QUOTIENTRING "QuotientRing",
    ]
);
conversions!(
    "rationalfield",
    "RationalField",
    "RationalField",
    K1_A_K0,
    from_domain,
    [
        RATIONALFIELD_FROM_ALGEBRAICFIELD "AlgebraicField",
        RATIONALFIELD_FROM_ZZ "ZZ",
        RATIONALFIELD_FROM_ZZ_PYTHON "ZZ_python",
        RATIONALFIELD_FROM_QQ "QQ",
        RATIONALFIELD_FROM_QQ_PYTHON "QQ_python",
        RATIONALFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        RATIONALFIELD_FROM_QQ_GMPY "QQ_gmpy",
        RATIONALFIELD_FROM_GAUSSIANRATIONALFIELD "GaussianRationalField",
        RATIONALFIELD_FROM_REALFIELD "RealField",
    ]
);
conversions!(
    "realfield",
    "RealField",
    "RealField",
    SELF_ELEMENT_BASE,
    from_domain,
    [
        REALFIELD_FROM_ZZ "ZZ",
        REALFIELD_FROM_ZZ_PYTHON "ZZ_python",
        REALFIELD_FROM_ZZ_GMPY "ZZ_gmpy",
        REALFIELD_FROM_QQ "QQ",
        REALFIELD_FROM_QQ_PYTHON "QQ_python",
        REALFIELD_FROM_QQ_GMPY "QQ_gmpy",
        REALFIELD_FROM_REALFIELD "RealField",
        REALFIELD_FROM_COMPLEXFIELD "ComplexField",
    ]
);
conversions!(
    "realfield",
    "RealField",
    "RealField",
    SELF_ELEMENT_BASE,
    real_from_algebraic,
    [
        REALFIELD_FROM_ALGEBRAICFIELD "AlgebraicField",
    ]
);

conversions!("old_polynomialring", "PolynomialRingBase", "PolynomialRingBase", K1_A_K0, from_domain, [POLYNOMIALRINGBASE_FROM_GLOBALPOLYNOMIALRING "GlobalPolynomialRing",]);
conversions!("old_fractionfield", "FractionField", "OldFractionField", K1_A_K0, from_domain, [OLDFRACTIONFIELD_FROM_GLOBALPOLYNOMIALRING "GlobalPolynomialRing",]);
conversions!("polynomialring", "PolynomialRing", "PolynomialRing", K1_A_K0, new_from_old_ring, [POLYNOMIALRING_FROM_GLOBALPOLYNOMIALRING "GlobalPolynomialRing",]);
