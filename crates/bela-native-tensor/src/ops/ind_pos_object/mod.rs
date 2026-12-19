//! `sympy.tensor.array.expressions.array_expressions._IndPos` on the
//! generic object model: a plain dict-layout class whose `__iter__` is a
//! generator (`yield from [self.arg, self.rel]`), the proof family of the
//! native generator kind (`object::generator`, contract A3.4, gap G7).
//!
//! Based on earlier array-position design:
//! the kernels are the same, the generator now keeps its receiver and its
//! pending items in its frame, where Python's collector sees them.
use crate::object::{attr, class::ClassSpec, generator};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! {
    INDPOS_INIT,
    INDPOS_ITER,
    INDPOS_STR,
    INDPOS_REPR,
}
crate::register_classes! { CLASS, }

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.expressions.array_expressions._IndPos",
    name: "_IndPos",
    module: "sympy.tensor.array.expressions.array_expressions",
    properties: &[],
    methods: &[&INDPOS_INIT, &INDPOS_ITER, &INDPOS_STR, &INDPOS_REPR],
};

pub static INDPOS_INIT: Op = Op::method(
    "_IndPos.__init__",
    "sympy.tensor.array.expressions.array_expressions._IndPos.__init__",
    "_IndPos",
    &[
        pos("self", Ty::Any),
        pos("arg", Ty::Any),
        pos("rel", Ty::Any),
    ],
    Ty::Any,
    init,
)
.annotations(&[("arg", "int"), ("rel", "int")])
.borrow_objects();

/// `self.arg = arg; self.rel = rel`.
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "arg", a.value(1))?;
    attr::set(c, &this, "rel", a.value(2))?;
    Ok(Value::None)
}

pub static INDPOS_ITER: Op = Op::method(
    "_IndPos.__iter__",
    "sympy.tensor.array.expressions.array_expressions._IndPos.__iter__",
    "_IndPos",
    &[pos("self", Ty::Any)],
    Ty::Any,
    iter,
)
.borrow_objects();

/// `yield from [self.arg, self.rel]`: the list is built at the first
/// `next()`, not at `iter()`; the frame keeps `self` and the list iterator
/// until the generator finishes.
fn iter(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(generator::generator(vec![a.value(0)], |c, locals| {
        if locals.len() == 1 {
            let this = locals[0].clone();
            let items = vec![attr::get(c, &this, "arg")?, attr::get(c, &this, "rel")?];
            let list = Value::Shared(crate::object::list::new(items).object());
            locals.push(crate::object::iter::of(c, &list)?);
        }
        match &locals[1] {
            Value::Iter(cell) => (cell.lock().map_err(crate::object::poisoned)?)(),
            other => c.host.next_object(other),
        }
    }))
}

pub static INDPOS_STR: Op = Op::method(
    "_IndPos.__str__",
    "sympy.tensor.array.expressions.array_expressions._IndPos.__str__",
    "_IndPos",
    &[pos("self", Ty::Any)],
    Ty::Any,
    text,
)
.borrow_objects();

pub static INDPOS_REPR: Op = Op::method(
    "_IndPos.__repr__",
    "sympy.tensor.array.expressions.array_expressions._IndPos.__repr__",
    "_IndPos",
    &[pos("self", Ty::Any)],
    Ty::Any,
    text,
)
.borrow_objects();

/// `"_IndPos(%i, %i)" % (self.arg, self.rel)`: the runtime's own `%`
/// when there is one; natively `%i` of a real number.
fn text(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let arg = attr::get(c, &this, "arg")?;
    let rel = attr::get(c, &this, "rel")?;
    if c.host.exports_containers() {
        return c.host.call_method_preserving(
            &Value::str("_IndPos(%i, %i)"),
            "__mod__",
            vec![Value::Tuple(vec![arg, rel])],
            vec![],
        );
    }
    fn integer_text(c: &Ctx<'_>, value: &Value) -> Result<String> {
        if !matches!(
            value,
            Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_)
        ) {
            return Err(bela_core::Error::Type(format!(
                "%i format: a real number is required, not {}",
                c.host.type_name(value)
            ))
            .into());
        }
        Ok(c.host.int(value)?.to_string())
    }
    Ok(Value::str(&format!(
        "_IndPos({}, {})",
        integer_text(c, &arg)?,
        integer_text(c, &rel)?
    )))
}
