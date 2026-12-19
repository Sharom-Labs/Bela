//! Sparse evaluation/substitution, with source dispatch and detached fallback.
use crate::object::{attr, base, compare, instance, iter, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use std::sync::Arc;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

pub static EVALUATE: Op = Op::method(
    "PolyElement.evaluate",
    "sympy.polys.rings.PolyElement.evaluate",
    "PolyElement",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| evaluate(c, a, false),
)
.borrow_objects();
pub static SUBS: Op = Op::method(
    "PolyElement.subs",
    "sympy.polys.rings.PolyElement.subs",
    "PolyElement",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| evaluate(c, a, true),
)
.borrow_objects();
fn slice(start: Value, stop: Value) -> Value {
    Value::Slice(Arc::new(crate::slice::Slice {
        start,
        stop,
        step: Value::None,
        original: None,
    }))
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    super::slim_po3_monomials::unpack(c, value, 2)
}
fn source(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let shared = match value {
        Value::Shared(owner) => Some(owner.clone()),
        _ => c.host.shared_object(value)?,
    };
    Ok(shared.is_some_and(|owner| instance::of(&Value::Shared(owner)).is_some()))
}
fn is_list(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let function = base::global_value(
        c,
        "sympy.polys.rings",
        "isinstance",
        Value::Builtin("isinstance"),
    )?;
    let mut class = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
    if matches!(class, Value::Builtin("list")) {
        class = Value::Class("list".into());
    }
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.host.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), class],
            vec![],
        )?)
    }
}
pub(crate) fn power(c: &Ctx<'_>, value: &Value, exponent: &Value) -> Result<Value> {
    if let Some(result) = slot::binary(c, "**", value, exponent)? {
        return Ok(result);
    }
    if let Some(result) = c.host.binary_object("**", value, exponent)? {
        return Ok(result);
    }
    let n = c
        .host
        .index_integer(exponent)?
        .to_big()
        .to_usize()
        .ok_or_else(|| bela_core::Error::Overflow("exponent too large".into()))?;
    crate::raw_ops::natural_power(c, value, n)
}
fn inplace_add(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if let Some(result) = c.host.inplace_operator("+", left, right)? {
        return Ok(result);
    }
    crate::raw_ops::binary(c, Arith::Add, left, right)
}
fn evaluate(c: &Ctx<'_>, args: &Args, substitute: bool) -> Result<Value> {
    let this = args.value(0);
    let x = args.value(1);
    let a = args.value(2);
    if !source(c, &this)? {
        return detached(c, &this, &x, &a, substitute);
    }
    let name = if substitute { "subs" } else { "evaluate" };
    if is_list(c, &x)? && c.host.same_object(&a, &Value::None) {
        if substitute {
            let mut f = this;
            let iterator = iter::of(c, &x)?;
            while let Some(row) = c.host.next_object(&iterator)? {
                f = attr::call(c, &f, name, pair(c, &row)?)?;
            }
            return Ok(f);
        }
        // RHS indexing/slicing precedes unpacking the first replacement.
        let first = slot::get_item(c, &x, &Value::int(0))?;
        let tail = slot::get_item(c, &x, &slice(Value::int(1), Value::None))?;
        let first = pair(c, &first)?;
        let f = attr::call(c, &this, name, first.clone())?;
        if !c.host.truthy(&tail)? {
            return Ok(f);
        }
        let mut remaining = Vec::new();
        let iterator = iter::of(c, &tail)?;
        while let Some(row) = c.host.next_object(&iterator)? {
            let row = pair(c, &row)?;
            remaining.push(Value::Tuple(vec![
                attr::call(c, &row[0], "drop", vec![first[0].clone()])?,
                row[1].clone(),
            ]));
        }
        return attr::call(c, &f, name, vec![Value::List(remaining)]);
    }
    let ring = attr::get(c, &this, "ring")?;
    let index = attr::call(c, &ring, "index", vec![x.clone()])?;
    let a = attr::call(c, &attr::get(c, &ring, "domain")?, "convert", vec![a])?;
    let univariate = c.host.truthy(&compare::rich_equal(
        c,
        &attr::get(c, &ring, "ngens")?,
        &Value::int(1),
    )?)?;
    if univariate {
        let mut result = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
        let terms = iter::of(c, &attr::call(c, &this, "iterterms", vec![])?)?;
        while let Some(row) = c.host.next_object(&terms)? {
            let row = pair(c, &row)?;
            let monomial = super::slim_po3_monomials::unpack(c, &row[0], 1)?;
            let term =
                crate::raw_ops::binary(c, Arith::Mul, &row[1], &power(c, &a, &monomial[0])?)?;
            result = inplace_add(c, &result, &term)?;
        }
        return if substitute {
            attr::call(c, &ring, "ground_new", vec![result])
        } else {
            Ok(result)
        };
    }
    let poly = if substitute {
        attr::get(c, &ring, "zero")?
    } else {
        attr::get(c, &attr::call(c, &ring, "drop", vec![x])?, "zero")?
    };
    let terms = iter::of(c, &attr::call(c, &this, "iterterms", vec![])?)?;
    while let Some(row) = c.host.next_object(&terms)? {
        let row = pair(c, &row)?;
        let n = slot::get_item(c, &row[0], &index)?;
        let mut monomial = slot::get_item(c, &row[0], &slice(Value::None, index.clone()))?;
        if substitute {
            monomial = crate::raw_ops::binary(
                c,
                Arith::Add,
                &monomial,
                &Value::Tuple(vec![Value::int(0)]),
            )?;
        }
        let after = crate::raw_ops::binary(c, Arith::Add, &index, &Value::int(1))?;
        let suffix = slot::get_item(c, &row[0], &slice(after, Value::None))?;
        monomial = crate::raw_ops::binary(c, Arith::Add, &monomial, &suffix)?;
        let mut coefficient = crate::raw_ops::binary(c, Arith::Mul, &row[1], &power(c, &a, &n)?)?;
        if slot::contains(c, &poly, &monomial)? {
            coefficient = crate::raw_ops::binary(
                c,
                Arith::Add,
                &coefficient,
                &slot::get_item(c, &poly, &monomial)?,
            )?;
            if c.host.truthy(&coefficient)? {
                slot::set_item(c, &poly, monomial, coefficient)?;
            } else {
                slot::del_item(c, &poly, &monomial)?;
            }
        } else if c.host.truthy(&coefficient)? {
            slot::set_item(c, &poly, monomial, coefficient)?;
        }
    }
    Ok(poly)
}

pub(crate) fn small_snapshot(
    c: &Ctx<'_>,
    this: &Value,
) -> Result<(
    Arc<bela_polys::rings::PolyRing>,
    Arc<bela_polys::rings::SPoly>,
)> {
    let Some((Dom::Poly(ring), coefficient)) = crate::elements::element_of(c, this)? else {
        return Err(bela_core::Error::Type("expected a polynomial".into()).into());
    };
    let Coef::Poly(poly) = coefficient else {
        return Err(bela_core::Error::NotImplemented(
            "this polynomial operation requires machine-word exponents".into(),
        )
        .into());
    };
    Ok((ring, poly))
}

fn detached(c: &Ctx<'_>, this: &Value, x: &Value, a: &Value, substitute: bool) -> Result<Value> {
    let (ring, _) = small_snapshot(c, this)?;
    let index = |x: &Value| -> Result<usize> {
        Ok(super::slim_po3_parents::index(c, &ring, Some(x))? as usize)
    };
    let mut pairs = Vec::new();
    if !c.host.same_object(a, &Value::None) {
        pairs.push((index(x)?, a.clone()));
    } else {
        let iterator = iter::of(c, x)?;
        while let Some(row) = c.host.next_object(&iterator)? {
            let row = pair(c, &row)?;
            pairs.push((index(&row[0])?, row[1].clone()));
        }
    }
    // Pair iteration and index callbacks may mutate the retained carrier.
    // The binding acquired its working snapshot only after collecting pairs.
    let (_, poly) = small_snapshot(c, this)?;
    let mut poly = (*poly).clone();
    let mut indices: Vec<usize> = (0..ring.ngens()).collect();
    let mut result = None;
    for (i, a) in pairs {
        if result.is_some() {
            return Err(bela_core::Error::InvalidArgument("too many values".into()).into());
        }
        let position = if substitute {
            i
        } else {
            indices
                .iter()
                .position(|&j| j == i)
                .ok_or_else(|| bela_core::Error::InvalidArgument("invalid generator".into()))?
        };
        let a = crate::elements::convert(c, &a, &poly.ring.dom)?;
        if poly.ring.ngens() == 1 {
            let value = poly.evaluate_univariate(&a);
            if substitute {
                poly = bela_polys::rings::SPoly::ground(&poly.ring, value);
            } else {
                result = Some(value);
            }
        } else if substitute {
            poly = poly.subs_in(position, &a);
        } else {
            poly = poly.evaluate_in(position, &a);
            indices.remove(position);
        }
    }
    Ok(match result {
        Some(value) => Value::element(&ring.dom, value),
        None => Value::element(&Dom::Poly(poly.ring.clone()), Coef::Poly(Arc::new(poly))),
    })
}
crate::register_ops! { EVALUATE, SUBS }
