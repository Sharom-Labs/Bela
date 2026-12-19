//! Retained parent reductions and generator-set operations, shared by adapters.
use crate::object::{attr, compare, iter};
use crate::op::{Ty, pos, posonly, varargs};
use crate::{Args, Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn flatten(c: &Ctx<'_>, values: &[Value], output: &mut Vec<Value>) -> Result<()> {
    for value in values {
        let sequence = c.host.builtin_type_is(value, "list", false)?
            || c.host.builtin_type_is(value, "tuple", false)?
            || c.host.type_name(value) == "generator";
        if sequence {
            // The binding collected each iterator before descending into its
            // children, and flattened everything before obtaining zero/one.
            flatten(c, &iter::items(c, value)?, output)?;
        } else {
            output.push(value.clone())
        }
    }
    Ok(())
}
fn reduce(c: &Ctx<'_>, a: &Args, multiply: bool) -> Result<Value> {
    let mut values = vec![];
    flatten(c, &a.varargs, &mut values)?;
    let mut result = attr::get(c, &a.value(0), if multiply { "one" } else { "zero" })?;
    for value in values {
        result = crate::raw_ops::binary(
            c,
            if multiply { Arith::Mul } else { Arith::Add },
            &result,
            &value,
        )?;
    }
    Ok(result)
}
pub static ADD: Op = Op::method(
    "PolyRing.add",
    "sympy.polys.rings.PolyRing.add",
    "PolyRing",
    &[posonly("self", Ty::Any), varargs("objs", Ty::Any)],
    Ty::Any,
    |c, a| reduce(c, a, false),
)
.borrow_objects();
pub static MUL: Op = Op::method(
    "PolyRing.mul",
    "sympy.polys.rings.PolyRing.mul",
    "PolyRing",
    &[posonly("self", Ty::Any), varargs("objs", Ty::Any)],
    Ty::Any,
    |c, a| reduce(c, a, true),
)
.borrow_objects();

fn extend(c: &Ctx<'_>, this: &Value, symbols: &Value) -> Result<Value> {
    let mut result = iter::items(c, &attr::get(c, this, "symbols")?)?;
    let incoming = iter::of(c, symbols)?;
    while let Some(symbol) = c.host.next_object(&incoming)? {
        let mut found = false;
        for existing in &result {
            // Preserve the binding's equality-error suppression, rather than
            // moving to Python set hashing and changing call order.
            if compare::equal(c, existing, &symbol).unwrap_or(false) {
                found = true;
                break;
            }
        }
        if !found {
            result.push(symbol)
        }
    }
    attr::call_kw(
        c,
        this,
        "clone",
        vec![],
        vec![("symbols".into(), Value::List(result))],
    )
}
pub static ADD_GENS: Op = Op::method(
    "PolyRing.add_gens",
    "sympy.polys.rings.PolyRing.add_gens",
    "PolyRing",
    &[pos("self", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    |c, a| extend(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static COMPOSE: Op = Op::method(
    "PolyRing.compose",
    "sympy.polys.rings.PolyRing.compose",
    "PolyRing",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let other = a.value(1);
        if c.host.truthy(&compare::rich_equal(c, &this, &other)?)? {
            return Ok(this);
        }
        extend(c, &this, &attr::get(c, &other, "symbols")?)
    },
)
.borrow_objects();
pub static DROP_TO_GROUND: Op = Op::method(
    "PolyRing.drop_to_ground",
    "sympy.polys.rings.PolyRing.drop_to_ground",
    "PolyRing",
    &[posonly("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let mut indices = vec![];
        for generator in &a.varargs {
            indices.push(attr::call(c, &this, "index", vec![generator.clone()])?)
        }
        let mut symbols = vec![];
        for (index, symbol) in iter::items(c, &attr::get(c, &this, "symbols")?)?
            .into_iter()
            .enumerate()
        {
            let mut dropped = false;
            for candidate in &indices {
                if c.host.truthy(&compare::rich_equal(
                    c,
                    &Value::int_u64(index as u64),
                    candidate,
                )?)? {
                    dropped = true;
                    break;
                }
            }
            if !dropped {
                symbols.push(symbol)
            }
        }
        let mut remaining = vec![];
        for (index, generator) in iter::items(c, &attr::get(c, &this, "gens")?)?
            .into_iter()
            .enumerate()
        {
            let mut dropped = false;
            for candidate in &indices {
                if c.host.truthy(&compare::rich_equal(
                    c,
                    &Value::int_u64(index as u64),
                    candidate,
                )?)? {
                    dropped = true;
                    break;
                }
            }
            if !dropped {
                remaining.push(generator);
            }
        }
        if symbols.is_empty() {
            return Ok(this);
        }
        let domain = attr::call(c, &this, "drop", remaining)?;
        attr::call_kw(
            c,
            &this,
            "clone",
            vec![],
            vec![
                ("symbols".into(), Value::List(symbols)),
                ("domain".into(), domain),
            ],
        )
    },
)
.borrow_objects();

pub static ELEMENT_DROP_TO_GROUND: Op = Op::method(
    "PolyElement.drop_to_ground",
    "sympy.polys.rings.PolyElement.drop_to_ground",
    "PolyElement",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    |c, a| {
        use num_traits::ToPrimitive;
        use bela_polys::domain::{Coef, Dom};
        let this = a.value(0);
        let (_, polynomial) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
        if polynomial.ring.ngens() == 1 {
            return Err(bela_core::Error::InvalidArgument(
                "Cannot drop only generator to ground".into(),
            )
            .into());
        }
        let index = attr::call(c, &attr::get(c, &this, "ring")?, "index", vec![a.value(1)])?;
        let index = c
            .host
            .index_integer(&index)?
            .to_big()
            .to_usize()
            .ok_or_else(|| bela_core::Error::InvalidArgument("invalid generator index".into()))?;
        let result = polynomial
            .drop_to_ground(index)
            .map_err(crate::ops::polys::dense::perr)?;
        Ok(Value::element(
            &Dom::Poly(result.ring.clone()),
            Coef::Poly(std::sync::Arc::new(result)),
        ))
    },
)
.borrow_objects();
crate::register_ops! { ADD, MUL, ADD_GENS, COMPOSE, DROP_TO_GROUND, ELEMENT_DROP_TO_GROUND }
