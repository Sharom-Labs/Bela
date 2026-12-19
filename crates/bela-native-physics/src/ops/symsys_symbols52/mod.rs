//! Symbol discovery through live matrix fields, atom queries and set protocols.
use crate::object::{attr, base, iter, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const SYS: &str = "sympy.physics.mechanics.system";
const FUN: &str = "sympy.physics.mechanics.functions";
/// Use the module's live dynamicsymbols function and its mutable time attribute.
fn time(c: &Ctx<'_>, home: &str) -> Result<Value> {
    let function = base::global_value(c, home, "dynamicsymbols", Value::Builtin("_time52"))?;
    if matches!(function, Value::Builtin("_time52")) {
        Ok(Value::Expr(c.core.symbol("t")))
    } else {
        attr::get(c, &function, "_t")
    }
}
/// Full source matrix slicing (not an eager expression-tree conversion).
fn flat(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    slot::get_item(
        c,
        value,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )
}
/// Preserve iteration order when constructing the returned tuple.
fn tuple(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let it = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(v) = c.host.next_item(&it)? {
        out.push(v)
    }
    Ok(Value::Tuple(out))
}
/// A real hosted set when a runtime exists; otherwise the native set protocol.
fn empty(c: &Ctx<'_>) -> Result<Value> {
    Ok(Value::Shared(set::new(c, set::Flavor::Set)?.object()))
}
fn symbols(c: &Ctx<'_>, a: &Args, dynamic: bool) -> Result<Value> {
    let receiver = a.value(0);
    let rhs = attr::get(c, &receiver, "_comb_explicit_rhs")?;
    let expressions = if c.host.same_object(&rhs, &Value::None) {
        let matrix = flat(c, &attr::get(c, &receiver, "comb_implicit_mat")?)?;
        let rhs = flat(c, &attr::get(c, &receiver, "comb_implicit_rhs")?)?;
        raw_ops::binary(c, Arith::Add, &matrix, &rhs)?
    } else {
        flat(c, &attr::get(c, &receiver, "_comb_explicit_rhs")?)?
    };
    let mut result = empty(c)?;
    let it = iter::of(c, &expressions)?;
    while let Some(expr) = c.host.next_item(&it)? {
        let union = if c.host.runtime_mapping_keys() {
            Some(attr::get(c, &result, "union")?)
        } else {
            None
        };
        let next = if dynamic {
            let function =
                base::global_value(c, SYS, "find_dynamicsymbols", Value::Builtin("_find52"))?;
            if matches!(function, Value::Builtin("_find52")) {
                FIND.run(
                    c,
                    &crate::bind(&FIND, vec![expr], Vec::<(String, Value)>::new())?,
                )?
            } else {
                base::construct(c, &function, vec![expr], vec![])?
            }
        } else {
            attr::get(c, &expr, "free_symbols")?
        };
        result = if let Some(union) = union {
            base::construct(c, &union, vec![next], vec![])?
        } else {
            set::combine(c, &set::of(&result).expect("native set"), "union", &[next])?
        };
    }
    if dynamic {
        let union = if c.host.runtime_mapping_keys() {
            Some(attr::get(c, &result, "union")?)
        } else {
            None
        };
        let states = attr::get(c, &receiver, "_states")?;
        result = if let Some(union) = union {
            base::construct(c, &union, vec![states], vec![])?
        } else {
            set::combine(
                c,
                &set::of(&result).expect("native set"),
                "union",
                &[states],
            )?
        };
    } else {
        // A missing t is normal for autonomous algebraic/constant right-hand sides.
        let discard = if c.host.runtime_mapping_keys() {
            Some(attr::get(c, &result, "discard")?)
        } else {
            None
        };
        let t = time(c, SYS)?;
        if let Some(discard) = discard {
            base::construct(c, &discard, vec![t], vec![])?;
        } else {
            set::discard(c, &set::of(&result).expect("native set"), &t)?;
        }
    }
    tuple(c, &result)
}
fn dynamic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    symbols(c, a, true)
}
fn constant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    symbols(c, a, false)
}
fn find(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = time(c, FUN)?;
    let time_set = Value::Shared(set::from_items(c, set::Flavor::Set, vec![t])?.object());
    let exclude = a.value(1);
    let exclude = if c.truthy(&exclude)? {
        let function = base::global_value(c, FUN, "iterable", Value::Builtin("_iterable52"))?;
        let valid = if matches!(function, Value::Builtin("_iterable52")) {
            Value::Bool(
                c.host.iterable(&exclude)?
                    || crate::object::list::of(&exclude).is_some()
                    || set::of(&exclude).is_some(),
            )
        } else {
            base::construct(c, &function, vec![exclude.clone()], vec![])?
        };
        if !c.truthy(&valid)? {
            return Err(bela_core::Error::Type("exclude kwarg must be iterable".into()).into());
        }
        Value::Shared(set::from_iterable(c, set::Flavor::Set, &exclude)?.object())
    } else {
        empty(c)?
    };
    let mut expression = a.value(0);
    let vector = base::global_value(c, FUN, "Vector", Value::Class("Vector".into()))?;
    if c.host.instance_of(&expression, &vector)? {
        let frame = a.value(2);
        if c.host.same_object(&frame, &Value::None) {
            return Err(bela_core::Error::InvalidArgument(
                "You must provide reference_frame when passing a vector expression, got None."
                    .into(),
            )
            .into());
        }
        expression = attr::call(c, &expression, "to_matrix", vec![frame])?;
    }
    let atoms = attr::get(c, &expression, "atoms")?;
    let applied = base::global_value(c, FUN, "AppliedUndef", Value::Class("AppliedUndef".into()))?;
    let derivative = base::global_value(c, FUN, "Derivative", Value::Class("Derivative".into()))?;
    let atoms = base::construct(c, &atoms, vec![applied, derivative], vec![])?;
    let result = empty(c)?;
    let it = iter::of(c, &atoms)?;
    while let Some(atom) = c.host.next_item(&it)? {
        let free = attr::get(c, &atom, "free_symbols")?;
        let equal = if !c.host.runtime_mapping_keys() {
            let free = set::from_iterable(c, set::Flavor::Set, &free)?;
            Value::Bool(set::equal(
                c,
                &free,
                &set::of(&time_set).expect("time set"),
            )?)
        } else {
            c.host.rich_compare("==", &free, &time_set)?
        };
        if c.truthy(&equal)? {
            if !c.host.runtime_mapping_keys() {
                set::add(c, &set::of(&result).expect("result set"), atom)?;
            } else {
                attr::call(c, &result, "add", vec![atom])?;
            }
        }
    }
    // Both operands are exact sets created above; use the shared set kernel.
    set::combine(
        c,
        &set::of(&result).expect("owned result set"),
        "difference",
        &[exclude],
    )
}
pub static DYNAMIC: Op = Op::method(
    "SymbolicSystem.dynamic_symbols",
    "sympy.physics.mechanics.system.SymbolicSystem.dynamic_symbols",
    "SymbolicSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    dynamic,
)
.borrow_objects();
pub static CONSTANT: Op = Op::method(
    "SymbolicSystem.constant_symbols",
    "sympy.physics.mechanics.system.SymbolicSystem.constant_symbols",
    "SymbolicSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    constant,
)
.borrow_objects();
pub static FIND: Op = Op::function(
    "find_dynamicsymbols",
    "sympy.physics.mechanics.functions.find_dynamicsymbols",
    &[
        pos("expression", Ty::Any),
        opt("exclude", Ty::Any, Lit::None),
        opt("reference_frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    find,
)
.borrow_objects();
crate::register_ops! {DYNAMIC,CONSTANT,FIND}
