//! Sparse polynomial operations on the engine-owned coefficient records.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Ty, pos, varargs};
use crate::ops::polys::dense::perr;
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    rings::SPoly,
};

pub use crate::ops::polys::sparse_element_general14::{
    coefficient_carrier as carrier, machine_polynomial as small,
};
pub fn output(p: SPoly) -> Value {
    Value::element(&Dom::Poly(p.ring.clone()), Coef::Poly(Arc::new(p)))
}
fn pair(p: SPoly, q: SPoly) -> Value {
    Value::Tuple(vec![output(p), output(q)])
}
fn arg(c: &Ctx<'_>, a: &Args, i: usize) -> Result<Arc<SPoly>> {
    small(c, &a.value(i))
}

macro_rules! binary {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("PolyElement.", $name),
            concat!("sympy.polys.rings.PolyElement.", $name),
            "PolyElement",
            &[pos("self", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |c, a| {
                let f = arg(c, a, 0)?;
                let g = arg(c, a, 1)?;
                let value: Result<Value> = ($body)(&f, &g);
                crate::elements::publication::result(c, value?)
            },
        )
        .borrow_objects();
    };
}
pub static GCD: Op = Op::method(
    "PolyElement.gcd",
    "sympy.polys.rings.PolyElement.gcd",
    "PolyElement",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |c, a| {
        let receiver = a.value(0);
        if super::slim_po3_publish::source_instance(c, &receiver)? {
            let cofactors = crate::object::attr::call(c, &receiver, "cofactors", vec![a.value(1)])?;
            crate::object::slot::get_item(c, &cofactors, &Value::int(0))
        } else {
            let f = arg(c, a, 0)?;
            let g = arg(c, a, 1)?;
            Ok(output(f.gcd(&g).map_err(perr)?))
        }
    },
)
.borrow_objects();
binary!(LCM, "lcm", |f: &SPoly, g: &SPoly| Ok(output(
    f.lcm(g).map_err(perr)?
)));
pub static COFACTORS: Op = Op::method(
    "PolyElement.cofactors",
    "sympy.polys.rings.PolyElement.cofactors",
    "PolyElement",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |c, a| {
        let receiver = a.value(0);
        if super::slim_po3_publish::source_instance(c, &receiver)? {
            return super::slim_po3_cofactors::cofactors(c, &receiver, &a.value(1));
        }
        let f = arg(c, a, 0)?;
        let g = arg(c, a, 1)?;
        let (h, cff, cfg) = f.cofactors(&g).map_err(perr)?;
        Ok(Value::Tuple(vec![output(h), output(cff), output(cfg)]))
    },
)
.borrow_objects();
binary!(CANCEL, "cancel", |f: &SPoly, g: &SPoly| {
    let (p, q) = f.cancel(g).map_err(perr)?;
    Ok(pair(p, q))
});
/// Equality retains the old zero/truth protocol and constant-coefficient
/// comparison order, including the nonconstant single-term None comparison.
pub fn equal(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<bool> {
    let Some((Dom::Poly(ring), coefficient)) = carrier(c, this)? else {
        return Err(Error::Type("expected a PolyElement".into()).into());
    };
    if let Some((Dom::Poly(other_ring), other_coefficient)) = carrier(c, other)?
        && ring == other_ring
    {
        return Ok(coefficient == other_coefficient);
    }
    if !c.host.truthy(other)? {
        return Ok(coefficient.is_zero());
    }
    let Coef::Poly(p) = coefficient else {
        return Ok(false);
    };
    if p.terms.len() > 1 {
        return Ok(false);
    }
    let value = p
        .terms
        .get(&ring.zero_monom())
        .map(|a| Value::element(&ring.dom, a.clone()))
        .unwrap_or(Value::None);
    c.host.eq(&value, other)
}
pub fn equal_protocol(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<bool> {
    if c.host.overrides(this, "__eq__") {
        c.host.eq(this, other)
    } else {
        equal(c, this, other)
    }
}
pub static EQUAL: Op = Op::function(
    "_slim_po3_poly_eq",
    "sympy_bela._runtime.po3.slim_po3_poly_eq",
    &[pos("self", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(equal(c, &a.value(0), &a.value(1))?)),
)
.borrow_objects();

// Append to slim_po3_sparse.rs after the first installed checkpoint.
#[derive(Clone, Copy)]
pub enum Predicate {
    Squarefree,
    Irreducible,
    Cyclotomic,
}
pub fn predicate(p: &SPoly, which: Predicate) -> Result<bool> {
    use bela_polys::factorization as ft;
    use bela_polys::{densebasic::Dmp, sqfreetools as sq};
    if matches!(which, Predicate::Cyclotomic) {
        if p.ring.ngens() != 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: cyclotomic polynomial".into(),
            )
            .into());
        }
        let Dmp::L(f) = p.to_dense() else {
            unreachable!("univariate polynomial")
        };
        return ft::dup_cyclotomic_p(&f, &p.ring.dom, false).map_err(perr);
    }
    if p.ring.ngens() == 0 {
        return Ok(true);
    }
    let u = p.ring.ngens().saturating_sub(1);
    match which {
        Predicate::Squarefree => sq::dmp_sqf_p(&p.to_dense(), u, &p.ring.dom).map_err(perr),
        Predicate::Irreducible => {
            ft::dmp_irreducible_p(&p.to_dense(), u, &p.ring.dom).map_err(perr)
        }
        Predicate::Cyclotomic => unreachable!(),
    }
}
macro_rules! property {
    ($id:ident, $name:literal, $predicate:ident) => {
        pub static $id: Op = Op::function(
            concat!("_slim_po3_", $name),
            concat!("sympy_bela._runtime.po3.", $name, ".fget"),
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| {
                Ok(Value::Bool(predicate(
                    arg(c, a, 0)?.as_ref(),
                    Predicate::$predicate,
                )?))
            },
        )
        .borrow_objects();
    };
}
property!(SQUAREFREE, "is_squarefree", Squarefree);
property!(IRREDUCIBLE, "is_irreducible", Irreducible);
property!(CYCLOTOMIC, "is_cyclotomic", Cyclotomic);
fn divisors(c: &Ctx<'_>, value: &Value) -> Result<(Vec<SPoly>, bool)> {
    if matches!(
        carrier(c, value)?,
        Some((_, Coef::Poly(_) | Coef::BigPoly(_)))
    ) {
        return Ok((vec![(*small(c, value)?).clone()], true));
    }
    let iterator = crate::object::iter::of(c, value)?;
    let mut result = Vec::new();
    while let Some(v) = c.host.next_object(&iterator)? {
        let polynomial = match carrier(c, &v)? {
            Some((_, Coef::Poly(p))) => p,
            Some((_, Coef::BigPoly(_))) => {
                return Err(Error::NotImplemented(
                    "this polynomial operation requires machine-word exponents".into(),
                )
                .into());
            }
            _ => {
                return Err(Error::Type(format!(
                    "'{}' object is not an instance of 'PolyElement'",
                    c.host.type_name(&v)
                ))
                .into());
            }
        };
        result.push((*polynomial).clone());
    }
    Ok((result, false))
}
fn divide(c: &Ctx<'_>, p: &SPoly, divisor: &Value) -> Result<(Value, SPoly)> {
    let (divisors, single) = divisors(c, divisor)?;
    if divisors.iter().any(SPoly::is_zero) {
        return Err(Error::ZeroDivision("polynomial division".into()).into());
    }
    let (quotients, remainder) = p.div_many(&divisors).map_err(perr)?;
    let quotient = if single {
        output(
            quotients
                .into_iter()
                .next()
                .unwrap_or_else(|| SPoly::zero(&p.ring)),
        )
    } else {
        Value::List(quotients.into_iter().map(output).collect())
    };
    Ok((quotient, remainder))
}
// Source slots delegate to these live public methods. A source dictionary
// can contain arbitrary-precision exponents even when its view is not an
// intrinsic BigPoly carrier. Preserve the wide division supported by the
// former arithmetic slots without altering intrinsic method restrictions.
fn wide_source_keys(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    // Inspect only builtin storage/primitive tuple metadata: no .items(),
    // .ring or coefficient conversion callbacks as a speculative probe.
    let shared = match value {
        Value::Shared(_) => value.clone(),
        _ => c
            .host
            .shared_object(value)?
            .map(Value::Shared)
            .unwrap_or_else(|| value.clone()),
    };
    let base = crate::object::instance::base(&shared)?.unwrap_or(shared);
    let Some(iterator) = c.host.builtin_dict_iterator(&base)? else {
        return Ok(false);
    };
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [key, _] = crate::ops::polys::ddm_object10::unpack_shape(c, &pair)?;
        if let Some(exponents) = c.host.exact_integer_tuple(&key)?
            && exponents.iter().any(|n| match n {
                // Avoid allocating BigInts for every ordinary monomial we
                // inspect before dispatching to the machine-word kernel.
                bela_core::Integer::Small(n) => {
                    u64::try_from(*n).is_ok_and(|n| n > bela_polys::rings::big::MAX_EXPONENT)
                }
                bela_core::Integer::Big(n) => {
                    **n > num_bigint::BigInt::from(bela_polys::rings::big::MAX_EXPONENT)
                }
            })
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn wide_source_division(
    c: &Ctx<'_>,
    this: &Value,
    divisor: &Value,
    method: &str,
) -> Result<Option<Value>> {
    let Some((domain @ Dom::Poly(_), f)) = carrier(c, this)? else {
        return Ok(None);
    };
    let Some((Dom::Poly(_), g)) = carrier(c, divisor)? else {
        return Ok(None);
    };
    if !bela_polys::domain::wide::is_wide(&f) && !bela_polys::domain::wide::is_wide(&g) {
        return Ok(None);
    }
    let (q, r) = bela_polys::domain::wide::polynomial(&f)
        .div(&bela_polys::domain::wide::polynomial(&g))
        .map_err(perr)?;
    if method == "exquo" && !r.is_zero() {
        return Err(perr(bela_polys::domain::PolyError::ExactQuotientFailed));
    }
    let make = |poly| Value::element(&domain, bela_polys::domain::wide::pack_polynomial(poly));
    Ok(Some(match method {
        "div" => Value::Tuple(vec![make(q), make(r)]),
        "rem" => make(r),
        _ => make(q),
    }))
}
macro_rules! division {
    ($id:ident, $name:literal, $parameter:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("PolyElement.", $name),
            concat!("sympy.polys.rings.PolyElement.", $name),
            "PolyElement",
            &[pos("self", Ty::Any), pos($parameter, Ty::Any)],
            Ty::Any,
            |c, a| {
                let receiver = a.value(0);
                let divisor = a.value(1);
                if super::slim_po3_publish::source_instance(c, &receiver)?
                    && (wide_source_keys(c, &receiver)? || wide_source_keys(c, &divisor)?)
                    && let Some(value) = wide_source_division(c, &receiver, &divisor, $name)?
                {
                    return crate::elements::publication::result(c, value);
                }
                let f = arg(c, a, 0)?;
                let value: Result<Value> = ($body)(c, &f, &divisor);
                crate::elements::publication::result(c, value?)
            },
        )
        .borrow_objects();
    };
}
division!(
    DIVISION,
    "div",
    "fv",
    |c: &Ctx<'_>, p: &SPoly, d: &Value| {
        let (q, r) = divide(c, p, d)?;
        Ok(Value::Tuple(vec![q, output(r)]))
    }
);
division!(
    REMAINDER,
    "rem",
    "g",
    |c: &Ctx<'_>, p: &SPoly, d: &Value| {
        let (divisors, _) = divisors(c, d)?;
        Ok(output(p.rem_many(&divisors).map_err(perr)?))
    }
);
division!(QUOTIENT, "quo", "g", |c: &Ctx<'_>, p: &SPoly, d: &Value| {
    Ok(divide(c, p, d)?.0)
});
division!(
    EXACT_QUOTIENT,
    "exquo",
    "g",
    |c: &Ctx<'_>, p: &SPoly, d: &Value| {
        let (q, r) = divide(c, p, d)?;
        if !r.is_zero() {
            return Err(Error::Polynomial(format!(
                "ExactQuotientFailed: {} does not divide {}",
                c.host.to_str(d)?,
                super::slim_po3_printing::small(c, p)?
            ))
            .into());
        }
        Ok(q)
    }
);
crate::register_ops! {
    GCD,
    LCM,
    COFACTORS,
    CANCEL,
    EQUAL,
    SQUAREFREE,
    IRREDUCIBLE,
    CYCLOTOMIC,
    DIVISION,
    REMAINDER,
    QUOTIENT,
    EXACT_QUOTIENT,
    POLYELEMENT_DEFLATE,
    POLYELEMENT_INFLATE,
}

/// Variadic sparse deflation, retaining the installed binding signature.
pub static POLYELEMENT_DEFLATE: Op = Op::method(
    "PolyElement.deflate",
    "sympy.polys.rings.PolyElement.deflate",
    "PolyElement",
    &[pos("self", Ty::Any), varargs("g", Ty::Any)],
    Ty::Any,
    polyelement_deflate,
)
.published_signature("(self, /, *g)")
.borrow_objects();

fn polyelement_deflate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    if super::slim_po3_publish::source_instance(c, &receiver)? {
        for value in &a.varargs {
            let shared = match value {
                Value::Shared(shared) => Some(shared.clone()),
                _ => c.host.shared_object(value)?,
            };
            let valid = if let Some(shared) = shared {
                let value = Value::Shared(shared.clone());
                if let Some(state) = crate::object::instance::of(&value) {
                    crate::object::instance::spec(&state)?.key == "sympy.polys.rings.PolyElement"
                } else if let Some(owner) =
                    shared.typed::<crate::ops::polys::element_state::Owner>()
                {
                    matches!(
                        crate::ops::polys::element_state::snapshot(&owner)?.0,
                        Dom::Poly(_)
                    )
                } else {
                    false
                }
            } else {
                match &(value) {
                    Value::Payload(__n16_payload_0)
                        if crate::models::transport::ELEM
                            .borrow(&__n16_payload_0)
                            .is_some()
                            && {
                                let element = crate::models::transport::ELEM
                                    .borrow(&__n16_payload_0)
                                    .expect("checked descriptor");
                                matches!(element.dom, Dom::Poly(_))
                            } =>
                    {
                        let _ = crate::models::transport::ELEM
                            .borrow(&__n16_payload_0)
                            .expect("checked descriptor");
                        true
                    }
                    _ => false,
                }
            };
            if !valid {
                return Err(Error::Type(format!(
                    "'{}' object is not an instance of 'PolyElement'",
                    c.host.type_name(value)
                ))
                .into());
            }
        }
        return source_deflate(c, &receiver, &a.varargs);
    }
    let first = small(c, &receiver)?;
    let mut others = Vec::with_capacity(a.varargs.len());
    for value in &a.varargs {
        match carrier(c, value)? {
            Some((_, Coef::Poly(poly))) => others.push((*poly).clone()),
            Some((_, Coef::BigPoly(_))) => {
                return Err(Error::NotImplemented(
                    "this polynomial operation requires machine-word exponents".into(),
                )
                .into());
            }
            _ => {
                return Err(Error::Type(format!(
                    "'{}' object is not an instance of 'PolyElement'",
                    c.host.type_name(value)
                ))
                .into());
            }
        }
    }
    let (divisors, deflated) = first.deflate_many(&others);
    let polynomials = deflated.into_iter().map(output).collect();
    Ok(Value::Tuple(vec![
        Value::Tuple(
            divisors
                .into_iter()
                .map(|n| Value::int_u64(n as u64))
                .collect(),
        ),
        Value::List(polynomials),
    ]))
}

/// Source-layout deflation is an object program, not a coefficient snapshot:
/// iteration hooks, a live ngens write, igcd replacement and ring.zero all
/// remain visible in their source order.
fn source_deflate(c: &Ctx<'_>, first: &Value, others: &[Value]) -> Result<Value> {
    use crate::object::{attr, base, compare, iter, list, slot};
    use num_traits::ToPrimitive;
    let ring = attr::get(c, first, "ring")?;
    let polys = std::iter::once(first.clone())
        .chain(others.iter().cloned())
        .collect::<Vec<_>>();
    let ngens = attr::get(c, &ring, "ngens")?;
    let count = c
        .host
        .index_integer(&ngens)?
        .to_big()
        .to_isize()
        .ok_or_else(|| Error::Overflow("cannot fit 'int' into an index-sized integer".into()))?;
    let mut divisors = vec![Value::int(0); count.max(0) as usize];
    for poly in &polys {
        let monomials = iter::of(c, &attr::call(c, poly, "itermonoms", vec![])?)?;
        while let Some(monomial) = c.host.next_object(&monomials)? {
            let exponents = iter::of(c, &monomial)?;
            let mut index = 0;
            while let Some(exponent) = c.host.next_object(&exponents)? {
                let old = divisors
                    .get(index)
                    .cloned()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                // Resolve inside the loop: an override may replace the global
                // while a previous call is running. The default is a shared
                // native operation, never a frontend mathematical fallback.
                let gcd =
                    base::global_value(c, "sympy.polys.rings", "igcd", Value::Builtin("igcd"))?;
                divisors[index] = base::construct(c, &gcd, vec![old, exponent], vec![])?;
                index += 1;
            }
        }
    }
    for divisor in &mut divisors {
        if !c.host.truthy(divisor)? {
            *divisor = Value::int(1);
        }
    }
    let mut unchanged = true;
    for divisor in &divisors {
        if !compare::equal(c, divisor, &Value::int(1))? {
            unchanged = false;
            break;
        }
    }
    let result = if unchanged {
        polys
    } else {
        let mut result = Vec::new();
        for poly in polys {
            let output = attr::get(c, &ring, "zero")?;
            let terms = iter::of(c, &attr::call(c, &poly, "iterterms", vec![])?)?;
            while let Some(term) = c.host.next_object(&terms)? {
                let [monomial, coefficient] =
                    crate::ops::polys::sparse_element_general14::unpack_pair(c, &term)?;
                let exponents = iter::of(c, &monomial)?;
                let mut deflated = Vec::new();
                // Python zip consumes the next exponent before discovering
                // that the finite divisor tuple is exhausted.
                let mut index = 0;
                while let Some(exponent) = c.host.next_object(&exponents)? {
                    let Some(divisor) = divisors.get(index) else {
                        break;
                    };
                    deflated.push(crate::raw_ops::floor_divide(c, &exponent, divisor)?);
                    index += 1;
                }
                slot::set_item(c, &output, Value::Tuple(deflated), coefficient)?;
            }
            result.push(output);
        }
        result
    };
    Ok(Value::Tuple(vec![
        Value::Tuple(divisors),
        Value::Shared(list::new(result).object()),
    ]))
}

/// `inflate(f, J)`
pub static POLYELEMENT_INFLATE: Op = Op::method(
    "PolyElement.inflate",
    "sympy.polys.rings.PolyElement.inflate",
    "PolyElement",
    &[pos("self", Ty::Any), pos("j", Ty::Any)],
    Ty::Any,
    polyelement_inflate,
)
.published_signature("(self, /, j)")
.borrow_objects();

fn polyelement_inflate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use num_traits::{Signed, ToPrimitive};
    let receiver = a.value(0);
    let multipliers = a.value(1);
    if super::slim_po3_publish::source_instance(c, &receiver)? {
        validate_unsigned_literal(c, &multipliers)?;
        return source_inflate(c, &receiver, &multipliers);
    }
    // Decode the old Vec<usize> input before reading the receiver snapshot.
    if c.host.builtin_type_is(&multipliers, "str", false)? {
        return Err(Error::Type("Can't extract `str` to `Vec`".into()).into());
    }
    if !c.host.sequence_protocol(&multipliers)? {
        let name = if c.host.same_object(&multipliers, &Value::None) {
            "None".into()
        } else {
            c.host.type_name(&multipliers)
        };
        return Err(Error::Type(format!("'{name}' is not an instance of 'Sequence'")).into());
    }
    let iterator = crate::object::iter::of(c, &multipliers)?;
    let mut values = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        let integer = c.host.index_integer(&value)?.to_big();
        if integer.is_negative() {
            return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
        }
        values.push(
            integer
                .to_usize()
                .ok_or_else(|| Error::Overflow("int too big to convert".into()))?,
        );
    }
    let poly = small(c, &receiver)?;
    for (exponent, multiplier) in poly.max_exponents().iter().zip(&values) {
        if exponent
            .checked_mul(*multiplier as u64)
            .is_none_or(|n| n > bela_polys::rings::big::MAX_EXPONENT)
        {
            return Err(perr(bela_polys::rings::big::too_large(
                num_bigint::BigUint::from(*exponent) * num_bigint::BigUint::from(*multiplier),
            )));
        }
    }
    Ok(output(poly.inflate(&values)))
}

fn source_inflate(c: &Ctx<'_>, receiver: &Value, multipliers: &Value) -> Result<Value> {
    use crate::object::{attr, iter, slot};
    let ring = attr::get(c, receiver, "ring")?;
    let output = attr::get(c, &ring, "zero")?;
    let terms = iter::of(c, &attr::call(c, receiver, "iterterms", vec![])?)?;
    while let Some(term) = c.host.next_object(&terms)? {
        let [monomial, coefficient] =
            crate::ops::polys::sparse_element_general14::unpack_pair(c, &term)?;
        let exponents = iter::of(c, &monomial)?;
        // zip(I, J) re-enters J for every term, not once per inflation.
        let factors = iter::of(c, multipliers)?;
        let mut inflated = Vec::new();
        while let Some(exponent) = c.host.next_object(&exponents)? {
            let Some(factor) = c.host.next_object(&factors)? else {
                break;
            };
            inflated.push(crate::raw_ops::binary(
                c,
                crate::Arith::Mul,
                &exponent,
                &factor,
            )?);
        }
        let inflated = Value::Tuple(inflated);
        check_monomial_bounds(c, &inflated)?;
        slot::set_item(c, &output, inflated, coefficient)?;
    }
    Ok(output)
}

/// Preserve the former Vec<usize> transport errors for plain literal inputs.
/// Unknown sequences/number objects stay in the source program: do not invoke
/// their iterator or index hooks an extra time before that program consumes J.
pub(crate) fn validate_unsigned_literal(c: &Ctx<'_>, value: &Value) -> Result<()> {
    validate_nonnegative_literal(c, value, true)
}

/// Exact tuple/list literals may need only the sign check when the caller
/// will compare exponents in the original integer representation.
pub(crate) fn validate_nonnegative_literal(
    c: &Ctx<'_>,
    value: &Value,
    require_word: bool,
) -> Result<()> {
    use num_traits::{Signed, ToPrimitive};
    if c.host.same_object(value, &Value::None) {
        return Err(Error::Type("'None' is not an instance of 'Sequence'".into()).into());
    }
    if c.host.builtin_type_is(value, "str", false)? {
        return Err(Error::Type("Can't extract `str` to `Vec`".into()).into());
    }
    let exact = matches!(value, Value::Tuple(_) | Value::List(_))
        || c.host.builtin_type_is(value, "tuple", true)?
        || c.host.builtin_type_is(value, "list", true)?;
    if !exact {
        return Ok(());
    }
    let values = crate::object::iter::items(c, value)?;
    for value in &values {
        let mut primitive = c.host.same_object(value, &Value::None);
        for name in ["int", "bool", "float", "str", "bytes"] {
            primitive |= c.host.builtin_type_is(value, name, true)?;
        }
        if !primitive {
            return Ok(());
        }
    }
    for value in values {
        let integer = c.host.index_integer(&value)?.to_big();
        if integer.is_negative() {
            return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
        }
        if require_word && integer.to_usize().is_none() {
            return Err(Error::Overflow("int too big to convert".into()).into());
        }
    }
    Ok(())
}

/// The binding's existing exponent ceiling applies to these particular
/// transformations even though the source dictionary can store wider keys.
/// Never coerce a user-defined result from monomial_mul merely to inspect it.
pub(crate) fn check_monomial_bounds(c: &Ctx<'_>, monomial: &Value) -> Result<()> {
    if !matches!(monomial, Value::Tuple(_) | Value::List(_))
        && !c.host.builtin_type_is(monomial, "tuple", true)?
        && !c.host.builtin_type_is(monomial, "list", true)?
    {
        return Ok(());
    }
    for exponent in crate::object::iter::items(c, monomial)? {
        if !c.host.builtin_type_is(&exponent, "int", true)? {
            continue;
        }
        let exponent = c.host.index_integer(&exponent)?.to_big();
        if exponent > num_bigint::BigInt::from(bela_polys::rings::big::MAX_EXPONENT) {
            return Err(perr(bela_polys::rings::big::too_large(exponent)));
        }
    }
    Ok(())
}
