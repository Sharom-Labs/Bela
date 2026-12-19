#![allow(clippy::unnecessary_wraps)]
//! Shared-table operations of `sympy.tensor.array.array_comprehension` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;
use bela_core::Error;

/// `__new__(cls, function, *symbols, **assumptions)`
pub static ARRAYCOMPREHENSION_DUNDER_NEW: Op = Op::method(
    "ArrayComprehension.__new__",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.__new__",
    "ArrayComprehension",
    &[
        pos("cls", Ty::Any),
        pos("function", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("assumptions"),
    ],
    Ty::Any,
    arraycomprehension_dunder_new,
)
.staticmethod()
.borrow_objects();

pub fn arraycomprehension_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `rank(self)`
pub static ARRAYCOMPREHENSION_RANK: Op = Op::method(
    "ArrayComprehension.rank",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.rank",
    "ArrayComprehension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arraycomprehension_rank,
)
.borrow_objects();

pub fn arraycomprehension_rank(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `__len__(self)`
pub static ARRAYCOMPREHENSION_DUNDER_LEN: Op = Op::method(
    "ArrayComprehension.__len__",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.__len__",
    "ArrayComprehension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arraycomprehension_dunder_len,
)
.borrow_objects();

pub fn arraycomprehension_dunder_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `_check_limits_validity(cls, function, limits)`
pub static ARRAYCOMPREHENSION_CHECK_LIMITS_VALIDITY: Op = Op::method(
    "ArrayComprehension._check_limits_validity",
    "sympy.tensor.array.array_comprehension.ArrayComprehension._check_limits_validity",
    "ArrayComprehension",
    &[
        pos("cls", Ty::Any),
        pos("function", Ty::Any),
        pos("limits", Ty::Any),
    ],
    Ty::Any,
    arraycomprehension_check_limits_validity,
)
.classmethod()
.borrow_objects();

pub fn arraycomprehension_check_limits_validity(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `_calculate_shape_from_limits(cls, limits)`
pub static ARRAYCOMPREHENSION_CALCULATE_SHAPE_FROM_LIMITS: Op = Op::method(
    "ArrayComprehension._calculate_shape_from_limits",
    "sympy.tensor.array.array_comprehension.ArrayComprehension._calculate_shape_from_limits",
    "ArrayComprehension",
    &[pos("cls", Ty::Any), pos("limits", Ty::Any)],
    Ty::Any,
    arraycomprehension_calculate_shape_from_limits,
)
.classmethod()
.borrow_objects();

pub fn arraycomprehension_calculate_shape_from_limits(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `_calculate_loop_size(cls, shape)`
pub static ARRAYCOMPREHENSION_CALCULATE_LOOP_SIZE: Op = Op::method(
    "ArrayComprehension._calculate_loop_size",
    "sympy.tensor.array.array_comprehension.ArrayComprehension._calculate_loop_size",
    "ArrayComprehension",
    &[pos("cls", Ty::Any), pos("shape", Ty::Any)],
    Ty::Any,
    arraycomprehension_calculate_loop_size,
)
.classmethod()
.borrow_objects();

pub fn arraycomprehension_calculate_loop_size(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `doit(self, **hints)`
pub static ARRAYCOMPREHENSION_DOIT: Op = Op::method(
    "ArrayComprehension.doit",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.doit",
    "ArrayComprehension",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    arraycomprehension_doit,
)
.borrow_objects();

pub fn arraycomprehension_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `_expand_array(self)`
pub static ARRAYCOMPREHENSION_EXPAND_ARRAY: Op = Op::method(
    "ArrayComprehension._expand_array",
    "sympy.tensor.array.array_comprehension.ArrayComprehension._expand_array",
    "ArrayComprehension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arraycomprehension_expand_array,
)
.borrow_objects();

pub fn arraycomprehension_expand_array(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `_get_element(self, values)`
pub static ARRAYCOMPREHENSION_GET_ELEMENT: Op = Op::method(
    "ArrayComprehension._get_element",
    "sympy.tensor.array.array_comprehension.ArrayComprehension._get_element",
    "ArrayComprehension",
    &[pos("self", Ty::Any), pos("values", Ty::Any)],
    Ty::Any,
    arraycomprehension_get_element,
)
.borrow_objects();

pub fn arraycomprehension_get_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `tolist(self)`
pub static ARRAYCOMPREHENSION_TOLIST: Op = Op::method(
    "ArrayComprehension.tolist",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.tolist",
    "ArrayComprehension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arraycomprehension_tolist,
)
.borrow_objects();

pub fn arraycomprehension_tolist(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

/// `tomatrix(self)`
pub static ARRAYCOMPREHENSION_TOMATRIX: Op = Op::method(
    "ArrayComprehension.tomatrix",
    "sympy.tensor.array.array_comprehension.ArrayComprehension.tomatrix",
    "ArrayComprehension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    arraycomprehension_tomatrix,
)
.borrow_objects();

pub fn arraycomprehension_tomatrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    kernel(c, a)
}

crate::register_ops! {
    ARRAYCOMPREHENSION_DUNDER_NEW,
    ARRAYCOMPREHENSION_RANK,
    ARRAYCOMPREHENSION_DUNDER_LEN,
    ARRAYCOMPREHENSION_CHECK_LIMITS_VALIDITY,
    ARRAYCOMPREHENSION_CALCULATE_SHAPE_FROM_LIMITS,
    ARRAYCOMPREHENSION_CALCULATE_LOOP_SIZE,
    ARRAYCOMPREHENSION_DOIT,
    ARRAYCOMPREHENSION_EXPAND_ARRAY,
    ARRAYCOMPREHENSION_GET_ELEMENT,
    ARRAYCOMPREHENSION_TOLIST,
    ARRAYCOMPREHENSION_TOMATRIX,
}

use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, compare, iter, slot};
use crate::{Arith, NativeError};
pub const MODULE: &str = "sympy.tensor.array.array_comprehension";

pub fn error(message: &str) -> NativeError {
    Error::InvalidArgument(message.into()).into()
}
pub fn unpack<const N: usize>(c: &Ctx<'_>, value: &Value) -> Result<[Value; N]> {
    let it = c.host.unpack_iterator(value)?;
    let mut out = Vec::new();
    for _ in 0..N {
        out.push(c.host.next_object(&it)?.ok_or_else(|| {
            error(&format!(
                "not enough values to unpack (expected {N}, got {})",
                out.len()
            ))
        })?);
    }
    if c.host.next_object(&it)?.is_some() {
        return Err(error(&format!("too many values to unpack (expected {N})")));
    }
    Ok(out.try_into().unwrap())
}
pub fn strict(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    base::call_global(
        c,
        MODULE,
        "_sympify",
        vec![value.clone()],
        vec![],
        |c, args| strict_native(c, &args[0]),
    )
}
pub fn strict_native(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    c.host.sympify_with(
        c.core,
        value,
        &crate::context::SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )
}
pub fn symbolic_tuple(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let cls = base::global_value(c, MODULE, "Tuple", Value::Class("Tuple".into()))?;
        c.host.call_kw_preserving(&cls, values, vec![])
    } else {
        Ok(Value::Expr(
            c.core.tuple(
                &values
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        ))
    }
}
pub fn bound_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Class(name.into()))
}
pub fn limits(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let iterator = iter::of(c, value)?;
    let mut out = Vec::new();
    while let Some(limit) = c.host.next_object(&iterator)? {
        let [var, inf, sup] = unpack(c, &limit)?;
        let var = strict(c, &var)?;
        let inf = strict(c, &inf)?;
        let sup = if matches!(sup, Value::List(_))
            || crate::object::list::of(&sup).is_some()
            || c.host
                .instance_of(&sup, &Value::Class("builtins.list".into()))?
        {
            symbolic_tuple(c, iter::items(c, &sup)?)?
        } else {
            strict(c, &sup)?
        };
        out.push(symbolic_tuple(
            c,
            vec![var.clone(), inf.clone(), sup.clone()],
        )?);
        for bound in [&inf, &sup] {
            if !c.host.instance_of(bound, &bound_class(c, "Expr")?)? {
                return Err(Error::Type(
                    "Bounds should be an Expression(combination of Integer and Symbol)".into(),
                )
                .into());
            }
            let restricted = attr::call(
                c,
                bound,
                "atoms",
                vec![bound_class(c, "Symbol")?, bound_class(c, "Integer")?],
            )?;
            let all = attr::call(c, bound, "atoms", vec![])?;
            let restricted = crate::object::copy::adopt_snapshot(c, restricted)?;
            let all = crate::object::copy::adopt_snapshot(c, all)?;
            if !compare::equal(c, &restricted, &all)? {
                return Err(Error::Type(
                    "Bounds should be an Expression(combination of Integer and Symbol)".into(),
                )
                .into());
            }
        }
        let greater = if c.host.exports_containers() {
            c.host.rich_compare(">", &inf, &sup)?
        } else {
            Value::Expr(c.core.relational(
                bela_core::Compound::StrictGreaterThan,
                &c.sympify_expr(&inf)?,
                &c.sympify_expr(&sup)?,
            )?)
        };
        if compare::equal(c, &greater, &Value::Bool(true))? {
            return Err(error("Lower bound should be inferior to upper bound"));
        }
        if slot::contains(c, &attr::get(c, &inf, "free_symbols")?, &var)?
            || slot::contains(c, &attr::get(c, &sup, "free_symbols")?, &var)?
        {
            return Err(error("Variable should not be part of its bounds"));
        }
    }
    crate::object::copy::adopt_snapshot(c, c.host.adopt(&Value::List(out))?)
}
pub fn calculate_shape(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let mut out = Vec::new();
    let it = iter::of(c, value)?;
    while let Some(limit) = c.host.next_object(&it)? {
        let [_, inf, sup] = unpack(c, &limit)?;
        let difference = crate::raw_ops::binary(c, Arith::Sub, &sup, &inf)?;
        out.push(crate::raw_ops::binary(
            c,
            Arith::Add,
            &difference,
            &Value::int(1),
        )?);
    }
    Ok(Value::Tuple(out))
}
pub fn calculate_size(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.truthy(value)? {
        return Ok(Value::int(0));
    }
    let it = iter::of(c, value)?;
    let mut out = Value::int(1);
    while let Some(length) = c.host.next_object(&it)? {
        out = crate::raw_ops::binary(c, Arith::Mul, &out, &length)?;
    }
    Ok(out)
}
pub fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for limit in &a.varargs {
        if slot::len(c, limit)? != 3 {
            return Err(error(
                "ArrayComprehension requires values lower and upper bound for the expression",
            ));
        }
    }
    let cls = a.value(0);
    let function = base::call_global(c, MODULE, "sympify", vec![a.value(1)], vec![], |c, args| {
        static SYMPIFY: crate::operation_ref::OperationRef =
            crate::operation_ref::OperationRef::new("sympify");
        let op = &*SYMPIFY;
        op.run(
            c,
            &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
        )
    })?;
    let mut args = vec![function];
    let checked = attr::call(
        c,
        &cls,
        "_check_limits_validity",
        vec![a.value(1), Value::Tuple(a.varargs.clone())],
    )?;
    args.extend(iter::items(c, &checked)?);
    let obj = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named(MODULE, "Basic"),
            "__new__",
            std::iter::once(cls.clone()).chain(args).collect(),
            a.varkw.clone(),
        )?
    } else {
        if let Some((name, _)) = a.varkw.first() {
            return Err(Error::Type(format!(
                "Basic.__new__() got an unexpected keyword argument '{name}'"
            ))
            .into());
        }
        let identity = c.host.class_identity(&cls)?;
        let info = identity.info()?;
        let spec = crate::object::class::spec(&format!("{}.{}", info.module, info.name))
            .ok_or_else(|| Error::Type("unregistered native Basic class".into()))?;
        crate::object::class::basic_new(c, spec, &identity, &args)?
    };
    let args = attr::get(c, &obj, "_args")?;
    let limits = Value::Tuple(iter::items(c, &args)?.into_iter().skip(1).collect());
    attr::set(c, &obj, "_limits", limits)?;
    let shape = attr::call(
        c,
        &cls,
        "_calculate_shape_from_limits",
        vec![attr::get(c, &obj, "_limits")?],
    )?;
    attr::set(c, &obj, "_shape", shape)?;
    let rank = slot::len(c, &attr::get(c, &obj, "_shape")?)?;
    attr::set(c, &obj, "_rank", Value::int_u64(rank as u64))?;
    let size = attr::call(
        c,
        &cls,
        "_calculate_loop_size",
        vec![attr::get(c, &obj, "_shape")?],
    )?;
    attr::set(c, &obj, "_loop_size", size)?;
    Ok(obj)
}
pub fn get_element(c: &Ctx<'_>, owner: &Value, values: &Value) -> Result<Value> {
    let mut result = attr::get(c, owner, "function")?;
    if c.host.exports_containers() {
        let zip = builtin(c, "zip")?;
        let vars = attr::get(c, owner, "variables")?;
        let pairs = c.host.call_object(&zip, vec![vars, values.clone()])?;
        let pairs = iter::of(c, &pairs)?;
        while let Some(pair) = c.host.next_object(&pairs)? {
            let [var, value] = unpack(c, &pair)?;
            result = attr::call(c, &result, "subs", vec![var, value])?;
        }
        return Ok(result);
    }
    let vars = attr::get(c, owner, "variables")?;
    let left = iter::of(c, &vars)?;
    let right = iter::of(c, values)?;
    while let Some(var) = c.host.next_object(&left)? {
        let Some(value) = c.host.next_object(&right)? else {
            break;
        };
        result = attr::call(c, &result, "subs", vec![var, value])?;
    }
    Ok(result)
}
pub fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
pub fn expand(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        // Iterator primitives belong to the runtime, not a frontend array
        // algorithm. Resolve product before evaluating its starred operands.
        let itertools = base::global_value(c, MODULE, "itertools", Value::None)?;
        let product = attr::get(c, &itertools, "product")?;
        let limits = attr::get(c, owner, "_limits")?;
        let limits = iter::of(c, &limits)?;
        let mut ranges = Vec::new();
        while let Some(limit) = c.host.next_object(&limits)? {
            let [_, inf, sup] = unpack(c, &limit)?;
            let range = builtin(c, "range")?;
            let end = crate::raw_ops::binary(c, Arith::Add, &sup, &Value::int(1))?;
            ranges.push(c.host.call_object(&range, vec![inf, end])?);
        }
        let values = c.host.call_object(&product, ranges)?;
        let values = iter::of(c, &values)?;
        let mut result = Vec::new();
        while let Some(value) = c.host.next_object(&values)? {
            result.push(attr::call(c, owner, "_get_element", vec![value])?);
        }
        return expanded(c, owner, result);
    }
    let limits = attr::get(c, owner, "_limits")?;
    let mut ranges = Vec::new();
    let it = iter::of(c, &limits)?;
    while let Some(limit) = c.host.next_object(&it)? {
        let [_, inf, sup] = unpack(c, &limit)?;
        let end = crate::raw_ops::binary(c, Arith::Add, &sup, &Value::int(1))?;
        let start = c.host.index_integer(&inf)?;
        let end = c.host.index_integer(&end)?;
        let mut range = Vec::new();
        let mut value = start;
        while value < end {
            range.try_reserve(1).map_err(|_| NativeError::Memory)?;
            range.push(Value::Int(value.clone()));
            value = value.add(&1.into());
        }
        ranges.push(range);
    }
    let mut result = Vec::new();
    if ranges.iter().all(|r| !r.is_empty()) {
        let mut indices = vec![0; ranges.len()];
        loop {
            let values = Value::Tuple(
                ranges
                    .iter()
                    .zip(&indices)
                    .map(|(r, &i)| r[i].clone())
                    .collect(),
            );
            result.try_reserve(1).map_err(|_| NativeError::Memory)?;
            result.push(attr::call(c, owner, "_get_element", vec![values])?);
            let mut cursor = indices.len();
            loop {
                if cursor == 0 {
                    return expanded(c, owner, result);
                }
                cursor -= 1;
                indices[cursor] += 1;
                if indices[cursor] < ranges[cursor].len() {
                    break;
                }
                indices[cursor] = 0;
            }
        }
    }
    expanded(c, owner, result)
}
pub fn expanded(c: &Ctx<'_>, owner: &Value, values: Vec<Value>) -> Result<Value> {
    let shape = attr::get(c, owner, "shape")?;
    if c.host.exports_containers() {
        let class = bound_class(c, "ImmutableDenseNDimArray")?;
        return c
            .host
            .call_kw_preserving(&class, vec![Value::List(values), shape], vec![]);
    }
    let shape = iter::items(c, &shape)?
        .iter()
        .map(|v| {
            let n = c.host.index_integer(v)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
            usize::try_from(n).map_err(|_| error("array shape must be non-negative"))
        })
        .collect::<Result<Vec<_>>>()?;
    let values = values
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let array = bela_tensor::array::Array {
        shape,
        storage: bela_tensor::array::Storage::Dense(values),
    };
    super::arrays::methods::output(
        c,
        array,
        bela_tensor::array::snapshot::Class::ImmutableDense,
        None,
    )
}
pub fn kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    match a.op.short_name() {
        "__new__" => construct(c, a),
        "rank" => attr::get(c, &owner, "_rank"),
        "__len__" => {
            if c.truthy(&attr::get(
                c,
                &attr::get(c, &owner, "_loop_size")?,
                "free_symbols",
            )?)? {
                return Err(error("Symbolic length is not supported"));
            }
            attr::get(c, &owner, "_loop_size")
        }
        "_check_limits_validity" => limits(c, &a.value(2)),
        "_calculate_shape_from_limits" => calculate_shape(c, &a.value(1)),
        "_calculate_loop_size" => calculate_size(c, &a.value(1)),
        "doit" => {
            if c.truthy(&attr::get(c, &owner, "is_shape_numeric")?)? {
                attr::call(c, &owner, "_expand_array", vec![])
            } else {
                Ok(owner)
            }
        }
        "_expand_array" => expand(c, &owner),
        "_get_element" => get_element(c, &owner, &a.value(1)),
        "tolist" => {
            if !c.truthy(&attr::get(c, &owner, "is_shape_numeric")?)? {
                return Err(error("A symbolic array cannot be expanded to a list"));
            }
            let expanded = attr::call(c, &owner, "_expand_array", vec![])?;
            attr::call(c, &expanded, "tolist", vec![])
        }
        "tomatrix" => {
            if !c.truthy(&attr::get(c, &owner, "is_shape_numeric")?)? {
                return Err(error("A symbolic array cannot be expanded to a matrix"));
            }
            if !compare::equal(c, &attr::get(c, &owner, "_rank")?, &Value::int(2))? {
                return Err(error("Dimensions must be of size of 2"));
            }
            let expanded = attr::call(c, &owner, "_expand_array", vec![])?;
            let matrix = attr::call(c, &expanded, "tomatrix", vec![])?;
            // Matrix(Matrix(...)) is a copy, including for a replacement's result.
            if c.host.exports_containers() {
                let class = base::global_value(
                    c,
                    "sympy.matrices",
                    "Matrix",
                    Value::Class("MutableDenseMatrix".into()),
                )?;
                c.host.call_kw_preserving(&class, vec![matrix], vec![])
            } else {
                Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
                    c.host.matrix(&matrix)?,
                    crate::MatrixClass::MutableDense,
                ))))
            }
        }
        _ => unreachable!(),
    }
}
pub fn function(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    slot::get_item(c, &attr::get(c, owner, "_args")?, &Value::int(0))
}
pub fn stored_limits(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    attr::get(c, owner, "_limits")
}
pub fn stored_shape(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    attr::get(c, owner, "_shape")
}
pub fn variables(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    variable_list(c, owner, false)
}
pub fn bound_symbols(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    variable_list(c, owner, true)
}
pub fn variable_list(c: &Ctx<'_>, owner: &Value, bounded: bool) -> Result<Value> {
    let limits = attr::get(c, owner, "_limits")?;
    let it = iter::of(c, &limits)?;
    let mut values = Vec::new();
    while let Some(limit) = c.host.next_object(&it)? {
        if !bounded || slot::len(c, &limit)? != 1 {
            values.push(slot::get_item(c, &limit, &Value::int(0))?);
        }
    }
    crate::object::copy::adopt_snapshot(c, c.host.adopt(&Value::List(values))?)
}
pub fn free_symbols(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let mut free = attr::get(c, &attr::get(c, owner, "function")?, "free_symbols")?;
    let limits = attr::get(c, owner, "_limits")?;
    let it = iter::of(c, &limits)?;
    while let Some(limit) = c.host.next_object(&it)? {
        let [var, inf, sup] = unpack(c, &limit)?;
        attr::call(c, &free, "discard", vec![var])?;
        let inf = attr::get(c, &inf, "free_symbols")?;
        let sup = attr::get(c, &sup, "free_symbols")?;
        let bounds = attr::call(c, &inf, "union", vec![sup])?;
        free = attr::call(c, &free, "union", vec![bounds])?;
    }
    Ok(free)
}
pub fn is_shape_numeric(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let limits = attr::get(c, owner, "_limits")?;
    let it = iter::of(c, &limits)?;
    while let Some(limit) = c.host.next_object(&it)? {
        let [_, inf, sup] = unpack(c, &limit)?;
        if c.host.exports_containers() {
            let pair = base::call_global(
                c,
                MODULE,
                "Basic",
                vec![inf, sup],
                vec![],
                |_, _| unreachable!(),
            )?;
            if c.truthy(&attr::call(
                c,
                &pair,
                "atoms",
                vec![bound_class(c, "Symbol")?],
            )?)? {
                return Ok(Value::Bool(false));
            }
            continue;
        }
        for value in [inf, sup] {
            if c.truthy(&attr::call(
                c,
                &value,
                "atoms",
                vec![bound_class(c, "Symbol")?],
            )?)? {
                return Ok(Value::Bool(false));
            }
        }
    }
    Ok(Value::Bool(true))
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.array_comprehension.ArrayComprehension",
    name: "ArrayComprehension",
    module: MODULE,
    properties: &[
        Property {
            name: "function",
            get: function,
            set: None,
        },
        Property {
            name: "limits",
            get: stored_limits,
            set: None,
        },
        Property {
            name: "shape",
            get: stored_shape,
            set: None,
        },
        Property {
            name: "variables",
            get: variables,
            set: None,
        },
        Property {
            name: "bound_symbols",
            get: bound_symbols,
            set: None,
        },
        Property {
            name: "free_symbols",
            get: free_symbols,
            set: None,
        },
        Property {
            name: "is_shape_numeric",
            get: is_shape_numeric,
            set: None,
        },
    ],
    methods: &[
        &ARRAYCOMPREHENSION_DUNDER_NEW,
        &ARRAYCOMPREHENSION_RANK,
        &ARRAYCOMPREHENSION_DUNDER_LEN,
        &ARRAYCOMPREHENSION_CHECK_LIMITS_VALIDITY,
        &ARRAYCOMPREHENSION_CALCULATE_SHAPE_FROM_LIMITS,
        &ARRAYCOMPREHENSION_CALCULATE_LOOP_SIZE,
        &ARRAYCOMPREHENSION_DOIT,
        &ARRAYCOMPREHENSION_EXPAND_ARRAY,
        &ARRAYCOMPREHENSION_GET_ELEMENT,
        &ARRAYCOMPREHENSION_TOLIST,
        &ARRAYCOMPREHENSION_TOMATRIX,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::BasicBacked,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
