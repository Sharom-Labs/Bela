//! `_IndexStructure`: borrowed fields and source local functions on the general model.
//! Scaffolded with `just new-op --class ... --source-only`.
use crate::object::{attr, base, callable, class::ClassSpec, dict, init, iter, list, slot, sort};
use crate::op::{Lit, opt, pos, varargs};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value};
use std::sync::Arc;
use bela_core::Error;
use bela_tensor::tens;
pub const MODULE: &str = "sympy.tensor.tensor";

macro_rules! methods {
    ($($id:ident,$name:literal,[$($p:expr),*],$kernel:expr;)*) => {$ (
        pub static $id: Op = Op::method(concat!("_IndexStructure.",$name), concat!("sympy.tensor.tensor._IndexStructure.",$name), "_IndexStructure", &[$($p),*], Ty::Any, $kernel).borrow_objects();
    )*};
}
macro_rules! statics {
    ($($id:ident,$name:literal,[$($p:expr),*],$kernel:expr;)*) => {$ (
        pub static $id: Op = Op::method(concat!("_IndexStructure.",$name), concat!("sympy.tensor.tensor._IndexStructure.",$name), "_IndexStructure", &[$($p),*], Ty::Any, $kernel).staticmethod().borrow_objects();
    )*};
}
methods! {
    INDEXSTRUCTURE_DUNDER_INIT,"__init__",[pos("self",Ty::Any),pos("free",Ty::Any),pos("dum",Ty::Any),pos("index_types",Ty::Any),pos("indices",Ty::Any),opt("canon_bp",Ty::Any,Lit::Bool(false))],initialize;
    INDEXSTRUCTURE_GET_INDICES,"get_indices",[pos("self",Ty::Any)],|c,a| copy_slice(c,&attr::get(c,&a.value(0),"indices")?);
    INDEXSTRUCTURE_GET_FREE_INDICES,"get_free_indices",[pos("self",Ty::Any)],free_indices;
    INDEXSTRUCTURE_DUNDER_STR,"__str__",[pos("self",Ty::Any)],describe;
    INDEXSTRUCTURE_DUNDER_REPR,"__repr__",[pos("self",Ty::Any)],|c,a| attr::call(c,&a.value(0),"__str__",vec![]);
    INDEXSTRUCTURE_GET_SORTED_FREE_INDICES_FOR_CANON,"_get_sorted_free_indices_for_canon",[pos("self",Ty::Any)],|c,a| {
        let result=copy_slice(c,&attr::get(c,&a.value(0),"free")?)?;
        sort_in_place(c,&result,"_get_sorted_free_indices_for_canon",0)?; Ok(result)
    };
    INDEXSTRUCTURE_GET_SORTED_DUM_INDICES_FOR_CANON,"_get_sorted_dum_indices_for_canon",[pos("self",Ty::Any)],|c,a| sorted(c,attr::get(c,&a.value(0),"dum")?,"_get_sorted_dum_indices_for_canon",Some(0));
    INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDEX_TYPES,"_get_lexicographically_sorted_index_types",[pos("self",Ty::Any)],|c,a| lexicographic(c,&a.value(0),"index_types");
    INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDICES,"_get_lexicographically_sorted_indices",[pos("self",Ty::Any)],|c,a| lexicographic(c,&a.value(0),"indices");
    INDEXSTRUCTURE_PERM2TENSOR,"perm2tensor",[pos("self",Ty::Any),pos("g",Ty::Any),opt("is_canon_bp",Ty::Any,Lit::Bool(false))],permute;
    INDEXSTRUCTURE_INDICES_CANON_ARGS,"indices_canon_args",[pos("self",Ty::Any)],canon_args;
}
statics! {
    INDEXSTRUCTURE_FROM_INDICES,"from_indices",[varargs("indices",Ty::Any)],from_indices;
    INDEXSTRUCTURE_FROM_COMPONENTS_FREE_DUM,"from_components_free_dum",[pos("components",Ty::Any),pos("free",Ty::Any),pos("dum",Ty::Any)],from_components;
    INDEXSTRUCTURE_FREE_DUM_FROM_INDICES,"_free_dum_from_indices",[varargs("indices",Ty::Any)],free_dum;
    INDEXSTRUCTURE_GENERATE_INDICES_FROM_FREE_DUM_INDEX_TYPES,"generate_indices_from_free_dum_index_types",[pos("free",Ty::Any),pos("dum",Ty::Any),pos("index_types",Ty::Any)],generate_indices;
    INDEXSTRUCTURE_GET_GENERATOR_FOR_DUMMY_INDICES,"_get_generator_for_dummy_indices",[pos("free",Ty::Any)],dummy_generator;
    INDEXSTRUCTURE_REPLACE_DUMMY_NAMES,"_replace_dummy_names",[pos("indices",Ty::Any),pos("free",Ty::Any),pos("dum",Ty::Any)],replace_names;
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.tensor._IndexStructure",
    name: "_IndexStructure",
    module: MODULE,
    properties: &[],
    methods: &[
        &INDEXSTRUCTURE_DUNDER_INIT,
        &INDEXSTRUCTURE_GET_INDICES,
        &INDEXSTRUCTURE_GET_FREE_INDICES,
        &INDEXSTRUCTURE_DUNDER_STR,
        &INDEXSTRUCTURE_DUNDER_REPR,
        &INDEXSTRUCTURE_GET_SORTED_FREE_INDICES_FOR_CANON,
        &INDEXSTRUCTURE_GET_SORTED_DUM_INDICES_FOR_CANON,
        &INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDEX_TYPES,
        &INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDICES,
        &INDEXSTRUCTURE_PERM2TENSOR,
        &INDEXSTRUCTURE_INDICES_CANON_ARGS,
        &INDEXSTRUCTURE_FROM_INDICES,
        &INDEXSTRUCTURE_FROM_COMPONENTS_FREE_DUM,
        &INDEXSTRUCTURE_FREE_DUM_FROM_INDICES,
        &INDEXSTRUCTURE_GENERATE_INDICES_FROM_FREE_DUM_INDEX_TYPES,
        &INDEXSTRUCTURE_GET_GENERATOR_FOR_DUMMY_INDICES,
        &INDEXSTRUCTURE_REPLACE_DUMMY_NAMES,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! {
    INDEXSTRUCTURE_DUNDER_INIT,INDEXSTRUCTURE_GET_INDICES,INDEXSTRUCTURE_GET_FREE_INDICES,
    INDEXSTRUCTURE_DUNDER_STR,INDEXSTRUCTURE_DUNDER_REPR,
    INDEXSTRUCTURE_GET_SORTED_FREE_INDICES_FOR_CANON,INDEXSTRUCTURE_GET_SORTED_DUM_INDICES_FOR_CANON,
    INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDEX_TYPES,INDEXSTRUCTURE_GET_LEXICOGRAPHICALLY_SORTED_INDICES,
    INDEXSTRUCTURE_PERM2TENSOR,INDEXSTRUCTURE_INDICES_CANON_ARGS,INDEXSTRUCTURE_FROM_INDICES,
    INDEXSTRUCTURE_FROM_COMPONENTS_FREE_DUM,INDEXSTRUCTURE_FREE_DUM_FROM_INDICES,
    INDEXSTRUCTURE_GENERATE_INDICES_FROM_FREE_DUM_INDEX_TYPES,INDEXSTRUCTURE_GET_GENERATOR_FOR_DUMMY_INDICES,
    INDEXSTRUCTURE_REPLACE_DUMMY_NAMES, KEY0, KEY1, DUMMY_NAME,
}
macro_rules! own {
    ($c:expr, $items:expr) => {{
        let value = Value::Shared(list::new($items).object());
        if $c.host.exports_containers() {
            $c.host.list_value(&value)?
        } else {
            value
        }
    }};
}
pub fn ordinal(c: &Ctx<'_>, value: &Value, name: &str) -> Result<i64> {
    let value = c.host.index_integer(value)?;
    c.index(&Value::Int(value), name)
}
pub fn tuple(values: Vec<Value>) -> Value {
    Value::Tuple(values)
}
pub fn values(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(value) = c.host.next_object(&it)? {
        out.push(value);
    }
    Ok(out)
}
pub fn unpack(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let it = c.host.unpack_iterator(value)?;
    let mut out = vec![];
    for _ in 0..3 {
        match c.host.next_object(&it)? {
            Some(v) => out.push(v),
            None => break,
        }
    }
    if out.len() != 2 {
        return Err(Error::Unpack {
            expected: 2,
            got: out.len(),
        }
        .into());
    }
    Ok((out[0].clone(), out[1].clone()))
}
pub fn at(c: &Ctx<'_>, value: &Value, i: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(i))
}
pub fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.host.eq(a, b)
}
pub fn add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, Arith::Add, a, b)
}
pub fn multiply(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, Arith::Mul, a, b)
}
pub fn global(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    const MISSING: &str = "_index_structure_missing_global";
    let function = base::global_value(c, MODULE, name, Value::Builtin(MISSING))?;
    let function = if matches!(function, Value::Builtin(MISSING)) {
        c.host
            .module_value("builtins", name, Value::Builtin(MISSING))?
    } else {
        function
    };
    if matches!(function, Value::Builtin(MISSING)) {
        return Err(Error::Name(format!("name '{name}' is not defined")).into());
    }
    c.host.call_kw_preserving(&function, args, kwargs)
}
pub fn class_call(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    let class = base::global_value(
        c,
        MODULE,
        "_IndexStructure",
        Value::ClassIdentity(CLASS.identity()),
    )?;
    attr::call(c, &class, name, args)
}
pub fn construct(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    let class = base::global_value(
        c,
        MODULE,
        "_IndexStructure",
        Value::ClassIdentity(CLASS.identity()),
    )?;
    base::construct(c, &class, args, vec![])
}
pub fn copy_slice(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Value::Tuple(_) = value {
            return Ok(value.clone());
        }
        if list::of(value).is_some() || matches!(value, Value::List(_)) {
            return Ok(own!(c, values(c, value)?));
        }
    }
    slot::get_item(
        c,
        value,
        &Value::Slice(Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )
}
pub fn key(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    at(c, value, index)
}
pub static KEY0: Op = Op::function(
    "_index_structure_key0",
    "sympy_bela._runtime.index_structure_key0",
    &[pos("_captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| key(c, &a.value(1), 0),
)
.borrow_objects();
pub static KEY1: Op = Op::function(
    "_index_structure_key1",
    "sympy_bela._runtime.index_structure_key1",
    &[pos("_captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| key(c, &a.value(1), 1),
)
.borrow_objects();
pub fn sorting_key(method: &'static str, index: i64) -> Value {
    let qualname = match method {
        "__init__" => "_IndexStructure.__init__.<locals>.<lambda>",
        "_replace_dummy_names" => "_IndexStructure._replace_dummy_names.<locals>.<lambda>",
        "get_free_indices" => "_IndexStructure.get_free_indices.<locals>.<lambda>",
        "_get_sorted_free_indices_for_canon" => {
            "_IndexStructure._get_sorted_free_indices_for_canon.<locals>.<lambda>"
        }
        _ => "_IndexStructure._get_sorted_dum_indices_for_canon.<locals>.<lambda>",
    };
    callable::function(callable::Function {
        op: if index == 0 { &KEY0 } else { &KEY1 },
        captures: tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname,
        module: MODULE,
    })
}
// `sorted(xs, key=...)` and `xs.sort(key=...)` through the object model's
// source-compatible sort (contract A6.8, G25): the runtime's own with a
// runtime, CPython's algorithm over CPython's `<` natively (tensor indices
// are only partially ordered, so no other stable sort agrees).
pub fn sorted(
    c: &Ctx<'_>,
    input: Value,
    method: &'static str,
    index: Option<i64>,
) -> Result<Value> {
    let key = index.map(|i| sorting_key(method, i));
    let result = sort::sorted(c, &input, key, None)?;
    if c.host.exports_containers() {
        return Ok(result);
    }
    Ok(own!(c, values(c, &result)?))
}
pub fn sort_in_place(c: &Ctx<'_>, input: &Value, method: &'static str, index: i64) -> Result<()> {
    attr::call_kw(
        c,
        input,
        "sort",
        vec![],
        vec![("key".into(), sorting_key(method, index))],
    )
    .map(drop)
}
pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for (i, name) in [(1, "free"), (2, "dum"), (3, "index_types"), (4, "indices")] {
        attr::set(c, &this, name, a.value(i))?;
    }
    let free = Value::int(slot::len(c, &attr::get(c, &this, "free")?)? as i64);
    let dum = Value::int(slot::len(c, &attr::get(c, &this, "dum")?)? as i64);
    attr::set(
        c,
        &this,
        "_ext_rank",
        add(c, &free, &multiply(c, &Value::int(2), &dum)?)?,
    )?;
    sort_in_place(c, &attr::get(c, &this, "dum")?, "__init__", 0)?;
    Ok(Value::None)
}
pub fn from_indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (free, dum) = unpack(
        c,
        &class_call(c, "_free_dum_from_indices", a.varargs.clone())?,
    )?;
    let mut types = vec![];
    for i in &a.varargs {
        types.push(attr::get(c, i, "tensor_index_type")?);
    }
    let indices = class_call(
        c,
        "_replace_dummy_names",
        vec![tuple(a.varargs.clone()), free.clone(), dum.clone()],
    )?;
    construct(c, vec![free, dum, own!(c, types), indices])
}
pub fn from_components(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let types = own!(c, vec![]);
    let components = iter::of(c, &a.value(0))?;
    while let Some(component) = c.host.next_object(&components)? {
        attr::call(
            c,
            &types,
            "extend",
            vec![attr::get(c, &component, "index_types")?],
        )?;
    }
    let indices = class_call(
        c,
        "generate_indices_from_free_dum_index_types",
        vec![a.value(1), a.value(2), types.clone()],
    )?;
    construct(c, vec![a.value(1), a.value(2), types, indices])
}
pub fn free_dum(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let indices = &a.varargs;
    if indices.len() == 1 {
        return Ok(tuple(vec![
            own!(c, vec![tuple(vec![indices[0].clone(), Value::int(0)])]),
            own!(c, vec![]),
        ]));
    }
    let mut free = vec![true; indices.len()];
    let map = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let mut dum = vec![];
    for (i, index) in indices.iter().enumerate() {
        let name = attr::get(c, index, "name")?;
        let typ = attr::get(c, index, "tensor_index_type")?;
        let contr = attr::get(c, index, "is_up")?;
        let k = tuple(vec![name, typ]);
        if slot::contains(c, &map, &k)? {
            let (is_contr, pos) = unpack(c, &slot::get_item(c, &map, &k)?)?;
            let is_contr = c.host.truthy(&is_contr)?;
            let up = c.host.truthy(&contr)?;
            if is_contr == up {
                return Err(Error::InvalidArgument(format!(
                    "two equal {} indices in slots {} and {i}",
                    if up { "contravariant" } else { "covariant" },
                    c.host.to_str(&pos)?
                ))
                .into());
            }
            let p = ordinal(c, &pos, "index")? as usize;
            free[p] = false;
            free[i] = false;
            // The source tests contr again when choosing the dummy order.
            dum.push(if c.host.truthy(&contr)? {
                tuple(vec![Value::int(i as i64), pos])
            } else {
                tuple(vec![pos, Value::int(i as i64)])
            });
        } else {
            slot::set_item(
                c,
                &map,
                k,
                tuple(vec![attr::get(c, index, "is_up")?, Value::int(i as i64)]),
            )?;
        }
    }
    let free = own!(
        c,
        indices
            .iter()
            .enumerate()
            .filter(|(i, _)| free[*i])
            .map(|(i, v)| tuple(vec![v.clone(), Value::int(i as i64)]))
            .collect()
    );
    attr::call(c, &free, "sort", vec![])?;
    Ok(tuple(vec![free, own!(c, dum)]))
}
pub fn int(c: &Ctx<'_>, v: Value) -> Result<Value> {
    if c.host.exports_containers() {
        global(c, "int", vec![v], vec![])
    } else {
        Ok(Value::Int(c.host.int(&v)?))
    }
}
pub fn string(c: &Ctx<'_>, v: Value) -> Result<Value> {
    if c.host.exports_containers() {
        global(c, "str", vec![v], vec![])
    } else {
        Ok(Value::str(&c.host.to_str(&v)?))
    }
}
pub fn split(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, v, "split", vec![Value::str("_")])
    } else {
        match v {
            Value::Str(s) => Ok(own!(c, s.split('_').map(Value::str).collect())),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'split'",
                c.host.type_name(v)
            ))
            .into()),
        }
    }
}
pub fn maximum(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    if c.host.exports_containers() {
        global(c, "max", vec![a, b], vec![])
    } else {
        Ok(if c.host.compare(">", &b, &a)? { b } else { a })
    }
}
pub fn dummy_generator(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let factory = if c.host.exports_containers() {
        base::global_value(c, MODULE, "int", Value::Builtin("int"))?
    } else {
        Value::Builtin("int")
    };
    let cdt = base::call_global(c, MODULE, "defaultdict", vec![factory], vec![], |c, a| {
        init::default_dict(c, &a, &[])
    })?;
    let free = iter::of(c, &a.value(0))?;
    while let Some(pair) = c.host.next_object(&free)? {
        let (index, _) = unpack(c, &pair)?;
        let prefix = at(c, &split(c, &attr::get(c, &index, "name")?)?, 0)?;
        let typ = attr::get(c, &index, "tensor_index_type")?;
        if equal(c, &prefix, &attr::get(c, &typ, "dummy_name")?)? {
            let key = attr::get(c, &index, "tensor_index_type")?;
            let current = slot::get_item(c, &cdt, &key)?;
            let suffix = at(c, &split(c, &attr::get(c, &index, "name")?)?, 1)?;
            let value = add(c, &int(c, suffix)?, &Value::int(1))?;
            let value = maximum(c, current, value)?;
            let typ = attr::get(c, &index, "tensor_index_type")?;
            slot::set_item(c, &cdt, typ, value)?;
        }
    }
    Ok(callable::function(callable::Function {
        op: &DUMMY_NAME,
        captures: tuple(vec![cdt]),
        capture_names: &["cdt"],
        defaults: vec![],
        name: "dummy_name_gen",
        qualname: "_IndexStructure._get_generator_for_dummy_indices.<locals>.dummy_name_gen",
        module: MODULE,
    }))
}
pub static DUMMY_NAME: Op = Op::function(
    "_index_structure_dummy_name",
    "sympy_bela._runtime.index_structure_dummy_name",
    &[pos("_captures", Ty::Any), pos("tensor_index_type", Ty::Any)],
    Ty::Any,
    |c, a| {
        let cdt = at(c, &a.value(0), 0)?;
        let typ = a.value(1);
        let nd = string(c, slot::get_item(c, &cdt, &typ)?)?;
        let current = slot::get_item(c, &cdt, &typ)?;
        let next = if c.host.exports_containers() {
            c.host
                .call_function("operator", "iadd", vec![current, Value::int(1)], vec![])?
        } else {
            match c.host.inplace_operator("+", &current, &Value::int(1))? {
                Some(value) => value,
                None => add(c, &current, &Value::int(1))?,
            }
        };
        slot::set_item(c, &cdt, typ.clone(), next)?;
        let prefix = add(c, &attr::get(c, &typ, "dummy_name")?, &Value::str("_"))?;
        add(c, &prefix, &nd)
    },
)
.borrow_objects();
pub fn tensor_index(c: &Ctx<'_>, name: Value, typ: Value, up: bool) -> Result<Value> {
    base::call_global(
        c,
        MODULE,
        "TensorIndex",
        vec![name, typ, Value::Bool(up)],
        vec![],
        |c, args| {
            let op =
                crate::method_dispatch::operation("sympy_bela._tensor.new").expect("tensor constructor");
            let a = crate::bind(
                op,
                std::iter::once(Value::str("TensorIndex"))
                    .chain(args)
                    .collect(),
                std::iter::empty::<(&str, Value)>(),
            )?;
            op.run(c, &a)
        },
    )
}
pub fn generate_indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let free = a.value(0);
    let dum = a.value(1);
    let types = a.value(2);
    let n = slot::len(c, &free)? + 2 * slot::len(c, &dum)?;
    let indices = own!(c, vec![Value::None; n]);
    let iterator = iter::of(c, &free)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        let (index, pos) = unpack(c, &row)?;
        slot::set_item(c, &indices, pos, index)?;
    }
    let generator = class_call(c, "_get_generator_for_dummy_indices", vec![free.clone()])?;
    let iterator = iter::of(c, &dum)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        let (p, q) = unpack(c, &row)?;
        let typ = slot::get_item(c, &types, &p)?;
        let name = call_function(c, &generator, vec![typ.clone()])?;
        slot::set_item(
            c,
            &indices,
            p,
            tensor_index(c, name.clone(), typ.clone(), true)?,
        )?;
        slot::set_item(c, &indices, q, tensor_index(c, name, typ, false)?)?;
    }
    class_call(c, "_replace_dummy_names", vec![indices, free, dum])
}
pub fn call_function(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if let Some(result) = callable::call(c, function, &args, &[]) {
        result
    } else {
        c.host.call_object(function, args)
    }
}
pub fn replace_names(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let indices = a.value(0);
    let free = a.value(1);
    // `dum.sort(...)` mutates the caller's list. A C caller's plain list
    // value has no identity to share, so it is sorted as an engine list.
    let dum = match a.value(2) {
        list @ Value::List(_) => crate::object::copy::adopt_snapshot(c, list)?,
        dum => dum,
    };
    sort_in_place(c, &dum, "_replace_dummy_names", 0)?;
    let out = if c.host.exports_containers() {
        global(c, "list", vec![indices.clone()], vec![])?
    } else {
        own!(c, values(c, &indices)?)
    };
    if slot::len(c, &indices)? != slot::len(c, &free)? + 2 * slot::len(c, &dum)? {
        return Err(Error::Assertion(String::new()).into());
    }
    let generator = class_call(c, "_get_generator_for_dummy_indices", vec![free])?;
    let iterator = iter::of(c, &dum)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        let (p, q) = unpack(c, &row)?;
        let typ = attr::get(c, &slot::get_item(c, &out, &p)?, "tensor_index_type")?;
        let name = call_function(c, &generator, vec![typ.clone()])?;
        slot::set_item(
            c,
            &out,
            p,
            tensor_index(c, name.clone(), typ.clone(), true)?,
        )?;
        slot::set_item(c, &out, q, tensor_index(c, name, typ, false)?)?;
    }
    Ok(out)
}
pub fn free_indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let free = sorted(
        c,
        attr::get(c, &a.value(0), "free")?,
        "get_free_indices",
        Some(1),
    )?;
    let mut out = vec![];
    let iterator = iter::of(c, &free)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        out.push(at(c, &row, 0)?);
    }
    Ok(own!(c, out))
}
pub fn describe(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let free = attr::get(c, &this, "free")?;
    let dum = attr::get(c, &this, "dum")?;
    let types = attr::get(c, &this, "index_types")?;
    Ok(Value::str(&format!(
        "_IndexStructure({}, {}, {})",
        c.host.format_object(&free)?,
        c.host.format_object(&dum)?,
        c.host.format_object(&types)?
    )))
}
pub fn permutation_apply(c: &Ctx<'_>, p: &Value, i: usize) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = p
        && let Some(af) = bela_matrices::expressions::permutation::array_form(e)
    {
        return af
            .get(i)
            .map(|v| Value::int(*v as i64))
            .ok_or_else(|| Error::Index("list index out of range".into()).into());
    }
    call_function(c, p, vec![Value::int(i as i64)])
}
pub fn lexicographic(c: &Ctx<'_>, this: &Value, field: &str) -> Result<Value> {
    let permutation = at(c, &attr::call(c, this, "indices_canon_args", vec![])?, 0)?;
    let rank = attr::get(c, this, "_ext_rank")?;
    let n = ordinal(c, &rank, "rank")?;
    let out = own!(c, vec![Value::None; n.max(0) as usize]);
    let iterator = iter::of(c, &attr::get(c, this, field)?)?;
    let mut i = 0;
    while let Some(value) = c.host.next_object(&iterator)? {
        slot::set_item(c, &out, permutation_apply(c, &permutation, i)?, value)?;
        i += 1;
    }
    Ok(out)
}
pub fn permute(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let g = a.value(1);
    let mut sorted_free = vec![];
    let iterator = iter::of(
        c,
        &attr::call(c, &this, "_get_sorted_free_indices_for_canon", vec![])?,
    )?;
    while let Some(row) = c.host.next_object(&iterator)? {
        sorted_free.push(at(c, &row, 0)?);
    }
    let types = attr::call(
        c,
        &this,
        "_get_lexicographically_sorted_index_types",
        vec![],
    )?;
    let old_indices = attr::call(c, &this, "_get_lexicographically_sorted_indices", vec![])?;
    let nfree = sorted_free.len();
    let rank = ordinal(c, &attr::get(c, &this, "_ext_rank")?, "rank")?;
    let mut dum = vec![vec![Value::None; 2]; ((rank - nfree as i64) / 2).max(0) as usize];
    let mut free = vec![];
    let mut index_types = vec![];
    let mut indices = vec![];
    for i in 0..rank {
        let gi = at(c, &g, i)?;
        let typ = slot::get_item(c, &types, &gi)?;
        let index = slot::get_item(c, &old_indices, &gi)?;
        let j = ordinal(c, &gi, "index")?;
        if j < nfree as i64 {
            let ind = sorted_free
                .get(j as usize)
                .ok_or_else(|| Error::Index("list index out of range".into()))?
                .clone();
            if !equal(c, &typ, &attr::get(c, &ind, "tensor_index_type")?)? {
                return Err(Error::Assertion(String::new()).into());
            }
            free.push(tuple(vec![ind, Value::int(i)]));
        } else {
            let j = (j - nfree as i64) as usize;
            let row = dum
                .get_mut(j / 2)
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            row[j % 2] = Value::int(i);
        }
        index_types.push(typ);
        indices.push(index);
    }
    construct(
        c,
        vec![
            own!(c, free),
            own!(c, dum.into_iter().map(tuple).collect()),
            own!(c, index_types),
            own!(c, indices),
        ],
    )
}
pub fn metric_symmetry(c: &Ctx<'_>, metric: &Value) -> Result<Value> {
    if c.host.same_object(metric, &Value::None) {
        return Ok(Value::None);
    }
    let symmetry = attr::get(c, metric, "symmetry")?;
    for (rank, result) in [(2, 0), (-2, 1)] {
        let other = if c.host.exports_containers() {
            let class = base::global_value(c, MODULE, "TensorSymmetry", Value::None)?;
            attr::call(c, &class, "fully_symmetric", vec![Value::int(rank)])?
        } else {
            Value::Expr(tens::symmetry::fully_symmetric(c.core, rank)?)
        };
        if equal(c, &symmetry, &other)? {
            return Ok(Value::int(result));
        }
    }
    Ok(Value::None)
}
pub fn canon_args(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The source's function-local import precedes any receiver read.
    let af_new = if c.host.exports_containers() {
        c.host
            .module_value("sympy.combinatorics.permutations", "_af_new", Value::None)?
    } else {
        Value::None
    };
    let this = a.value(0);
    let n = ordinal(c, &attr::get(c, &this, "_ext_rank")?, "rank")?;
    let mut g = vec![Value::None; n.max(0) as usize];
    g.extend([Value::int(n), Value::int(n + 1)]);
    let iterator = iter::of(
        c,
        &attr::call(c, &this, "_get_sorted_free_indices_for_canon", vec![])?,
    )?;
    let mut i = 0;
    while let Some(row) = c.host.next_object(&iterator)? {
        let (_, pos) = unpack(c, &row)?;
        let pos = ordinal(c, &pos, "index")? as usize;
        *g.get_mut(pos)
            .ok_or_else(|| Error::Index("list assignment index out of range".into()))? =
            Value::int(i as i64);
        i += 1;
    }
    let mut pos = slot::len(c, &attr::get(c, &this, "free")?)?;
    let mut j = slot::len(c, &attr::get(c, &this, "free")?)?;
    let mut dummies = vec![];
    let mut prev = Value::None;
    let mut group = vec![];
    let mut msym = vec![];
    let iterator = iter::of(
        c,
        &attr::call(c, &this, "_get_sorted_dum_indices_for_canon", vec![])?,
    )?;
    while let Some(row) = c.host.next_object(&iterator)? {
        let (p, q) = unpack(c, &row)?;
        for (v, value) in [(&p, j), (&q, j + 1)] {
            let v = ordinal(c, v, "index")? as usize;
            *g.get_mut(v)
                .ok_or_else(|| Error::Index("list assignment index out of range".into()))? =
                Value::int(value as i64);
        }
        j += 2;
        let typ = slot::get_item(c, &attr::get(c, &this, "index_types")?, &p)?;
        if c.host.truthy(&c.host.rich_compare("!=", &typ, &prev)?)? {
            if !group.is_empty() {
                dummies.push(own!(c, group));
            }
            group = vec![Value::int(pos as i64), Value::int((pos + 1) as i64)];
            prev = typ.clone();
            msym.push(metric_symmetry(c, &attr::get(c, &typ, "metric")?)?);
        } else {
            group.extend([Value::int(pos as i64), Value::int((pos + 1) as i64)]);
        }
        pos += 2;
    }
    if !group.is_empty() {
        dummies.push(own!(c, group));
    }
    let permutation = if c.host.exports_containers() {
        c.host.call_object(&af_new, vec![own!(c, g)])?
    } else {
        let af = g
            .iter()
            .map(|v| ordinal(c, v, "permutation").map(|i| i as usize))
            .collect::<Result<Vec<_>>>()?;
        Value::Expr(bela_matrices::expressions::permutation::permutation_node(c.core, &af)?)
    };
    Ok(tuple(vec![permutation, own!(c, dummies), own!(c, msym)]))
}
