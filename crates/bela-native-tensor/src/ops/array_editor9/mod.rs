//! Shared-table operations of `sympy.tensor.array.expressions.array_expressions` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `__init__(self, element, indices: 'list[int | None] | None' = None)`
pub static ARGE_DUNDER_INIT: Op = Op::method(
    "_ArgE.__init__",
    "sympy.tensor.array.expressions.array_expressions._ArgE.__init__",
    "_ArgE",
    &[
        pos("self", Ty::Any),
        pos("element", Ty::Any),
        opt("indices", Ty::Any, Lit::None),
    ],
    Ty::Any,
    arge_dunder_init,
)
.annotations(&[("indices", "list[int | None] | None")])
.borrow_objects();

pub fn arge_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arge_init_impl(c, a)
}

/// `__str__(self)`
pub static ARGE_DUNDER_STR: Op = Op::method(
    "_ArgE.__str__",
    "sympy.tensor.array.expressions.array_expressions._ArgE.__str__",
    "_ArgE",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arge_dunder_str,
)
.borrow_objects();

pub fn arge_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arge_str_impl(c, a)
}

/// `__repr__(self)`
pub static ARGE_DUNDER_REPR: Op = Op::method(
    "_ArgE.__repr__",
    "sympy.tensor.array.expressions.array_expressions._ArgE.__repr__",
    "_ArgE",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arge_dunder_repr,
)
.borrow_objects();

pub fn arge_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arge_str_impl(c, a)
}

/// `get_rank(expr)`
pub static GET_RANK: Op = Op::function(
    "get_rank",
    "sympy.tensor.array.expressions.array_expressions.get_rank",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    get_rank,
)
.borrow_objects();

pub fn get_rank(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    rank_impl(c, &a.value(0))
}

crate::register_ops! {
    ARGE_DUNDER_INIT,
    ARGE_DUNDER_STR,
    ARGE_DUNDER_REPR,
    GET_RANK,
}
use crate::object::class::ClassSpec;
use crate::object::{attr, base, list, slot};

pub const MODULE: &str = "sympy.tensor.array.expressions.array_expressions";

pub fn global_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Class(name.into()))
}

pub fn rank_impl(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        return Ok(Value::int(bela_tensor::array_expr::shape::get_rank(
            expr,
        )?));
    }
    if c.host.instance_of(value, &global_class(c, "MatrixExpr")?)? {
        return Ok(Value::int(2));
    }
    // Preserve the already-adopted master #30132 correction: entries are
    // scalar, unlike SymPy 1.14's get_rank. See the existing known-difference.
    if c.host
        .instance_of(value, &global_class(c, "MatrixElement")?)?
    {
        return Ok(Value::int(0));
    }
    if c.host
        .instance_of(value, &global_class(c, "_CodegenArrayAbstract")?)?
    {
        return Ok(Value::int(
            slot::len(c, &attr::get(c, value, "shape")?)? as i64
        ));
    }
    if c.host.instance_of(value, &global_class(c, "NDimArray")?)? {
        return attr::call(c, value, "rank", vec![]);
    }
    if c.host.instance_of(value, &global_class(c, "Indexed")?)? {
        return attr::get(c, value, "rank");
    }
    if c.host
        .instance_of(value, &global_class(c, "IndexedBase")?)?
    {
        let shape = attr::get(c, value, "shape")?;
        return Ok(Value::int(if c.host.same_object(&shape, &Value::None) {
            -1
        } else {
            slot::len(c, &shape)? as i64
        }));
    }
    // Source hasattr reads the descriptor once, then expr.shape reads it again.
    if c.host.optional_attribute(value, "shape")?.is_some() {
        return Ok(Value::int(
            slot::len(c, &attr::get(c, value, "shape")?)? as i64
        ));
    }
    Ok(Value::int(0))
}

pub fn arge_init_impl(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "element", a.value(1))?;
    let indices = a.value(2);
    let indices = if c.host.same_object(&indices, &Value::None) {
        let rank = base::call_helper(c, MODULE, "get_rank", vec![a.value(1)], |c, args| {
            rank_impl(c, &args[0])
        })?;
        let count = c.host.index_integer(&rank)?;
        let count = if count.is_negative() {
            0
        } else {
            count
                .to_i64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or(bela_core::Error::Memory)?
        };
        let mut values = Vec::new();
        values
            .try_reserve(count)
            .map_err(|_| crate::NativeError::Memory)?;
        values.resize(count, Value::None);
        Value::Shared(list::new(values).object())
    } else {
        indices
    };
    attr::set(c, &this, "indices", indices)?;
    Ok(Value::None)
}

pub fn arge_str_impl(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // CPython lowers this constant-%s source expression to sequential
    // formatting: the element's __str__ can replace the indices attribute.
    let element = c.host.to_str(&attr::get(c, &this, "element")?)?;
    let indices = c.host.to_str(&attr::get(c, &this, "indices")?)?;
    Ok(Value::str(&format!("_ArgE({element}, {indices})")))
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.expressions.array_expressions._ArgE",
    name: "_ArgE",
    module: MODULE,
    properties: &[],
    methods: &[&ARGE_DUNDER_INIT, &ARGE_DUNDER_STR, &ARGE_DUNDER_REPR],
};
crate::register_classes! { CLASS, }
