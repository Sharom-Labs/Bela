//! Source variable-degree wrappers over general attributes, slots and iterators.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, generator, iter, slot, sort};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_DEGREE: Op = Op::method(
    "PolyElement.degree",
    "sympy.polys.rings.PolyElement.degree",
    "PolyElement",
    &[pos("f", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| degree(c, a, "max", ">"),
)
.borrow_objects();
pub static POLYELEMENT_TAIL_DEGREE: Op = Op::method(
    "PolyElement.tail_degree",
    "sympy.polys.rings.PolyElement.tail_degree",
    "PolyElement",
    &[pos("f", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| degree(c, a, "min", "<"),
)
.borrow_objects();
pub fn degree(
    c: &Ctx<'_>,
    a: &Args,
    name: &'static str,
    comparison: &'static str,
) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let index = attr::call(c, &attr::get(c, &f, "ring")?, "index", vec![a.value(1)])?;
    if !c.host.truthy(&f)? {
        return base::global_value(
            c,
            "sympy.polys.rings",
            "ninf",
            Value::Float(f64::NEG_INFINITY),
        );
    }
    if c.truthy(&sort::rich_less(c, &index, &Value::int(0))?)? {
        return Ok(Value::int(0));
    }
    let function = base::global_value(c, "sympy.polys.rings", name, Value::Builtin(name))?;
    let monomials = attr::call(c, &f, "itermonoms", vec![])?;
    let iterator = iter::of(c, &monomials)?;
    if matches!(function, Value::Builtin(actual) if actual == name) {
        // The builtin consumes the generator synchronously. Keep the same
        // live iteration, indexing, comparison and object identity, but do
        // not allocate and resume a native generator frame for every degree.
        let mut frame = Some((iterator, index, Value::None));
        return reduce_with(c, name, comparison, || {
            let (iterator, index, monomial) = frame.as_mut().expect("active reduction");
            let step = c.host.next_object(iterator).and_then(|next| match next {
                Some(next) => {
                    *monomial = next;
                    slot::get_item(c, monomial, index).map(Some)
                }
                None => Ok(None),
            });
            if !matches!(step, Ok(Some(_))) {
                frame = None;
            }
            step
        });
    }
    let values = generator::generator(vec![iterator, index, Value::None], |c, locals| {
        let Some(monomial) = c.host.next_object(&locals[0])? else {
            return Ok(None);
        };
        locals[2] = monomial;
        slot::get_item(c, &locals[2], &locals[1]).map(Some)
    });
    base::construct(c, &function, vec![values], vec![])
}
pub fn reduce(c: &Ctx<'_>, values: &Value, name: &str, comparison: &str) -> Result<Value> {
    // The same generic builtin reduction as the scalar-summary wrappers;
    // keys and results remain caller values, never polynomial-engine degrees.
    reduce_with(c, name, comparison, || c.host.next_object(values))
}

fn reduce_with(
    c: &Ctx<'_>,
    name: &str,
    comparison: &str,
    mut next: impl FnMut() -> Result<Option<Value>>,
) -> Result<Value> {
    let mut result = next()?.ok_or_else(|| {
        bela_core::Error::InvalidArgument(if c.host.cpython_minor() >= 14 {
            format!("{name}() iterable argument is empty")
        } else {
            format!("{name}() arg is an empty sequence")
        })
    })?;
    while let Some(value) = next()? {
        if c.truthy(&c.host.rich_compare(comparison, &value, &result)?)? {
            result = value;
        }
    }
    Ok(result)
}
crate::register_ops! { POLYELEMENT_DEGREE, POLYELEMENT_TAIL_DEGREE, }
