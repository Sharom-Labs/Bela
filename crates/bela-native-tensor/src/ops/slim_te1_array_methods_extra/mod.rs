//! Explicit array selection, mutation and scalar/collection argument policy.
use super::slim_te1_array_storage::{read, scan};
use super::slim_te1_protocol::*;
use crate::context::readers::value_error;
use crate::object::{attr, base};
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use std::sync::Arc;
use bela_core::Error;
use bela_tensor::array::{
    self as ar, Array, Axis, Storage,
    snapshot::{Class, Snapshot},
};

macro_rules! unary{($($id:ident,$name:literal,$f:expr;)*)=>{$(
    pub static $id:Op=Op::function(concat!("_slim_te1_array_",$name),concat!("sympy_bela._runtime._slim_te1_array_",$name),&[pos("obj",Ty::Any)],Ty::Any,$f).borrow_objects();
)*};}
unary! {
    FLATTEN,"flatten",|c,a|{let(v,shape)=scan(c,&a.value(0))?;let array=Array{shape,storage:Storage::Dense(v)};c.host.iterator(&expressions(ar::creation::dense(c.core,&array)?))};
    ITER,"iter",|c,a|{
        let obj=a.value(0);let array=structure(c,&obj)?;let mut values=vec![];
        if array.shape.is_empty(){values.push(get(c,obj,Value::Tuple(vec![]))?);}
        else{for i in 0..array.shape[0]{values.push(get(c,obj.clone(),Value::int_u64(i as u64))?);}}
        c.host.iterator(&Value::List(values))
    };
    SYMBOLS,"symbols",|c,a|{let array=read(c,&a.value(0))?;let mut symbols=std::collections::HashSet::new();for(_,e)in ar::creation::entries(&array){symbols.extend(c.core.free_symbols(&e));}Ok(Value::Set(symbols.into_iter().map(Value::Expr).collect()))};
}
pub static TUPLE: Op = Op::function(
    "_slim_te1_array_tuple",
    "sympy_bela._runtime._slim_te1_array_tuple",
    &[pos("obj", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    |c, a| {
        let raw = c.host.index_integer(&a.value(1))?.to_big();
        let i = raw.to_usize().ok_or_else(|| {
            Error::Overflow(
                if raw.is_negative() {
                    "can't convert negative int to unsigned"
                } else {
                    "int too big to convert"
                }
                .into(),
            )
        })?;
        let array = read(c, &a.value(0))?;
        if i >= ar::size(&array.shape).map_err(value_error)? {
            return Err(value_error("index out of range"));
        }
        Ok(int_tuple(ar::coordinates(i, &array.shape)))
    },
)
.borrow_objects();
pub static GET: Op = Op::function(
    "_slim_te1_array_get",
    "sympy_bela._runtime._slim_te1_array_get",
    &[pos("obj", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    |c, a| get(c, a.value(0), a.value(1)),
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_slim_te1_array_set",
    "sympy_bela._runtime._slim_te1_array_set",
    &[
        pos("obj", Ty::Any),
        pos("index", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    set,
)
.borrow_objects();
pub static ARITHMETIC: Op = Op::function(
    "_slim_te1_array_arithmetic",
    "sympy_bela._runtime._slim_te1_array_arithmetic",
    &[
        pos("obj", Ty::Any),
        pos("other", Ty::Any),
        pos("op", Ty::Any),
    ],
    Ty::Any,
    arithmetic,
)
.borrow_objects();
pub static CONVERT: Op = Op::function(
    "_slim_te1_array_convert",
    "sympy_bela._runtime._slim_te1_array_convert",
    &[pos("obj", Ty::Any), pos("mutable", Ty::Truthy)],
    Ty::Any,
    |c, a| {
        let array = read(c, &a.value(0))?;
        let name = match (
            c.host.truthy(&a.value(1))?,
            matches!(array.storage, Storage::Sparse(_)),
        ) {
            (false, false) => "ImmutableDenseNDimArray",
            (false, true) => "ImmutableSparseNDimArray",
            (true, false) => "MutableDenseNDimArray",
            (true, true) => "MutableSparseNDimArray",
        };
        pack(c, name, array)
    },
)
.borrow_objects();
pub static EQUAL: Op = Op::function(
    "_slim_te1_array_equal",
    "sympy_bela._runtime._slim_te1_array_equal",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        let left = read(c, &a.value(0))?;
        let right = a.value(1);
        if !owned_array(&right) && !attr::has(c, &right, "_array_storage")? {
            return Ok(Value::Bool(false));
        }
        Ok(Value::Bool(ar::equal(c.core, &left, &read(c, &right)?)))
    },
)
.borrow_objects();
// Public descriptors use the same kernels as the compatibility transports.
// These give standalone callers and nominal value lookup the actual methods.
pub static GETITEM: Op = Op::method(
    "NDimArray.__getitem__",
    "sympy.tensor.array.ndim_array.NDimArray.__getitem__",
    "NDimArray",
    &[pos("self", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    GET.kernel,
)
.borrow_objects();
pub static SETITEM: Op = Op::method(
    "MutableNDimArray.__setitem__",
    "sympy.tensor.array.mutable_ndim_array.MutableNDimArray.__setitem__",
    "MutableNDimArray",
    &[
        pos("self", Ty::Any),
        pos("index", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    SET.kernel,
)
.borrow_objects();
pub static PUBLIC_ITER: Op = Op::method(
    "NDimArray.__iter__",
    "sympy.tensor.array.ndim_array.NDimArray.__iter__",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ITER.kernel,
)
.borrow_objects();
pub static PUBLIC_TUPLE: Op = Op::method(
    "NDimArray._get_tuple_index",
    "sympy.tensor.array.ndim_array.NDimArray._get_tuple_index",
    "NDimArray",
    &[pos("self", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    TUPLE.kernel,
)
.borrow_objects();
crate::register_ops! {FLATTEN,ITER,SYMBOLS,TUPLE,GET,SET,ARITHMETIC,CONVERT,EQUAL,GETITEM,SETITEM,PUBLIC_ITER,PUBLIC_TUPLE}
fn index(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host
        .index_integer(v)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn slice(c: &Ctx<'_>, v: &Value) -> Result<Option<crate::slice::Slice>> {
    if let Value::Slice(s) = v {
        return Ok(Some((**s).clone()));
    }
    if !instance(c, v, "builtins", "slice")? {
        return Ok(None);
    }
    Ok(Some(crate::slice::Slice {
        start: attr::get(c, v, "start")?,
        stop: attr::get(c, v, "stop")?,
        step: attr::get(c, v, "step")?,
        original: Some(v.clone()),
    }))
}
fn indices(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if instance(c, v, "builtins", "tuple")? || instance(c, v, "builtins", "list")? {
        list(c, v)
    } else {
        Ok(vec![v.clone()])
    }
}
fn plan(c: &Ctx<'_>, array: &Array, indices: &[Value]) -> Result<(Vec<usize>, Vec<usize>)> {
    let mut axes = vec![];
    for (j, i) in indices.iter().enumerate() {
        if let Some(s) = slice(c, i)? {
            let n = *array
                .shape
                .get(j)
                .ok_or_else(|| value_error("Wrong number of array axes"))?;
            let (mut start, stop, step) = s.indices(c, &BigInt::from(n))?;
            let mut values = vec![];
            while if step.is_negative() {
                start > stop
            } else {
                start < stop
            } {
                values.push(start.to_usize().expect("normalized array slice"));
                start += &step;
            }
            axes.push(Axis::Slice(values));
        } else {
            axes.push(Axis::Integer(index(c, i)? as isize));
        }
    }
    ar::selection(&array.shape, &axes).map_err(value_error)
}
fn structure(c: &Ctx<'_>, obj: &Value) -> Result<Array> {
    let value = if owned_array(&obj) {
        obj.clone()
    } else {
        attr::get(c, obj, "_array_storage")?
    };
    let a = crate::ops::arrays::array_of(c, &value)?;
    if a.snapshot.valueless {
        return Err(value_error("Index not valid with an empty array"));
    }
    Ok(a.snapshot.array.clone())
}
fn cell(c: &Ctx<'_>, obj: &Value, a: &Array, i: usize) -> Result<Value> {
    let value = if owned_array(&obj) {
        obj.clone()
    } else {
        attr::get(c, obj, "_array_storage")?
    };
    let current = crate::ops::arrays::array_of(c, &value)?;
    if let Some(value) = current.raw.get(&i) {
        return Ok(value.clone());
    }
    Ok(Value::Expr(match &a.storage {
        Storage::Dense(v) => v[i].clone(),
        Storage::Sparse(v) => v.get(&i).cloned().unwrap_or_else(|| c.core.zero()),
    }))
}
fn data(array: &Array) -> Value {
    match &array.storage {
        Storage::Dense(v) => expressions(v.clone()),
        Storage::Sparse(v) => Value::Dict(
            v.iter()
                .map(|(i, e)| (Value::int_u64(*i as u64), Value::Expr(e.clone())))
                .collect(),
        ),
    }
}
fn pack(c: &Ctx<'_>, name: &str, array: Array) -> Result<Value> {
    constructor(
        c,
        "sympy.tensor.array",
        name,
        vec![data(&array), int_tuple(array.shape)],
    )
}
fn class(c: &Ctx<'_>, obj: &Value) -> Result<Class> {
    Ok(crate::ops::arrays::array_of(c, obj)?.snapshot.class)
}
pub fn same(c: &Ctx<'_>, obj: &Value, array: Array) -> Result<Value> {
    let mut data = data(&array);
    let mut order = vec![];
    if let Storage::Sparse(values) = &array.storage {
        let source = read(c, obj)?;
        let state = if owned_array(&obj) {
            obj.clone()
        } else {
            attr::get(c, obj, "_array_storage")?
        };
        let state = crate::ops::arrays::array_of(c, &state)?;
        let entries = match &source.storage {
            Storage::Sparse(_) => state.snapshot.order.clone(),
            Storage::Dense(v) => (0..v.len()).collect(),
        };
        for i in entries {
            if values.contains_key(&i) && !order.contains(&i) {
                order.push(i);
            }
        }
        for i in values.keys() {
            if !order.contains(i) {
                order.push(*i);
            }
        }
        data = Value::Dict(
            order
                .iter()
                .map(|i| (Value::int_u64(*i as u64), Value::Expr(values[i].clone())))
                .collect(),
        );
    }
    if c.host.exports_containers() || c.host.has_array_constructor(obj) {
        return base::construct(
            c,
            &base::type_of(c, obj)?,
            vec![data, int_tuple(array.shape)],
            vec![],
        );
    }
    let class = class(c, obj)?;
    if class.sparse() && order.is_empty() {
        order = match &array.storage {
            Storage::Dense(v) => (0..v.len()).filter(|i| !v[*i].is_zero()).collect(),
            Storage::Sparse(v) => v.keys().copied().collect(),
        };
    }
    let array = ar::creation::convert_storage(c.core, array, class.sparse())?;
    Ok(bela_native_tensor_support::value(Arc::new(
        crate::arrays::ArrayValue {
            live: Default::default(),
            snapshot: Snapshot {
                array,
                order,
                class,
                valueless: false,
            },
            source: None,
            raw: Default::default(),
        },
    )))
}
fn get(c: &Ctx<'_>, obj: Value, key: Value) -> Result<Value> {
    let array = structure(c, &obj)?;
    let ind = indices(c, &key)?;
    let mut symbolic = false;
    for i in &ind {
        if slice(c, i)?.is_none() && index(c, i).is_err() {
            symbolic = true;
            break;
        }
    }
    if symbolic {
        for (i, n) in ind.iter().zip(&array.shape) {
            if let Ok(k) = index(c, i) {
                if k < 0 || k as usize >= *n {
                    return Err(value_error("index out of range"));
                }
            }
        }
        let mut args = vec![obj];
        args.extend(ind);
        return constructor(c, "sympy.tensor.indexed", "Indexed", args);
    }
    let tuple = instance(c, &key, "builtins", "tuple")?;
    if tuple && array.shape.contains(&0) {
        let mut sliced = false;
        for i in &ind {
            sliced |= slice(c, i)?.is_some();
        }
        if !sliced {
            return Err(value_error("Index not valid with an empty array"));
        }
    }
    // The legacy getter collects the index once for symbolic detection and
    // again inside plan. Tuple/list subclasses can observe the second read.
    let planned = indices(c, &key)?;
    let (shape, ids) = plan(c, &array, &planned)?;
    if shape.is_empty() {
        return cell(c, &obj, &array, ids[0]);
    }
    let values = ids
        .into_iter()
        .map(|i| match &array.storage {
            Storage::Dense(v) => v[i].clone(),
            Storage::Sparse(v) => v.get(&i).cloned().unwrap_or_else(|| c.core.zero()),
        })
        .collect();
    same(
        c,
        &obj,
        Array {
            shape,
            storage: Storage::Dense(values),
        },
    )
}
fn set(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let obj = a.value(0);
    let array = read(c, &obj)?;
    let ind = indices(c, &a.value(1))?;
    let (shape, ids) = plan(c, &array, &ind)?;
    let value = a.value(2);
    let values = if shape.is_empty() {
        vec![c.sympify_expr(&value)?]
    } else {
        let (values, s) = scan(c, &value)?;
        if s != shape {
            return Err(value_error("array shape mismatch"));
        }
        values
    };
    if let Some(array) = bela_native_tensor_support::ARRAY.get(&obj) {
        crate::arrays::mutable::assign(c, array, ids, values)?;
    } else if owned_array(&obj) {
        return Err(Error::Type("immutable N-dim array".into()).into());
    } else {
        attr::call(
            c,
            &attr::get(c, &obj, "_array_storage")?,
            "_assign",
            vec![ints(ids), expressions(values)],
        )?;
    }
    Ok(Value::None)
}
fn arithmetic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let obj = a.value(0);
    let other = a.value(1);
    let op = text(c, &a.value(2))?;
    if op == "rdiv" {
        return Err(Error::NotImplemented("unsupported operation on NDimArray".into()).into());
    }
    let array = read(c, &obj)?;
    if op == "neg" {
        return same(c, &obj, ar::negate(c.core, &array)?);
    }
    let b = if owned_array(&other) || attr::has(c, &other, "_array_storage")? {
        Some(read(c, &other)?)
    } else {
        None
    };
    if matches!(op.as_str(), "add" | "sub") {
        if b.is_none() {
            return Ok(Value::NotImplemented);
        }
    } else if b.is_some()
        || instance(c, &other, "collections.abc", "Iterable")?
        || instance(c, &other, "sympy.matrices", "MatrixBase")?
    {
        return Err(value_error(if op == "div" {
            "scalar expected"
        } else {
            "scalar expected, use tensorproduct(...) for tensorial product"
        }));
    }
    let scalar = if b.is_none() {
        Some(c.sympify_expr(&other)?)
    } else {
        None
    };
    use ar::arithmetic::{Operand, Operation, elementwise};
    let operation = match op.as_str() {
        "add" => Operation::Add,
        "sub" => Operation::Subtract,
        "div" => Operation::Divide,
        "rmul" => Operation::ReverseMultiply,
        _ => Operation::Multiply,
    };
    let operand = if let Some(b) = &b {
        Operand::Array(b)
    } else {
        Operand::Scalar(scalar.as_ref().expect("converted scalar"))
    };
    same(c, &obj, elementwise(c.core, &array, operand, operation)?)
}
