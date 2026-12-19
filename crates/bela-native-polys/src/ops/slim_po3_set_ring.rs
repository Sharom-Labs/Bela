//! Sparse parent conversion and its generator-reordering helper.
use crate::object::{attr, base, compare, iter, list, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static POLYELEMENT_SET_RING: Op = Op::method(
    "PolyElement.set_ring",
    "sympy.polys.rings.PolyElement.set_ring",
    "PolyElement",
    &[pos("self", Ty::Any), pos("new_ring", Ty::Any)],
    Ty::Any,
    set_ring,
)
.borrow_objects();

fn equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
    c.host.truthy(&compare::rich_equal(c, left, right)?)
}
fn set_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let new_ring = a.value(1);
    if equal(c, &attr::get(c, &f, "ring")?, &new_ring)? {
        return Ok(f);
    }
    let symbols = attr::get(c, &attr::get(c, &f, "ring")?, "symbols")?;
    if c.host.truthy(&compare::rich_not_equal(
        c,
        &symbols,
        &attr::get(c, &new_ring, "symbols")?,
    )?)? {
        let list = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
        let zip = base::global_value(c, "sympy.polys.rings", "zip", Value::Builtin("zip"))?;
        let old_symbols = attr::get(c, &attr::get(c, &f, "ring")?, "symbols")?;
        let new_symbols = attr::get(c, &new_ring, "symbols")?;
        let reordered = base::call_global(
            c,
            "sympy.polys.rings",
            "_dict_reorder",
            vec![f.clone(), old_symbols, new_symbols],
            vec![],
            |c, args| reorder(c, &args[0], &args[1], &args[2]),
        )?;
        let parts = iter::items(c, &reordered)?;
        // list(zip(*...)): zip stops at the shortest input and pulls inputs
        // left-to-right, including the final pull from the exhausted input.
        let zipped = if matches!(zip, Value::Builtin("zip")) {
            Value::List(zip_rows(c, parts)?)
        } else {
            base::construct(c, &zip, parts, vec![])?
        };
        let terms = if matches!(list, Value::Builtin("list")) {
            Value::List(iter::items(c, &zipped)?)
        } else {
            base::construct(c, &list, vec![zipped], vec![])?
        };
        let convert = attr::get(c, &new_ring, "from_terms")?;
        let domain = attr::get(c, &attr::get(c, &f, "ring")?, "domain")?;
        base::construct(c, &convert, vec![terms, domain], vec![])
    } else {
        let convert = attr::get(c, &new_ring, "from_dict")?;
        let domain = attr::get(c, &attr::get(c, &f, "ring")?, "domain")?;
        base::construct(c, &convert, vec![f, domain], vec![])
    }
}
fn zip_rows(c: &Ctx<'_>, parts: Vec<Value>) -> Result<Vec<Value>> {
    let cursors = parts
        .iter()
        .map(|p| iter::of(c, p))
        .collect::<Result<Vec<_>>>()?;
    let mut rows = Vec::new();
    if cursors.is_empty() {
        return Ok(rows);
    }
    loop {
        let mut row = Vec::new();
        for cursor in &cursors {
            let Some(value) = c.host.next_object(cursor)? else {
                return Ok(rows);
            };
            row.push(value);
        }
        rows.push(Value::Tuple(row));
    }
}

pub static DICT_REORDER: Op = Op::function(
    "_dict_reorder",
    "sympy.polys.polyutils._dict_reorder",
    &[
        pos("rep", Ty::Any),
        pos("gens", Ty::Any),
        pos("new_gens", Ty::Any),
    ],
    Ty::Any,
    |c, a| reorder(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects()
.source_documentation(Some("Reorder levels using dict representation. "));

const UTILS: &str = "sympy.polys.polyutils";
fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, UTILS, name, Value::Builtin(name))
}
fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    base::construct(c, function, args, vec![])
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    crate::ops::polys::sparse_element_general14::unpack_pair(c, value)
}
/// A zip loop must not collect its inputs before running its body: both
/// next() and the body may call user code or mutate a live view.
fn for_zip(
    c: &Ctx<'_>,
    left: &Value,
    right: &Value,
    mut body: impl FnMut(&Value, &Value) -> Result<()>,
) -> Result<()> {
    let function = global(c, "zip")?;
    if !matches!(function, Value::Builtin("zip")) {
        let value = invoke(c, &function, vec![left.clone(), right.clone()])?;
        let cursor = iter::of(c, &value)?;
        while let Some(row) = c.host.next_object(&cursor)? {
            let [a, b] = pair(c, &row)?;
            body(&a, &b)?;
        }
    } else {
        let a = iter::of(c, left)?;
        let b = iter::of(c, right)?;
        while let Some(a) = c.host.next_object(&a)? {
            let Some(b) = c.host.next_object(&b)? else {
                break;
            };
            body(&a, &b)?;
        }
    }
    Ok(())
}
fn check_dropped(c: &Ctx<'_>, index: &Value, used: &Value, monoms: &Value) -> Result<()> {
    if !slot::contains(c, used, index)? {
        let cursor = iter::of(c, monoms)?;
        while let Some(monom) = c.host.next_object(&cursor)? {
            if c.host.truthy(&slot::get_item(c, &monom, index)?)? {
                return Err(crate::NativeError::raised(
                    c,
                    UTILS,
                    "GeneratorsError",
                    vec![Value::str("unable to drop generators")],
                ));
            }
        }
    }
    Ok(())
}
fn reorder(c: &Ctx<'_>, rep: &Value, gens: &Value, new_gens: &Value) -> Result<Value> {
    let constructor = global(c, "list")?;
    let gens = if matches!(constructor, Value::Builtin("list")) {
        Value::Shared(list::new(iter::items(c, gens)?).object())
    } else {
        invoke(c, &constructor, vec![gens.clone()])?
    };
    let monoms = attr::call(c, rep, "keys", vec![])?;
    let coeffs = attr::call(c, rep, "values", vec![])?;
    // LOAD_GLOBAL range precedes LOAD_GLOBAL len and len(rep).
    let range = global(c, "range")?;
    let length = global(c, "len")?;
    let length = if matches!(length, Value::Builtin("len")) {
        Value::int(slot::len(c, rep)? as i64)
    } else {
        invoke(c, &length, vec![rep.clone()])?
    };
    let indexes = if matches!(range, Value::Builtin("range")) {
        let end = c.host.index_integer(&length)?.to_big();
        let mut index = num_bigint::BigInt::from(0);
        Value::iter(move || {
            if index >= end {
                return Ok(None);
            }
            let value = Value::Int(bela_core::Integer::from_big(index.clone()));
            index += 1;
            Ok(Some(value))
        })
    } else {
        invoke(c, &range, vec![length])?
    };
    let new_monoms = Value::Shared(list::new(vec![]).object());
    let cursor = iter::of(c, &indexes)?;
    while c.host.next_object(&cursor)?.is_some() {
        let row = Value::Shared(list::new(vec![]).object());
        attr::call(c, &new_monoms, "append", vec![row])?;
    }
    let constructor = global(c, "set")?;
    let used = if matches!(constructor, Value::Builtin("set")) {
        Value::Shared(set::new(c, set::Flavor::Set)?.object())
    } else {
        invoke(c, &constructor, vec![])?
    };
    let cursor = iter::of(c, new_gens)?;
    while let Some(generator) = c.host.next_object(&cursor)? {
        let result = (|| -> Result<()> {
            let index = attr::call(c, &gens, "index", vec![generator])?;
            attr::call(c, &used, "add", vec![index.clone()])?;
            for_zip(c, &monoms, &new_monoms, |monom, row| {
                // Capture append before evaluating M[j].
                attr::call_lazy(c, row, "append", || {
                    Ok(vec![slot::get_item(c, monom, &index)?])
                })
                .map(drop)
            })
        })();
        if let Err(error) = result {
            let mut value_error = global(c, "ValueError")?;
            if matches!(value_error, Value::Builtin(_)) {
                value_error = Value::Class("ValueError".into());
            }
            if !c.host.exception_matches(&error, &value_error)? {
                return Err(error);
            }
            let cursor = iter::of(c, &new_monoms)?;
            while let Some(row) = c.host.next_object(&cursor)? {
                attr::call(c, &row, "append", vec![Value::int(0)])?;
            }
        }
    }
    let enumerate = global(c, "enumerate")?;
    if matches!(enumerate, Value::Builtin("enumerate")) {
        let cursor = iter::of(c, &gens)?;
        let mut index = 0i64;
        while c.host.next_object(&cursor)?.is_some() {
            check_dropped(c, &Value::int(index), &used, &monoms)?;
            index += 1;
        }
    } else {
        let sequence = invoke(c, &enumerate, vec![gens])?;
        let cursor = iter::of(c, &sequence)?;
        while let Some(row) = c.host.next_object(&cursor)? {
            let [index, _] = pair(c, &row)?;
            check_dropped(c, &index, &used, &monoms)?;
        }
    }
    let map = global(c, "map")?;
    let tuple = global(c, "tuple")?;
    let rows = if matches!(map, Value::Builtin("map")) {
        let mut rows = iter::items(c, &new_monoms)?
            .into_iter()
            .map(|row| iter::items(c, &row).map(Value::Tuple))
            .collect::<Result<Vec<_>>>()?
            .into_iter();
        Value::iter(move || Ok(rows.next()))
    } else {
        invoke(c, &map, vec![tuple, new_monoms])?
    };
    Ok(Value::Tuple(vec![rows, coeffs]))
}
crate::register_ops! { POLYELEMENT_SET_RING, DICT_REORDER }
