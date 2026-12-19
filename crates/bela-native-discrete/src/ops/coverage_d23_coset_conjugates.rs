//! Source-ordered cyclic-conjugate callbacks and mutable set partitioning.
use crate::object::{attr, base, compare, generator, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const MODULE: &str = "sympy.combinatorics.coset_table";

pub static CONJUGATES: Op = Op::method(
    "CosetTable.conjugates",
    "sympy.combinatorics.coset_table.CosetTable.conjugates",
    "CosetTable",
    &[pos("self", Ty::Any), pos("R", Ty::Any)],
    Ty::Any,
    conjugates,
)
.borrow_objects();
crate::register_ops! { CONJUGATES, }
fn pairs(iterator: Value) -> Value {
    generator::generator(
        vec![iterator, Value::None, Value::Bool(false)],
        |c, frame| {
            let result = (|| {
                if matches!(frame[2], Value::Bool(false)) {
                    // In 3.13 the generator's first resume executes GET_ITER
                    // on the iterator captured by the enclosing expression.
                    if c.host.cpython_minor() == 13 {
                        frame[0] = c.host.iterator(&frame[0])?;
                    }
                    frame[2] = Value::Bool(true);
                }
                let Some(relator) = c.host.next_item(&frame[0])? else {
                    return Ok(None);
                };
                // The suspended generator retains the loop variable until resume.
                frame[1] = relator.clone();
                let positive = attr::call(c, &relator, "cyclic_conjugates", vec![])?;
                let inverse = c
                    .host
                    .binary_object("**", &relator, &Value::int(-1))?
                    .ok_or_else(|| Error::NotImplemented("runtime relator inversion".into()))?;
                let negative = attr::call(c, &inverse, "cyclic_conjugates", vec![])?;
                Ok(Some(Value::Tuple(vec![positive, negative])))
            })();
            match result {
                Err(error) if c.host.is_stop_iteration(&error) => Err(c
                    .host
                    .runtime_error_with_cause("generator raised StopIteration", error)?),
                result => result,
            }
        },
    )
}
fn conjugates(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let list = c
        .host
        .module_value(MODULE, "list", Value::Builtin("list"))?;
    let chain = c
        .host
        .module_value(MODULE, "chain", Value::Builtin("chain"))?;
    let flatten = attr::get(c, &chain, "from_iterable")?;
    // The generator acquires R's iterator eagerly, but makes both calls for a
    // relator before exposing either result to chain.from_iterable.
    let iterator = c.host.iterator(&a.value(1))?;
    let flattened = base::construct(c, &flatten, vec![pairs(iterator)], vec![])?;
    let collected = base::construct(c, &list, vec![flattened], vec![])?;
    let set_constructor = c.host.module_value(MODULE, "set", Value::Builtin("set"))?;
    let mut remaining = base::construct(c, &set_constructor, vec![], vec![])?;
    let results = c.host.iterator(&collected)?;
    while let Some(conjugate) = c.host.next_item(&results)? {
        remaining = attr::call(c, &remaining, "union", vec![conjugate])?;
    }
    let alphabet = c.host.iterator(&attr::get(c, &a.value(0), "A")?)?;
    let mut out = Vec::new();
    while let Some(letter) = c.host.next_item(&alphabet)? {
        // A set comprehension uses BUILD_SET, not the module's `set` global.
        let selected = set::new(c, set::Flavor::Set)?;
        let words = c.host.iterator(&remaining)?;
        while let Some(word) = c.host.next_item(&words)? {
            let first = slot::get_item(c, &word, &Value::int(0))?;
            if c.truthy(&compare::rich_equal(c, &first, &letter)?)? {
                set::add(c, &selected, word)?;
            }
        }
        let selected = Value::Shared(selected.object());
        out.push(selected.clone());
        attr::call(c, &remaining, "difference_update", vec![selected])?;
    }
    Ok(Value::List(out))
}
