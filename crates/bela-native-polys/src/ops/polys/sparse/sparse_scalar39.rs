//! PolyElement scalar summaries over ordinary source fields and callbacks.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_CONTENT: Op = Op::method(
    "PolyElement.content",
    "sympy.polys.rings.PolyElement.content",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    content,
)
.borrow_objects();
pub fn content(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let domain = attr::get(c, &attr::get(c, &f, "ring")?, "domain")?;
    let mut result = attr::get(c, &domain, "zero")?;
    let gcd = attr::get(c, &domain, "gcd")?;
    let coefficients = iter::of(c, &attr::call(c, &f, "itercoeffs", vec![])?)?;
    let mut coefficient = None;
    while let Some(next) = c.host.next_object(&coefficients)? {
        let coefficient = coefficient.insert(next);
        result = base::construct(c, &gcd, vec![result, coefficient.clone()], vec![])?;
    }
    Ok(result)
}

pub static POLYELEMENT_NORM: Op = Op::method(
    "PolyElement._norm",
    "sympy.polys.rings.PolyElement._norm",
    "PolyElement",
    &[pos("f", Ty::Any), pos("norm_func", Ty::Any)],
    Ty::Any,
    norm,
)
.borrow_objects();
pub fn norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    if !c.truthy(&f)? {
        return attr::get(
            c,
            &attr::get(c, &attr::get(c, &f, "ring")?, "domain")?,
            "zero",
        );
    }
    let abs = attr::get(
        c,
        &attr::get(c, &attr::get(c, &f, "ring")?, "domain")?,
        "abs",
    )?;
    let mut values = Vec::new();
    {
        let coefficients = iter::of(c, &attr::call(c, &f, "itercoeffs", vec![])?)?;
        let mut coefficient = None;
        while let Some(next) = c.host.next_object(&coefficients)? {
            let coefficient = coefficient.insert(next);
            values.push(base::construct(c, &abs, vec![coefficient.clone()], vec![])?);
        }
        // The source list comprehension's iterator and loop local are gone
        // before norm_func is invoked.
    }
    let values = Value::Shared(list::new(values).object());
    let function = a.value(1);
    match function {
        Value::Builtin("sum") => {
            let mut total = Value::int(0);
            for value in iter::items(c, &values)? {
                total = crate::raw_ops::binary(c, crate::Arith::Add, &total, &value)?;
            }
            Ok(total)
        }
        Value::Builtin("max") => {
            let mut values = iter::items(c, &values)?.into_iter();
            let mut best = values.next().ok_or_else(|| {
                bela_core::Error::InvalidArgument(
                    if c.host.cpython_minor() >= 14 {
                        "max() iterable argument is empty"
                    } else {
                        "max() arg is an empty sequence"
                    }
                    .into(),
                )
            })?;
            for value in values {
                if c.truthy(&c.host.rich_compare(">", &value, &best)?)? {
                    best = value;
                }
            }
            Ok(best)
        }
        _ => base::construct(c, &function, vec![values], vec![]),
    }
}

pub static POLYELEMENT_MAX_NORM: Op = Op::method(
    "PolyElement.max_norm",
    "sympy.polys.rings.PolyElement.max_norm",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    max_norm,
)
.borrow_objects();
pub fn max_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    call_norm(c, a, "max")
}
pub static POLYELEMENT_L1_NORM: Op = Op::method(
    "PolyElement.l1_norm",
    "sympy.polys.rings.PolyElement.l1_norm",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    l1_norm,
)
.borrow_objects();
pub fn l1_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    call_norm(c, a, "sum")
}
pub fn call_norm(c: &Ctx<'_>, a: &Args, name: &'static str) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let function = attr::get(c, &f, "_norm")?;
    let builtin = base::global_value(c, "sympy.polys.rings", name, Value::Builtin(name))?;
    base::construct(c, &function, vec![builtin], vec![])
}

pub static POLYELEMENT_CANONICAL_UNIT: Op = Op::method(
    "PolyElement.canonical_unit",
    "sympy.polys.rings.PolyElement.canonical_unit",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    canonical_unit,
)
.borrow_objects();
pub fn canonical_unit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let domain = attr::get(c, &attr::get(c, &f, "ring")?, "domain")?;
    let function = attr::get(c, &domain, "canonical_unit")?;
    let lc = attr::get(c, &f, "LC")?;
    base::construct(c, &function, vec![lc], vec![])
}
crate::register_ops! {
    POLYELEMENT_CONTENT,
    POLYELEMENT_NORM,
    POLYELEMENT_MAX_NORM,
    POLYELEMENT_L1_NORM,
    POLYELEMENT_CANONICAL_UNIT,
    RING_LEADING,
}

// A6.4: immutable ring definitions expose the source constructor's retained
// leading_expv callable. General source rings keep their own ordinary field.
pub static RING_LEADING: Op = Op::function(
    "_sparse_ring_leading_field",
    "sympy_bela._runtime.sparse_ring_leading_field",
    &[pos("captures", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |c, a| {
        let order = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
        let values = iter::of(c, &a.value(1))?;
        let mut best = c.host.next_object(&values)?.ok_or_else(|| {
            bela_core::Error::InvalidArgument(
                if c.host.cpython_minor() >= 14 {
                    "max() iterable argument is empty"
                } else {
                    "max() arg is an empty sequence"
                }
                .into(),
            )
        })?;
        let key = |value: &Value| {
            if order.is_none() || c.host.same_object(&order, &Value::None) {
                Ok(value.clone())
            } else {
                base::construct(c, &order, vec![value.clone()], vec![])
            }
        };
        let mut best_key = key(&best)?;
        while let Some(value) = c.host.next_object(&values)? {
            let next_key = key(&value)?;
            if c.truthy(&c.host.rich_compare(">", &next_key, &best_key)?)? {
                best = value;
                best_key = next_key;
            }
        }
        Ok(best)
    },
)
.borrow_objects();
pub static RING_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "PolyRing",
    attrs: &[("leading_expv", |c, ring| {
        let definition = super::poly_dispatch28::ring_definition(c, ring)?;
        let order = if definition.order == bela_polys::orderings::MonomialOrder::Lex {
            Value::None
        } else {
            attr::get(c, ring, "order")?
        };
        Ok(crate::object::callable::function(
            crate::object::callable::Function {
                op: &RING_LEADING,
                captures: Value::Tuple(vec![order]),
                capture_names: &["order"],
                defaults: vec![],
                name: "<lambda>",
                qualname: "PolyRing.__new__.<locals>.<lambda>",
                module: "sympy.polys.rings",
            },
        ))
    })],
};
crate::register_value_attrs! { RING_FIELDS, }
