//! Shared-table operations of `sympy.tensor.array.expressions.utils` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{base, dict, iter, slot};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;
use bela_core::Error;
use bela_tensor::array_expr as ae;
pub const MODULE: &str = "sympy.tensor.array.expressions.array_expressions";

/// `_get_mapping_from_subranks(subranks)`
pub static GET_MAPPING_FROM_SUBRANKS: Op = Op::function(
    "_get_mapping_from_subranks",
    "sympy.tensor.array.expressions.utils._get_mapping_from_subranks",
    &[pos("subranks", Ty::Any)],
    Ty::Any,
    get_mapping_from_subranks,
)
.borrow_objects();

pub fn get_mapping_from_subranks(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = fresh_dict(c)?;
    let ranks = enumerate_values(c, &a.value(0))?;
    let mut counter = 0;
    while let Some(pair) = c.host.next_object(&ranks)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        let values = range(c, &pair[1])?;
        while let Some(j) = c.host.next_object(&values)? {
            slot::set_item(
                c,
                &result,
                Value::int(counter),
                Value::Tuple(vec![pair[0].clone(), j]),
            )?;
            counter += 1;
        }
    }
    Ok(result)
}

/// `_array_contraction(expr, *contraction_indices, **kwargs)`
pub static ARRAY_CONTRACTION: Op = Op::function(
    "_array_contraction",
    "sympy.tensor.array.expressions.array_expressions._array_contraction",
    &[
        pos("expr", Ty::Expr),
        varargs("contraction_indices", Ty::Expr),
        varkw("kwargs"),
    ],
    Ty::Any,
    array_contraction,
)
.borrow_objects();

pub fn array_contraction(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![a.value(0)];
    args.extend(a.varargs.clone());
    canonical(c, "ArrayContraction", args, a.varkw.clone(), |c, args| {
        let expr = c.sympify_expr(&args[0])?;
        Ok(Value::Expr(ae::contraction::contraction(
            c.core,
            &expr,
            groups(c, &args[1..])?,
        )?))
    })
}

/// `_array_tensor_product(*args, **kwargs)`
pub static ARRAY_TENSOR_PRODUCT: Op = Op::function(
    "_array_tensor_product",
    "sympy.tensor.array.expressions.array_expressions._array_tensor_product",
    &[varargs("args", Ty::Expr), varkw("kwargs")],
    Ty::Any,
    array_tensor_product,
)
.borrow_objects();

pub fn array_tensor_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Preserve the previously adopted master coefficient/sum corrections;
    // kwargs still go through the live constructor, as in the old helper.
    if a.varkw.is_empty() {
        let values = a
            .varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(ae::product::tensor_product(c.core, values)?));
    }
    canonical(
        c,
        "ArrayTensorProduct",
        a.varargs.clone(),
        a.varkw.clone(),
        |c, args| {
            let exprs = args
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(ae::product::tensor_product(c.core, exprs)?))
        },
    )
}

/// `_array_diagonal(expr, *diagonal_indices, **kwargs)`
pub static ARRAY_DIAGONAL: Op = Op::function(
    "_array_diagonal",
    "sympy.tensor.array.expressions.array_expressions._array_diagonal",
    &[
        pos("expr", Ty::Expr),
        varargs("diagonal_indices", Ty::Expr),
        varkw("kwargs"),
    ],
    Ty::Any,
    array_diagonal,
)
.borrow_objects();

pub fn array_diagonal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![a.value(0)];
    args.extend(a.varargs.clone());
    let allow = a
        .varkw
        .iter()
        .find(|(k, _)| k == "allow_trivial_diags")
        .map(|(_, v)| v.clone());
    canonical(c, "ArrayDiagonal", args, a.varkw.clone(), |c, args| {
        let expr = c.sympify_expr(&args[0])?;
        let allow = match allow {
            Some(v) => c.host.truthy(&v)?,
            None => false,
        };
        Ok(Value::Expr(ae::diagonal::diagonal(
            c.core,
            &expr,
            groups(c, &args[1..])?,
            allow,
        )?))
    })
}

/// `_permute_dims(expr, permutation, **kwargs)`
pub static PERMUTE_DIMS: Op = Op::function(
    "_permute_dims",
    "sympy.tensor.array.expressions.array_expressions._permute_dims",
    &[
        pos("expr", Ty::Expr),
        pos("permutation", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    permute_dims,
)
.borrow_objects();

pub fn permute_dims(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    canonical(
        c,
        "PermuteDims",
        vec![a.value(0), a.value(1)],
        a.varkw.clone(),
        |c, args| {
            let expr = c.sympify_expr(&args[0])?;
            let perm = permutation(c, &args[1])?;
            Ok(Value::Expr(ae::permute::permute_dims(
                c.core, &expr, &perm,
            )?))
        },
    )
}

/// `_a2m_tensor_product(*args)`
pub static A2M_TENSOR_PRODUCT: Op = Op::function(
    "_a2m_tensor_product",
    "sympy.tensor.array.expressions.from_array_to_matrix._a2m_tensor_product",
    &[varargs("args", Ty::Expr)],
    Ty::Any,
    a2m_tensor_product,
)
.borrow_objects();

pub fn a2m_tensor_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values = a
        .varargs
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(ae::to_matrix::a2m_tensor_product(
        c.core, values,
    )?))
}

crate::register_ops! {
    GET_MAPPING_FROM_SUBRANKS,
    ARRAY_CONTRACTION,
    ARRAY_TENSOR_PRODUCT,
    ARRAY_DIAGONAL,
    PERMUTE_DIMS,
    A2M_TENSOR_PRODUCT,
    ARRAYCONTRACTION_PUSH_INDICES_DOWN,
    BUILD_PUSH_INDICES_DOWN_FUNC_TRANSFORMATION,
    APPLY_RECURSIVELY_OVER_NESTED_LISTS,
    PUSH_TRANSFORM,
}

pub fn fresh_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }
}
pub fn range(c: &Ctx<'_>, n: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        let f = base::global_value(
            c,
            "sympy.tensor.array.expressions.utils",
            "range",
            Value::Builtin("range"),
        )?;
        return iter::of(c, &c.host.call_object(&f, vec![n.clone()])?);
    }
    let n = c.index(n, "range")?;
    let mut i = 0;
    Ok(Value::iter(move || {
        if i >= n {
            return Ok(None);
        }
        let value = Value::int(i);
        i += 1;
        Ok(Some(value))
    }))
}
pub fn canonical(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    mut kwargs: Vec<(String, Value)>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    let class = base::global_value(c, MODULE, name, Value::Class(name.into()))?;
    if kwargs.iter().any(|(key, _)| key == "canonicalize") {
        let callable = if c.host.exports_containers() {
            base::function_str(c, &class)
        } else {
            format!("{MODULE}.{name}()")
        };
        return Err(Error::Type(format!(
            "{callable} got multiple values for keyword argument 'canonicalize'"
        ))
        .into());
    }
    kwargs.insert(0, ("canonicalize".into(), Value::Bool(true)));
    if c.host.exports_containers() {
        base::construct(c, &class, args, kwargs)
    } else {
        native(c, args)
    }
}
pub fn groups(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Vec<usize>>> {
    values
        .iter()
        .map(|group| {
            iter::items(c, group)?
                .iter()
                .map(|v| {
                    usize::try_from(c.index(v, "index")?)
                        .map_err(|_| Error::InvalidArgument("negative array index".into()).into())
                })
                .collect()
        })
        .collect()
}
pub fn permutation(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    if let Value::Expr(expr) = value
        && let Ok(af) = ae::perm::af_of(expr)
    {
        return Ok(af);
    }
    let values = iter::items(c, value)?;
    let values = values
        .iter()
        .map(|v| c.index(v, "index"))
        .collect::<Result<Vec<_>>>()?;
    Ok(ae::perm::from_array(&values)?)
}

/// `_push_indices_down(cls, contraction_indices, indices)`
pub static ARRAYCONTRACTION_PUSH_INDICES_DOWN: Op = Op::method(
    "ArrayContraction._push_indices_down",
    "sympy.tensor.array.expressions.array_expressions.ArrayContraction._push_indices_down",
    "ArrayContraction",
    &[
        pos("cls", Ty::Any),
        pos("contraction_indices", Ty::Any),
        pos("indices", Ty::Any),
    ],
    Ty::Any,
    arraycontraction_push_indices_down,
)
.classmethod()
.borrow_objects();

pub fn arraycontraction_push_indices_down(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flat = new_list(c, vec![])?;
    let rows = iter::of(c, &a.value(1))?;
    while let Some(row) = c.host.next_object(&rows)? {
        let values = iter::of(c, &row)?;
        while let Some(value) = c.host.next_object(&values)? {
            crate::object::attr::call(c, &flat, "append", vec![value])?;
        }
    }
    crate::object::attr::call(c, &flat, "sort", vec![])?;
    let build = base::global_value(
        c,
        MODULE,
        "_build_push_indices_down_func_transformation",
        Value::Builtin("_build_push_indices_down_func_transformation"),
    )?;
    let transform = call(c, &build, vec![flat])?;
    let apply = base::global_value(
        c,
        MODULE,
        "_apply_recursively_over_nested_lists",
        Value::Builtin("_apply_recursively_over_nested_lists"),
    )?;
    call(c, &apply, vec![transform, a.value(2)])
}

/// `_build_push_indices_down_func_transformation(flattened_contraction_indices)`
pub static BUILD_PUSH_INDICES_DOWN_FUNC_TRANSFORMATION: Op = Op::function(
    "_build_push_indices_down_func_transformation",
    "sympy.tensor.array.expressions.utils._build_push_indices_down_func_transformation",
    &[pos("flattened_contraction_indices", Ty::Any)],
    Ty::Any,
    build_push_indices_down_func_transformation,
)
.borrow_objects();

pub fn build_push_indices_down_func_transformation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flat = a.value(0);
    let last = slot::get_item(c, &flat, &Value::int(-1))?;
    let n = crate::raw_ops::binary(c, crate::Arith::Add, &last, &Value::int(2))?;
    let shifts = new_list(c, vec![])?;
    let values = range(c, &n)?;
    while let Some(i) = c.host.next_object(&values)? {
        if !slot::contains(c, &flat, &i)? {
            crate::object::attr::call(c, &shifts, "append", vec![i])?;
        }
    }
    Ok(crate::object::callable::function(
        crate::object::callable::Function {
            op: &PUSH_TRANSFORM,
            captures: Value::Tuple(vec![shifts]),
            capture_names: &["shifts"],
            defaults: vec![],
            name: "transform",
            module: UTILS,
            qualname: "_build_push_indices_down_func_transformation.<locals>.transform",
        },
    ))
}

/// `_apply_recursively_over_nested_lists(func, arr)`
pub static APPLY_RECURSIVELY_OVER_NESTED_LISTS: Op = Op::function(
    "_apply_recursively_over_nested_lists",
    "sympy.tensor.array.expressions.utils._apply_recursively_over_nested_lists",
    &[pos("func", Ty::Any), pos("arr", Ty::Any)],
    Ty::Any,
    apply_recursively_over_nested_lists,
)
.borrow_objects();

pub fn apply_recursively_over_nested_lists(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = a.value(0);
    let arr = a.value(1);
    let isinstance = base::global_value(c, UTILS, "isinstance", Value::Builtin("isinstance"))?;
    let tuple = base::global_value(c, UTILS, "tuple", Value::Builtin("tuple"))?;
    let list = base::global_value(c, UTILS, "list", Value::Builtin("list"))?;
    let seq = if c.host.exports_containers() {
        c.host.truthy(&c.host.call_object(
            &isinstance,
            vec![arr.clone(), Value::Tuple(vec![tuple, list])],
        )?)?
    } else {
        native_nested_sequence(&arr)?
            || c.host.instance_of(&arr, &tuple)?
            || c.host.instance_of(&arr, &list)?
    };
    if seq {
        let tuple = base::global_value(c, UTILS, "tuple", Value::Builtin("tuple"))?;
        let values = recursive_values(c, function, arr)?;
        if c.host.exports_containers() {
            c.host.call_object(&tuple, vec![values])
        } else {
            Ok(Value::Tuple(iter::items(c, &values)?))
        }
    } else {
        let isinstance = base::global_value(c, UTILS, "isinstance", Value::Builtin("isinstance"))?;
        let symtuple = base::global_value(c, UTILS, "Tuple", Value::Class("Tuple".into()))?;
        let seq = if c.host.exports_containers() {
            c.host.truthy(
                &c.host
                    .call_object(&isinstance, vec![arr.clone(), symtuple])?,
            )?
        } else {
            c.host.instance_of(&arr, &symtuple)?
        };
        if seq {
            let class = base::global_value(c, UTILS, "Tuple", Value::Class("Tuple".into()))?;
            crate::object::attr::call_lazy(c, &class, "fromiter", || {
                Ok(vec![recursive_values(c, function, arr)?])
            })
        } else {
            call(c, &function, vec![arr])
        }
    }
}

// Native literal containers and the general instance's builtin part do not
// go through the expression-only legacy Host::instance_of fallback.
pub fn native_nested_sequence(value: &Value) -> Result<bool> {
    if matches!(value, Value::Tuple(_) | Value::List(_)) || crate::object::list::of(value).is_some()
    {
        return Ok(true);
    }
    Ok(match crate::object::instance::base(value)? {
        Some(part) => {
            matches!(part, Value::Tuple(_) | Value::List(_))
                || crate::object::list::of(&part).is_some()
        }
        None => false,
    })
}

pub const UTILS: &str = "sympy.tensor.array.expressions.utils";
pub fn new_list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.list_value(&Value::Tuple(values))
    } else {
        Ok(Value::Shared(crate::object::list::new(values).object()))
    }
}
pub fn call(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if let Some(result) = crate::object::callable::call(c, function, &args, &[]) {
        return result;
    }
    if !c.host.exports_containers()
        && let Value::Builtin(name) = function
        && let Some(op) = crate::find(name)
    {
        let args = crate::bind(op, args, std::iter::empty::<(&str, Value)>())?;
        return op.run(c, &args);
    }
    c.host.call_object(function, args)
}
pub fn recursive_values(c: &Ctx<'_>, function: Value, arr: Value) -> Result<Value> {
    let values = iter::of(c, &arr)?;
    Ok(crate::object::generator::generator(
        vec![function, values],
        move |c, locals| {
            let Some(value) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            let recurse = base::global_value(
                c,
                UTILS,
                "_apply_recursively_over_nested_lists",
                Value::Builtin("_apply_recursively_over_nested_lists"),
            )?;
            Ok(Some(call(c, &recurse, vec![locals[0].clone(), value])?))
        },
    ))
}
pub static PUSH_TRANSFORM: Op = Op::function(
    "_array_push_down_transform",
    "sympy_bela._runtime.array_push_down_transform",
    &[pos("_captures", Ty::Any), pos("j", Ty::Any)],
    Ty::Any,
    |c, a| {
        let shifts = slot::get_item(c, &a.value(0), &Value::int(0))?;
        let j = a.value(1);
        let length = if c.host.exports_containers() {
            let len = base::global_value(c, UTILS, "len", Value::Builtin("len"))?;
            c.host.call_object(&len, vec![shifts.clone()])?
        } else {
            Value::int(slot::len(c, &shifts)? as i64)
        };
        if c.host.compare("<", &j, &length)? {
            slot::get_item(c, &shifts, &j)
        } else {
            let last = slot::get_item(c, &shifts, &Value::int(-1))?;
            let value = crate::raw_ops::binary(c, crate::Arith::Add, &j, &last)?;
            let length = if c.host.exports_containers() {
                let len = base::global_value(c, UTILS, "len", Value::Builtin("len"))?;
                c.host.call_object(&len, vec![shifts])?
            } else {
                Value::int(slot::len(c, &shifts)? as i64)
            };
            let value = crate::raw_ops::binary(c, crate::Arith::Sub, &value, &length)?;
            crate::raw_ops::binary(c, crate::Arith::Add, &value, &Value::int(1))
        }
    },
)
.borrow_objects();

pub fn enumerate_values(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let function = base::global_value(c, UTILS, "enumerate", Value::Builtin("enumerate"))?;
    if c.host.exports_containers() {
        return iter::of(c, &c.host.call_object(&function, vec![values.clone()])?);
    }
    let values = iter::of(c, values)?;
    let mut index = 0;
    Ok(crate::object::generator::generator(
        vec![values],
        move |c, locals| {
            let Some(value) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let out = Value::Tuple(vec![Value::int(index), value]);
            index += 1;
            Ok(Some(out))
        },
    ))
}
