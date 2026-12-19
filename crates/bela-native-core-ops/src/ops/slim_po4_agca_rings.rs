//! Old AGCA ring construction and sparse-distributed vector conversion.
use super::slim_po4_matrix_input::domain;
use super::slim_po4_source_types as source;
use crate::bind::Args;
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs};
use crate::ops::polys::nf_algint_support9::none;
use crate::{Ctx, NativeError, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    agca::{AgcaRing, Order, old_frac_field, old_poly_ring, ring::default_order},
    domain::{Coef, Dom},
    orderings::MonomialOrder,
    rings::Gen,
};
use bela_polytools::prelude::*;

pub fn gens_of(c: &Ctx<'_>, values: &Value) -> Result<Vec<Gen>> {
    let iterator = iter::of(c, values)?;
    let mut result = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        let value = if source::builtin(c, &value, "str")? {
            base::call_global(c, "sympy", "sympify", vec![value], vec![], |c, args| {
                c.host.sympify(c.core, &args[0])
            })?
        } else {
            value
        };
        result.push(c.core.expr_gen(&c.convert(&value)?));
    }
    Ok(result)
}
pub fn order_in(c: &Ctx<'_>, value: Option<&Value>, gens: &[Gen]) -> Result<Order> {
    let Some(value) = value.filter(|v| !none(c, v)) else {
        return Ok(default_order());
    };
    if source::builtin(c, value, "str")? {
        let name = c.string(value, "order")?;
        return MonomialOrder::from_name(&name)
            .map(Order::Mono)
            .ok_or_else(|| {
                Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {}",
                    c.host.repr(value).unwrap_or(name)
                ))
                .into()
            });
    }
    if let Some(order) = crate::ops::polys::order_object15::canonical(c, value)? {
        return Ok(Order::Mono(order));
    }
    if c.host.type_name(value) == "ProductOrder" {
        let iterator = iter::of(c, &attr::get(c, value, "args")?)?;
        let mut parts = Vec::new();
        while let Some(part) = c.host.next_object(&iterator)? {
            let order = slot::get_item(c, &part, &Value::int(0))?;
            let order = order_in(c, Some(&order), gens)?;
            let getter = slot::get_item(c, &part, &Value::int(1))?;
            let sequence = source::unsigned_vector(c, &attr::get(c, &getter, "seq")?)?;
            parts.push((order, sequence));
        }
        return Ok(Order::Product(parts));
    }
    if !c.host.is_callable(value) {
        let iterator = iter::of(c, value)?;
        let mut parts = Vec::new();
        while let Some(part) = c.host.next_object(&iterator)? {
            let items = iter::items(c, &part)?;
            let Some(first) = items.first() else {
                return Err(Error::InvalidArgument("an empty order".into()).into());
            };
            let Order::Mono(order) = order_in(c, Some(first), gens)? else {
                return Err(Error::InvalidArgument("nested product orders".into()).into());
            };
            let mut indices = Vec::new();
            for value in &items[1..] {
                let gen_value = c.core.expr_gen(&c.convert(value)?);
                let index = gens
                    .iter()
                    .position(|generator| *generator == gen_value)
                    .ok_or_else(|| {
                        NativeError::raised(c, "builtins", "KeyError", vec![value.clone()])
                    })?;
                indices.push(index);
            }
            parts.push((order, indices));
        }
        return Ok(Order::product(parts));
    }
    Err(NativeError::raised(
        c,
        "builtins",
        "NotImplementedError",
        vec![Value::str(
            "only lex, grlex, grevlex, their inverses and products of them are supported",
        )],
    ))
}
fn ring_of(domain: &Dom) -> Result<&AgcaRing> {
    domain.agca().ok_or_else(|| {
        Error::Type(format!("{} is not an old polynomial ring", domain.name())).into()
    })
}
fn poly_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = domain(c, &a.value(0))?;
    let gens = gens_of(c, &Value::Tuple(a.varargs.clone()))?;
    let order = order_in(c, Some(&a.value(2)), &gens)?;
    Ok(Value::Domain(
        old_poly_ring(domain, gens, order).map_err(crate::ops::polys::domains::perr)?,
    ))
}
fn frac_field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = domain(c, &a.value(0))?;
    Ok(Value::Domain(
        old_frac_field(domain, gens_of(c, &Value::Tuple(a.varargs.clone()))?)
            .map_err(crate::ops::polys::domains::perr)?,
    ))
}
fn coefficient(c: &Ctx<'_>, value: &Value, domain: &Dom) -> Result<Coef> {
    crate::elements::convert(c, value, domain)
}
fn sdm_in(c: &Ctx<'_>, value: &Value, domain: &Dom) -> Result<Vec<(Vec<usize>, Coef)>> {
    let iterator = iter::of(c, value)?;
    let mut result = Vec::new();
    while let Some(pair) = c.host.next_object(&iterator)? {
        let monomial = slot::get_item(c, &pair, &Value::int(0))?;
        let monomial = source::unsigned_vector(c, &monomial)?;
        let value = slot::get_item(c, &pair, &Value::int(1))?;
        result.push((monomial, coefficient(c, &value, domain)?));
    }
    Ok(result)
}
fn vector_to_sdm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = domain(c, &a.value(0))?;
    let ring = ring_of(&domain)?;
    let old = ring
        .old()
        .ok_or_else(|| Error::Type("a quotient ring".into()))?;
    let order = order_in(c, Some(&a.value(2)), old.symbols())?;
    let iterator = iter::of(c, &a.value(1))?;
    let mut vector = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        vector.push(coefficient(c, &value, &domain)?);
    }
    let result = ring
        .vector_to_sdm(&vector, &order)
        .map_err(crate::ops::polys::domains::perr)?;
    Ok(Value::List(
        result
            .into_iter()
            .map(|(monomial, coefficient)| {
                Value::Tuple(vec![
                    Value::Tuple(
                        monomial
                            .into_iter()
                            .map(|n| Value::int_u64(n as u64))
                            .collect(),
                    ),
                    Value::element(&old.dom, coefficient),
                ])
            })
            .collect(),
    ))
}
fn sdm_to_vector(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = source::unsigned(c, &a.value(2), "n")?;
    let domain = domain(c, &a.value(0))?;
    let ring = ring_of(&domain)?;
    let vector = ring
        .sdm_to_vector(&sdm_in(c, &a.value(1), ring.ground_dom())?, n)
        .map_err(crate::ops::polys::domains::perr)?;
    Ok(Value::List(
        vector
            .into_iter()
            .map(|value| Value::element(&domain, value))
            .collect(),
    ))
}
fn sdm_to_dics(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = source::unsigned(c, &a.value(2), "n")?;
    let domain = domain(c, &a.value(0))?;
    let ground = ring_of(&domain)?.ground_dom();
    let mut result = (0..n).map(|_| Value::Dict(Vec::new())).collect::<Vec<_>>();
    for (monomial, coefficient) in sdm_in(c, &a.value(1), ground)? {
        let index = monomial[0];
        let Some(Value::Dict(entries)) = result.get_mut(index) else {
            return Err(Error::Index("list index out of range".into()).into());
        };
        let key = Value::Tuple(
            monomial[1..]
                .iter()
                .map(|&n| Value::int_u64(n as u64))
                .collect(),
        );
        let value = Value::element(ground, coefficient);
        if let Some((_, previous)) = entries
            .iter_mut()
            .find(|(old, _)| c.host.eq(old, &key).unwrap_or(false))
        {
            *previous = value;
        } else {
            entries.push((key, value));
        }
    }
    Ok(Value::List(result))
}
macro_rules! wire {
    ($id:ident, $name:literal, $parameters:expr, $kernel:ident, $doc:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy_bela._runtime.", $name),
            $parameters,
            Ty::Any,
            $kernel,
        )
        .borrow_objects()
        .source_documentation(Some($doc));
    };
}
wire!(
    POLY_RING,
    "_old_poly_ring",
    &[
        pos("dom", Ty::Any),
        varargs("gens", Ty::Any),
        kwonly("order", Ty::Any, Lit::None)
    ],
    poly_ring,
    "`PolynomialRing(dom, *gens, order=...)` (`old_polynomialring`)."
);
wire!(
    FRAC_FIELD,
    "_old_frac_field",
    &[pos("dom", Ty::Any), varargs("gens", Ty::Any)],
    frac_field,
    "`FractionField(dom, *gens)` (`old_fractionfield`)."
);
wire!(
    VECTOR_SDM,
    "_vector_to_sdm",
    &[
        pos("ring", Ty::Any),
        pos("v", Ty::Any),
        pos("order", Ty::Any)
    ],
    vector_to_sdm,
    "`R._vector_to_sdm(v, order)`."
);
wire!(
    SDM_VECTOR,
    "_sdm_to_vector",
    &[pos("ring", Ty::Any), pos("s", Ty::Any), pos("n", Ty::Any)],
    sdm_to_vector,
    "`R._sdm_to_vector(s, n)`."
);
wire!(
    SDM_DICS,
    "_sdm_to_dics",
    &[pos("ring", Ty::Any), pos("s", Ty::Any), pos("n", Ty::Any)],
    sdm_to_dics,
    "`R._sdm_to_dics(s, n)`."
);
crate::register_ops!(POLY_RING, FRAC_FIELD, VECTOR_SDM, SDM_VECTOR, SDM_DICS);
