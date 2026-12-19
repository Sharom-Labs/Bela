//! Existing sparse source methods on closed native polynomial carriers.
//! Caller-owned classes continue through ordinary source metadata unchanged.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{callable, value::ValueAttrs};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::Dom;

// Scaffolded source signature; reuse its already implemented class method.
pub use super::sparse_element_general14::POLYELEMENT_ITERTERMS;
crate::register_ops! { POLYELEMENT_ITERTERMS, MONOMIAL_MUL, MONOMIAL_POW, MONOMIAL_MULPOW }

/// PRIVATE_FUNCTIONS: bind the already registered source operation, not a
/// second implementation or a snapshot of caller-owned polynomial fields.
fn native_method(c: &Ctx<'_>, value: &Value, op: &'static Op) -> Result<Value> {
    if match &(value) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, Dom::Poly(_))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        Ok(callable::bound(value.clone(), op))
    } else {
        Err(Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            c.host.type_name(value),
            op.name.rsplit('.').next().unwrap(),
        ))
        .into())
    }
}
/// PRIVATE_FUNCTIONS: the carrier's actual ring, without a polynomial DTO.
fn native_ring(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(e) = crate::models::transport::elem(&(value))
        && let Dom::Poly(ring) = &e.dom
    {
        return Ok(Value::Ring(ring.clone(), false));
    }
    Err(Error::Attribute(format!(
        "'{}' object has no attribute 'ring'",
        c.host.type_name(value),
    ))
    .into())
}
static POLYNOMIAL_METHODS: ValueAttrs = ValueAttrs {
    class: "DomainElement",
    attrs: &[
        ("ring", native_ring),
        ("as_expr", |c, v| {
            native_method(c, v, &super::sparse_views40::POLYELEMENT_AS_EXPR)
        }),
        ("as_expr_dict", |c, v| {
            native_method(c, v, &super::sparse_conversion30::POLYELEMENT_AS_EXPR_DICT)
        }),
        ("iterterms", |c, v| {
            native_method(
                c,
                v,
                &super::sparse_element_general14::POLYELEMENT_ITERTERMS,
            )
        }),
    ],
};
crate::register_value_attrs! { POLYNOMIAL_METHODS, RING_CODEGEN }

// Intrinsic field of the existing immutable mathematical ring. Caller-owned
// ring objects retain their own generated/overridden function field.
static RING_CODEGEN: ValueAttrs = ValueAttrs {
    class: "PolyRing",
    attrs: &[
        ("one", |c, value| {
            let ring = super::poly_dispatch28::ring_definition(c, value)?;
            let domain = Dom::Poly(ring);
            let output = super::sparse_add22::owner(c, Value::element(&domain, domain.one()))?;
            if crate::object::instance::of(&output).is_some() {
                crate::object::attr::set(c, &output, "ring", value.clone())?;
            }
            Ok(output)
        }),
        ("_gens_set", |c, value| {
            let ring = super::poly_dispatch28::ring_definition(c, value)?;
            let domain = Dom::Poly(ring.clone());
            let mut generators = vec![];
            for index in 0..ring.ngens() {
                let coefficient = bela_polys::domain::Coef::Poly(std::sync::Arc::new(
                    bela_polys::rings::SPoly::generator(&ring, index),
                ));
                let generator =
                    super::sparse_add22::owner(c, Value::element(&domain, coefficient))?;
                if crate::object::instance::of(&generator).is_some() {
                    crate::object::attr::set(c, &generator, "ring", value.clone())?;
                }
                generators.push(generator);
            }
            Ok(Value::Shared(
                crate::object::set::from_items(c, crate::object::set::Flavor::Set, generators)?
                    .object(),
            ))
        }),
        ("monomial_pow", |_c, value| {
            Ok(generated(value, &MONOMIAL_POW, "monomial_pow"))
        }),
        ("monomial_mulpow", |_c, value| {
            Ok(generated(value, &MONOMIAL_MULPOW, "monomial_mulpow"))
        }),
        ("monomial_mul", |_c, value| {
            Ok(callable::function(callable::Function {
                op: &MONOMIAL_MUL,
                captures: Value::Tuple(vec![value.clone()]),
                capture_names: &["ring"],
                defaults: vec![],
                name: "monomial_mul",
                qualname: "monomial_mul",
                module: "sympy.polys.rings",
            }))
        }),
    ],
};
static MONOMIAL_MUL: Op = Op::function(
    "_ring_monomial_mul",
    "sympy_bela._runtime.ring_monomial_mul",
    &[
        crate::op::pos("ring", crate::op::Ty::Any),
        crate::op::pos("A", crate::op::Ty::Any),
        crate::op::pos("B", crate::op::Ty::Any),
    ],
    crate::op::Ty::Any,
    monomial_mul,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: fixed-arity generated monomial multiplication: each
/// component is source indexing followed by addition, not zip/truncation.
fn monomial_mul(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let ring = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
    let count = crate::object::attr::get(c, &ring, "ngens")?;
    let count = usize::try_from(c.index(&count, "ngens")?)
        .map_err(|_| Error::Overflow("monomial arity too large".into()))?;
    let mut output = Vec::with_capacity(count);
    for i in 0..count {
        let index = Value::int_u64(i as u64);
        let left = c.host.item_object(c, &a.value(1), &index)?;
        let right = c.host.item_object(c, &a.value(2), &index)?;
        output.push(crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)?);
    }
    Ok(Value::Tuple(output))
}

/// PRIVATE_FUNCTIONS: standard lexical closure transport for a generated
/// function field of the canonical immutable mathematical ring.
fn generated(value: &Value, op: &'static Op, name: &'static str) -> Value {
    callable::function(callable::Function {
        op,
        captures: Value::Tuple(vec![value.clone()]),
        capture_names: &["ring"],
        defaults: vec![],
        name,
        qualname: name,
        module: "sympy.polys.rings",
    })
}
static MONOMIAL_POW: Op = Op::function(
    "_ring_monomial_pow",
    "sympy_bela._runtime.ring_monomial_pow",
    &[
        crate::op::pos("_captures", crate::op::Ty::Any),
        crate::op::pos("A", crate::op::Ty::Any),
        crate::op::pos("n", crate::op::Ty::Any),
    ],
    crate::op::Ty::Any,
    monomial_pow,
)
.borrow_objects();
static MONOMIAL_MULPOW: Op = Op::function(
    "_ring_monomial_mulpow",
    "sympy_bela._runtime.ring_monomial_mulpow",
    &[
        crate::op::pos("_captures", crate::op::Ty::Any),
        crate::op::pos("A", crate::op::Ty::Any),
        crate::op::pos("B", crate::op::Ty::Any),
        crate::op::pos("n", crate::op::Ty::Any),
    ],
    crate::op::Ty::Any,
    monomial_mulpow,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: generated fixed-arity exponent multiplication.
fn monomial_pow(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    generated_powers(c, a, false)
}
/// PRIVATE_FUNCTIONS: generated fixed-arity multiply-power expression.
fn monomial_mulpow(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    generated_powers(c, a, true)
}
/// PRIVATE_FUNCTIONS: indexing and arithmetic in generated expression order.
fn generated_powers(c: &Ctx<'_>, a: &crate::Args, combined: bool) -> Result<Value> {
    let ring = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
    let count = crate::object::attr::get(c, &ring, "ngens")?;
    let count = c.index(&count, "ngens")?;
    let mut output = vec![];
    for index in 0..count {
        let index = Value::int(index);
        let first = c.host.item_object(c, &a.value(1), &index)?;
        let value = if combined {
            let second = c.host.item_object(c, &a.value(2), &index)?;
            let product = crate::raw_ops::binary(c, crate::Arith::Mul, &second, &a.value(3))?;
            crate::raw_ops::binary(c, crate::Arith::Add, &first, &product)?
        } else {
            crate::raw_ops::binary(c, crate::Arith::Mul, &first, &a.value(2))?
        };
        output.push(value);
    }
    Ok(Value::Tuple(output))
}
