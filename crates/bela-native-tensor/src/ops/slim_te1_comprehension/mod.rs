//! ArrayComprehensionMap and the remaining comprehension boundary helpers.
use super::array_comprehension13 as ac;
use super::slim_te1_protocol::*;
use crate::context::readers::value_error;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, slot};
use crate::op::{Lit, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};

pub static CHECK: Op = Op::function(
    "_slim_te1_ac_check_triples",
    "sympy_bela._runtime._slim_te1_ac_check_triples",
    &[pos("symbols", Ty::Any)],
    Ty::Any,
    |c, a| {
        check(c, &a.value(0))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static LIMITS: Op = Op::function(
    "_slim_te1_ac_check_limits",
    "sympy_bela._runtime._slim_te1_ac_check_limits",
    &[pos("limits", Ty::Any)],
    Ty::Any,
    |c, a| ac::limits(c, &a.value(0)),
)
.borrow_objects();
pub static SHAPE_OP: Op = Op::function(
    "_slim_te1_ac_shape",
    "sympy_bela._runtime._slim_te1_ac_shape",
    &[pos("limits", Ty::Any)],
    Ty::Any,
    |c, a| {
        let shape = ac::calculate_shape(c, &a.value(0))?;
        let size = ac::calculate_size(c, &shape)?;
        Ok(Value::Tuple(vec![shape, size]))
    },
)
.borrow_objects();
pub static IS_LAMBDA: Op = Op::function(
    "_slim_te1_ac_is_lambda",
    "sympy_bela._runtime._slim_te1_ac_is_lambda",
    &[pos("v", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(is_lambda(c, &a.value(0))?)),
)
.borrow_objects();
pub static EXPAND: Op = Op::function(
    "_slim_te1_ac_expand",
    "sympy_bela._runtime._slim_te1_ac_expand",
    &[
        pos("function", Ty::Any),
        pos("limits", Ty::Any),
        pos("shape", Ty::Any),
        opt("lambda_", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| expand(c, a.value(0), a.value(1), a.value(2), a.value(3)),
)
.borrow_objects();
pub static MAP_NEW: Op = Op::method(
    "ArrayComprehensionMap.__new__",
    "sympy.tensor.array.array_comprehension.ArrayComprehensionMap.__new__",
    "ArrayComprehensionMap",
    &[
        pos("cls", Ty::Any),
        pos("function", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("assumptions"),
    ],
    Ty::Any,
    map_new,
)
.staticmethod()
.borrow_objects();
pub static MAP_EXPAND: Op = Op::method(
    "ArrayComprehensionMap._expand_array",
    "sympy.tensor.array.array_comprehension.ArrayComprehensionMap._expand_array",
    "ArrayComprehensionMap",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let owner = a.value(0);
        expand(
            c,
            attr::get(c, &owner, "function")?,
            attr::get(c, &owner, "_limits")?,
            attr::get(c, &owner, "shape")?,
            attr::get(c, &owner, "_lambda")?,
        )
    },
)
.borrow_objects();
crate::register_ops! {CHECK,LIMITS,SHAPE_OP,IS_LAMBDA,EXPAND,MAP_NEW,MAP_EXPAND}
fn check(c: &Ctx<'_>, symbols: &Value) -> Result<()> {
    let it = c.host.iterator(symbols)?;
    while let Some(limit) = c.host.next_object(&it)? {
        if slot::len(c, &limit)? != 3 {
            return Err(value_error(
                "ArrayComprehension requires values lower and upper bound for the expression",
            ));
        }
    }
    Ok(())
}
fn is_lambda(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(instance(c, v, "types", "FunctionType")?
        && c.host
            .eq(&attr::get(c, v, "__name__")?, &Value::str("<lambda>"))?)
}
fn map_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    check(c, &Value::Tuple(a.varargs.clone()))?;
    if !is_lambda(c, &a.value(1))? {
        return Err(value_error("Data type not supported"));
    }
    let limits = ac::limits(c, &Value::Tuple(a.varargs.clone()))?;
    let args = list(c, &limits)?;
    let cls = a.value(0);
    let owner = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named(ac::MODULE, "Basic"),
            "__new__",
            std::iter::once(cls.clone()).chain(args).collect(),
            a.varkw.clone(),
        )?
    } else {
        if let Some((key, _)) = a.varkw.first() {
            return Err(crate::context::readers::type_error(format!(
                "Basic.__new__() got an unexpected keyword argument '{key}'"
            )));
        }
        crate::object::class::basic_new(c, &CLASS, &c.host.class_identity(&cls)?, &args)?
    };
    let limits = attr::get(c, &owner, "args")?;
    attr::set(c, &owner, "_limits", limits.clone())?;
    let shape = ac::calculate_shape(c, &limits)?;
    let size = ac::calculate_size(c, &shape)?;
    let rank = slot::len(c, &shape)?;
    attr::set(c, &owner, "_shape", shape)?;
    attr::set(c, &owner, "_loop_size", size)?;
    attr::set(c, &owner, "_rank", Value::int_u64(rank as u64))?;
    attr::set(c, &owner, "_lambda", a.value(1))?;
    Ok(owner)
}
fn expand(
    c: &Ctx<'_>,
    function: Value,
    limits: Value,
    shape: Value,
    lambda: Value,
) -> Result<Value> {
    let mut ranges = vec![];
    let mut vars = vec![];
    for limit in list(c, &limits)? {
        let [var, inf, sup] = ac::unpack(c, &limit)?;
        ranges.push((integer(c, &inf)?, integer(c, &sup)?));
        vars.push(var);
    }
    let mut result = vec![];
    for values in bela_tensor::array::index_product::IndexProduct::new(ranges) {
        let value = if none(c, &lambda) {
            let mut value = function.clone();
            for (var, x) in vars.iter().zip(&values) {
                value = attr::call(c, &value, "subs", vec![var.clone(), Value::int(*x)])?;
            }
            value
        } else {
            let code = attr::get(c, &lambda, "__code__")?;
            let count = integer(c, &attr::get(c, &code, "co_argcount")?)?;
            match count {
                0 => base::construct(c, &lambda, vec![], vec![])?,
                1 => {
                    let mut product = Value::int(values[0]);
                    for x in &values[1..] {
                        product = c.host.mul(c.core, &product, &Value::int(*x))?;
                    }
                    base::construct(c, &lambda, vec![product], vec![])?
                }
                _ => lambda.clone(),
            }
        };
        result.push(value);
    }
    constructor(
        c,
        "sympy",
        "ImmutableDenseNDimArray",
        vec![Value::List(result), shape],
    )
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.array_comprehension.ArrayComprehensionMap",
    name: "ArrayComprehensionMap",
    module: ac::MODULE,
    properties: &[],
    methods: &[&MAP_NEW, &MAP_EXPAND],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&ac::CLASS],
    layout: Layout::BasicBacked,
};
crate::register_classes! {CLASS}
crate::register_shapes! {SHAPE}
