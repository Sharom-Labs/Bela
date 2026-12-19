//! Shared-table operations of `sympy.tensor.array.expressions.array_expressions` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

/// `__init__(self, base_array: 'typing.Union[ArrayContraction, ArrayDiagonal, ArrayTensorProduct]')`
pub static EDITARRAYCONTRACTION_DUNDER_INIT: Op = Op::method(
    "_EditArrayContraction.__init__",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.__init__",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("base_array", Ty::Any)],
    Ty::Any,
    editarraycontraction_dunder_init,
)
.annotations(&[(
    "base_array",
    "typing.Union[ArrayContraction, ArrayDiagonal, ArrayTensorProduct]",
)])
.borrow_objects();

pub fn editarraycontraction_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let base_array = a.value(1);
    let (expr, contractions, diagonalized, mapping) =
        if is_instance(c, || Ok(base_array.clone()), "ArrayContraction")? {
            let mapping = mapping_attr(c, &base_array)?;
            (
                attr::get(c, &base_array, "expr")?,
                attr::get(c, &base_array, "contraction_indices")?,
                Value::Tuple(vec![]),
                mapping,
            )
        } else if is_instance(c, || Ok(base_array.clone()), "ArrayDiagonal")? {
            if is_instance(c, || attr::get(c, &base_array, "expr"), "ArrayContraction")? {
                let first = attr::get(c, &base_array, "expr")?;
                let mapping = mapping_attr(c, &first)?;
                let first = attr::get(c, &base_array, "expr")?;
                let expr = attr::get(c, &first, "expr")?;
                let class = global(c, "ArrayContraction")?;
                let diagonals = attr::call_lazy(c, &class, "_push_indices_down", || {
                    let first = attr::get(c, &base_array, "expr")?;
                    Ok(vec![
                        attr::get(c, &first, "contraction_indices")?,
                        attr::get(c, &base_array, "diagonal_indices")?,
                    ])
                })?;
                let first = attr::get(c, &base_array, "expr")?;
                let contractions = attr::get(c, &first, "contraction_indices")?;
                (expr, contractions, diagonals, mapping)
            } else {
                // Keep the source's otherwise-redundant second instance test.
                is_instance(
                    c,
                    || attr::get(c, &base_array, "expr"),
                    "ArrayTensorProduct",
                )?;
                let mapping = fresh_dict(c)?;
                let expr = attr::get(c, &base_array, "expr")?;
                let diagonals = attr::get(c, &base_array, "diagonal_indices")?;
                (expr, fresh_list(c, vec![])?, diagonals, mapping)
            }
        } else if is_instance(c, || Ok(base_array.clone()), "ArrayTensorProduct")? {
            (
                base_array.clone(),
                fresh_list(c, vec![])?,
                Value::Tuple(vec![]),
                Value::None,
            )
        } else {
            return Err(crate::NativeError::raised(
                c,
                "builtins",
                "NotImplementedError",
                vec![],
            ));
        };
    let args = if is_instance(c, || Ok(expr.clone()), "ArrayTensorProduct")? {
        let f = global(c, "list")?;
        let args = attr::get(c, &expr, "args")?;
        if c.host.exports_containers() {
            c.host.call_object(&f, vec![args])?
        } else {
            fresh_list(c, iter::items(c, &args)?)?
        }
    } else {
        fresh_list(c, vec![expr])?
    };
    let args_with_ind = fresh_list(c, vec![])?;
    let args = iter::of(c, &args)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let arg = new_arg(c, vec![arg])?;
        attr::call(c, &args_with_ind, "append", vec![arg])?;
    }
    let rows = enumerated(c, &contractions)?;
    while let Some(pair) = c.host.next_object(&rows)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        let indices = iter::of(c, &pair[1])?;
        while let Some(j) = c.host.next_object(&indices)? {
            let positions = slot::get_item(c, &mapping, &j)?;
            let positions = crate::context::readers::unpack(c, &positions, 2)?;
            let arg = slot::get_item(c, &args_with_ind, &positions[0])?;
            slot::set_item(
                c,
                &attr::get(c, &arg, "indices")?,
                positions[1].clone(),
                pair[0].clone(),
            )?;
        }
    }
    attr::set(c, &owner, "args_with_ind", args_with_ind)?;
    attr::set(
        c,
        &owner,
        "number_of_contraction_indices",
        source_len(c, &contractions)?,
    )?;
    attr::set(c, &owner, "_track_permutation", Value::None)?;
    let mapping = mapping_attr(c, &base_array)?;
    let rows = enumerated(c, &diagonalized)?;
    while let Some(pair) = c.host.next_object(&rows)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        let indices = iter::of(c, &pair[1])?;
        while let Some(j) = c.host.next_object(&indices)? {
            let positions = slot::get_item(c, &mapping, &j)?;
            let positions = crate::context::readers::unpack(c, &positions, 2)?;
            let value = crate::raw_ops::binary(c, crate::Arith::Sub, &Value::int(-1), &pair[0])?;
            let args = attr::get(c, &owner, "args_with_ind")?;
            let arg = slot::get_item(c, &args, &positions[0])?;
            slot::set_item(
                c,
                &attr::get(c, &arg, "indices")?,
                positions[1].clone(),
                value,
            )?;
        }
    }
    Ok(Value::None)
}

/// `insert_after(self, arg: '_ArgE', new_arg: '_ArgE')`
pub static EDITARRAYCONTRACTION_INSERT_AFTER: Op = Op::method(
    "_EditArrayContraction.insert_after",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.insert_after",
    "_EditArrayContraction",
    &[
        pos("self", Ty::Any),
        pos("arg", Ty::Any),
        pos("new_arg", Ty::Any),
    ],
    Ty::Any,
    editarraycontraction_insert_after,
)
.annotations(&[("arg", "_ArgE"), ("new_arg", "_ArgE")])
.borrow_objects();

pub fn editarraycontraction_insert_after(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let position = attr::call(
        c,
        &attr::get(c, &this, "args_with_ind")?,
        "index",
        vec![a.value(1)],
    )?;
    let target = attr::get(c, &this, "args_with_ind")?;
    attr::call_lazy(c, &target, "insert", || {
        let next = crate::raw_ops::binary(c, crate::Arith::Add, &position, &Value::int(1))?;
        Ok(vec![next, a.value(2)])
    })?;
    Ok(Value::None)
}

/// `get_new_contraction_index(self)`
pub static EDITARRAYCONTRACTION_GET_NEW_CONTRACTION_INDEX: Op = Op::method(
    "_EditArrayContraction.get_new_contraction_index",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_new_contraction_index",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_new_contraction_index,
).borrow_objects();

pub fn editarraycontraction_get_new_contraction_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let current = attr::get(c, &this, "number_of_contraction_indices")?;
    let next = if c.host.exports_containers() {
        c.host
            .call_function("operator", "iadd", vec![current, Value::int(1)], vec![])?
    } else if let Some(value) = slot::inplace(c, "+", &current, &Value::int(1))? {
        value
    } else {
        crate::raw_ops::binary(c, crate::Arith::Add, &current, &Value::int(1))?
    };
    attr::set(c, &this, "number_of_contraction_indices", next)?;
    crate::raw_ops::binary(
        c,
        crate::Arith::Sub,
        &attr::get(c, &this, "number_of_contraction_indices")?,
        &Value::int(1),
    )
}

/// `refresh_indices(self)`
pub static EDITARRAYCONTRACTION_REFRESH_INDICES: Op = Op::method(
    "_EditArrayContraction.refresh_indices",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.refresh_indices",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_refresh_indices,
)
.borrow_objects();

pub fn editarraycontraction_refresh_indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let updates = fresh_dict(c)?;
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        attr::call_lazy(c, &updates, "update", || {
            let row = fresh_dict(c)?;
            let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
            while let Some(index) = c.host.next_object(&indices)? {
                if !c.host.same_object(&index, &Value::None) {
                    slot::set_item(c, &row, index, Value::int(-1))?;
                }
            }
            Ok(vec![row])
        })?;
    }
    let enumerate = global(c, "enumerate")?;
    let sorted = global(c, "sorted")?;
    let sorted = if c.host.exports_containers() {
        c.host.call_object(&sorted, vec![updates.clone()])?
    } else {
        crate::object::sort::sorted(c, &updates, None, None)?
    };
    let items = enumerate_with(c, enumerate, &sorted)?;
    while let Some(pair) = c.host.next_object(&items)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        slot::set_item(c, &updates, pair[1].clone(), pair[0].clone())?;
    }
    attr::set(
        c,
        &owner,
        "number_of_contraction_indices",
        source_len(c, &updates)?,
    )?;
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let out = fresh_list(c, vec![])?;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(index) = c.host.next_object(&indices)? {
            let value = attr::call(c, &updates, "get", vec![index, Value::None])?;
            attr::call(c, &out, "append", vec![value])?;
        }
        attr::set(c, &arg, "indices", out)?;
    }
    Ok(Value::None)
}

/// `merge_scalars(self)`
pub static EDITARRAYCONTRACTION_MERGE_SCALARS: Op = Op::method(
    "_EditArrayContraction.merge_scalars",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.merge_scalars",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_merge_scalars,
)
.borrow_objects();

pub fn editarraycontraction_merge_scalars(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let scalars = fresh_list(c, vec![])?;
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let f = global(c, "len")?;
        let indices = attr::get(c, &arg, "indices")?;
        let n = if c.host.exports_containers() {
            c.host.call_object(&f, vec![indices])?
        } else {
            Value::int(slot::len(c, &indices)? as i64)
        };
        if c.host.eq(&n, &Value::int(0))? {
            attr::call(c, &scalars, "append", vec![arg])?;
        }
    }
    let items = iter::of(c, &scalars)?;
    while let Some(arg) = c.host.next_object(&items)? {
        attr::call(
            c,
            &attr::get(c, &owner, "args_with_ind")?,
            "remove",
            vec![arg],
        )?;
    }
    let fromiter = if c.host.exports_containers() {
        Some(attr::get(c, &global(c, "Mul")?, "fromiter")?)
    } else {
        None
    };
    let elements = fresh_list(c, vec![])?;
    let items = iter::of(c, &scalars)?;
    while let Some(arg) = c.host.next_object(&items)? {
        attr::call(c, &elements, "append", vec![attr::get(c, &arg, "element")?])?;
    }
    let scalar = match fromiter {
        Some(f) => c.host.call_object(&f, vec![elements])?,
        None => Value::Expr(
            c.core.mul(
                iter::items(c, &elements)?
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        ),
    };
    let len = global(c, "len")?;
    let args = attr::get(c, &owner, "args_with_ind")?;
    let length = if c.host.exports_containers() {
        c.host.call_object(&len, vec![args])?
    } else {
        Value::int(slot::len(c, &args)? as i64)
    };
    if c.host.eq(&length, &Value::int(0))? {
        let args = attr::get(c, &owner, "args_with_ind")?;
        attr::call_lazy(c, &args, "append", || Ok(vec![new_arg(c, vec![scalar])?]))?;
    } else {
        let function = base::global_value(
            c,
            "sympy.tensor.array.expressions.from_array_to_matrix",
            "_a2m_tensor_product",
            Value::Builtin("_a2m_tensor_product"),
        )?;
        let args = attr::get(c, &owner, "args_with_ind")?;
        let first = slot::get_item(c, &args, &Value::int(0))?;
        let element = attr::get(c, &first, "element")?;
        let value = invoke(c, &function, vec![scalar, element])?;
        let args = attr::get(c, &owner, "args_with_ind")?;
        attr::set(
            c,
            &slot::get_item(c, &args, &Value::int(0))?,
            "element",
            value,
        )?;
    }
    Ok(Value::None)
}

/// `to_array_contraction(self)`
pub static EDITARRAYCONTRACTION_TO_ARRAY_CONTRACTION: Op = Op::method(
    "_EditArrayContraction.to_array_contraction",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.to_array_contraction",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_to_array_contraction,
)
.borrow_objects();

pub fn editarraycontraction_to_array_contraction(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let mut counter = 0;
    let factory = global(c, "defaultdict")?;
    let list_class = base::global_value(c, MODULE, "list", Value::Builtin("list"))?;
    let diagonals = if c.host.exports_containers() {
        c.host.call_object(&factory, vec![list_class])?
    } else {
        crate::object::init::default_dict(c, &[list_class], &[])?
    };
    let counts = if c.host.exports_containers() {
        c.host.call_object(&global(c, "Counter")?, vec![])?
    } else {
        fresh_dict(c)?
    };
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        if c.host.exports_containers() {
            attr::call_lazy(c, &counts, "update", || {
                let factory = global(c, "Counter")?;
                let indices = attr::get(c, &arg, "indices")?;
                Ok(vec![c.host.call_object(&factory, vec![indices])?])
            })?;
        } else {
            // Local integer-index frequency arithmetic, not a retained
            // Counter carrier or a second representation of editor state.
            let local = histogram(c, &attr::get(c, &arg, "indices")?)?;
            let items = attr::call(c, &local, "items", vec![])?;
            let items = iter::of(c, &items)?;
            while let Some(pair) = c.host.next_object(&items)? {
                let pair = crate::context::readers::unpack(c, &pair, 2)?;
                let old = count(c, &counts, &pair[0])?;
                let sum = crate::raw_ops::binary(c, crate::Arith::Add, &old, &pair[1])?;
                slot::set_item(c, &counts, pair[0].clone(), sum)?;
            }
        }
    }
    let free_count = count(c, &counts, &Value::None)?;
    let first = fresh_list(c, vec![])?;
    let second = fresh_list(c, vec![])?;
    let done = if c.host.exports_containers() {
        c.host.call_object(&global(c, "set")?, vec![])?
    } else {
        Value::Shared(crate::object::set::new(c, crate::object::set::Flavor::Set)?.object())
    };
    let mut free_counter = 0;
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let mut local_counter = 0;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(index) = c.host.next_object(&indices)? {
            if c.host.same_object(&index, &Value::None) {
                attr::call(c, &first, "append", vec![Value::int(free_counter)])?;
                local_counter += 1;
                free_counter += 1;
                continue;
            }
            if c.host.compare(">=", &index, &Value::int(0))? {
                continue;
            }
            let key = crate::raw_ops::binary(c, crate::Arith::Sub, &Value::int(-1), &index)?;
            let row = slot::get_item(c, &diagonals, &key)?;
            attr::call(c, &row, "append", vec![Value::int(counter + local_counter)])?;
            if c.host.eq(&count(c, &counts, &index)?, &Value::int(1))?
                && !slot::contains(c, &done, &index)?
            {
                let a = crate::raw_ops::binary(c, crate::Arith::Sub, &free_count, &Value::int(1))?;
                let a = crate::raw_ops::binary(c, crate::Arith::Sub, &a, &index)?;
                attr::call(c, &first, "append", vec![a])?;
                attr::call(c, &done, "add", vec![index])?;
            } else if !slot::contains(c, &done, &index)? {
                let a = crate::raw_ops::binary(c, crate::Arith::Sub, &free_count, &Value::int(1))?;
                let a = crate::raw_ops::binary(c, crate::Arith::Sub, &a, &index)?;
                attr::call(c, &second, "append", vec![a])?;
                attr::call(c, &done, "add", vec![index])?;
            }
            local_counter += 1;
        }
        let new_indices = fresh_list(c, vec![])?;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(index) = c.host.next_object(&indices)? {
            let item = if !c.host.same_object(&index, &Value::None)
                && c.host.compare(">=", &index, &Value::int(0))?
            {
                index
            } else {
                Value::None
            };
            attr::call(c, &new_indices, "append", vec![item])?;
        }
        attr::set(c, &arg, "indices", new_indices)?;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        let mut n = 0;
        while let Some(index) = c.host.next_object(&indices)? {
            if c.host.same_object(&index, &Value::None)
                || c.host.compare("<", &index, &Value::int(0))?
            {
                n += 1;
            }
        }
        counter += n;
    }
    let mut inverse = iter::items(c, &first)?;
    inverse.extend(iter::items(c, &second)?);
    let permutation = af_invert(c, &fresh_list(c, inverse)?)?;
    let filtered = fresh_list(c, vec![])?;
    let values = iter::of(c, &attr::call(c, &diagonals, "values", vec![])?)?;
    while let Some(value) = c.host.next_object(&values)? {
        if c.host
            .compare(">", &source_len(c, &value)?, &Value::int(1))?
        {
            let tuple = if c.host.exports_containers() {
                c.host.call_object(&global(c, "tuple")?, vec![value])?
            } else {
                Value::Tuple(iter::items(c, &value)?)
            };
            attr::call(c, &filtered, "append", vec![tuple])?;
        }
    }
    attr::call(c, &owner, "merge_scalars", vec![])?;
    attr::call(c, &owner, "refresh_indices", vec![])?;
    let args = fresh_list(c, vec![])?;
    let items = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&items)? {
        attr::call(c, &args, "append", vec![attr::get(c, &arg, "element")?])?;
    }
    let contractions = attr::call(c, &owner, "get_contraction_indices", vec![])?;
    // Select the outer callable before evaluating the inner product call.
    let contraction = base::global_value(
        c,
        MODULE,
        "_array_contraction",
        Value::Builtin("_array_contraction"),
    )?;
    let product = base::global_value(
        c,
        MODULE,
        "_array_tensor_product",
        Value::Builtin("_array_tensor_product"),
    )?;
    let product = invoke(c, &product, iter::items(c, &args)?)?;
    let mut inputs = vec![product];
    inputs.extend(iter::items(c, &contractions)?);
    let expr = invoke(c, &contraction, inputs)?;
    let diagonal = base::global_value(
        c,
        MODULE,
        "_array_diagonal",
        Value::Builtin("_array_diagonal"),
    )?;
    let mut inputs = vec![expr];
    inputs.extend(iter::items(c, &filtered)?);
    let mut expr = invoke(c, &diagonal, inputs)?;
    if !c
        .host
        .same_object(&attr::get(c, &owner, "_track_permutation")?, &Value::None)
    {
        let inverse = fresh_list(c, vec![])?;
        let rows = iter::of(c, &attr::get(c, &owner, "_track_permutation")?)?;
        while let Some(row) = c.host.next_object(&rows)? {
            let items = iter::of(c, &row)?;
            while let Some(item) = c.host.next_object(&items)? {
                attr::call(c, &inverse, "append", vec![item])?;
            }
        }
        let perm = af_invert(c, &inverse)?;
        let f = base::global_value(c, MODULE, "_permute_dims", Value::Builtin("_permute_dims"))?;
        expr = invoke(c, &f, vec![expr, perm])?;
    }
    let f = base::global_value(c, MODULE, "_permute_dims", Value::Builtin("_permute_dims"))?;
    invoke(c, &f, vec![expr, permutation])
}

/// `get_contraction_indices(self) -> 'list[list[int]]'`
pub static EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES: Op = Op::method(
    "_EditArrayContraction.get_contraction_indices",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_contraction_indices",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_contraction_indices,
).annotations(&[("return", "list[list[int]]")])
.borrow_objects();

pub fn editarraycontraction_get_contraction_indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = row_lists(c, &a.value(0))?;
    let mut position = 0;
    let args = iter::of(c, &attr::get(c, &a.value(0), "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(index) = c.host.next_object(&indices)? {
            if !c.host.same_object(&index, &Value::None) {
                let row = slot::get_item(c, &result, &index)?;
                attr::call(c, &row, "append", vec![Value::int(position)])?;
            }
            position += 1;
        }
    }
    Ok(result)
}

/// `get_mapping_for_index(self, ind) -> 'list[_IndPos]'`
pub static EDITARRAYCONTRACTION_GET_MAPPING_FOR_INDEX: Op = Op::method(
    "_EditArrayContraction.get_mapping_for_index",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_mapping_for_index",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("ind", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_mapping_for_index,
)
.annotations(&[("return", "list[_IndPos]")])
.borrow_objects();

pub fn editarraycontraction_get_mapping_for_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let index = a.value(1);
    if c.host.compare(
        ">=",
        &index,
        &attr::get(c, &a.value(0), "number_of_contraction_indices")?,
    )? {
        return Err(Error::InvalidArgument("index value exceeding the index range".into()).into());
    }
    let result = fresh_list(c, vec![])?;
    let args = enumerate_attr(c, &a.value(0), "args_with_ind")?;
    while let Some(pair) = c.host.next_object(&args)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        let indices = enumerate_attr(c, &pair[1], "indices")?;
        while let Some(entry) = c.host.next_object(&indices)? {
            let entry = crate::context::readers::unpack(c, &entry, 2)?;
            if source_equal(c, &index, &entry[1])? {
                let position = indpos(c, pair[0].clone(), entry[0].clone())?;
                attr::call(c, &result, "append", vec![position])?;
            }
        }
    }
    Ok(result)
}

/// `get_contraction_indices_to_ind_rel_pos(self) -> 'list[list[_IndPos]]'`
pub static EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES_TO_IND_REL_POS: Op = Op::method(
    "_EditArrayContraction.get_contraction_indices_to_ind_rel_pos",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_contraction_indices_to_ind_rel_pos",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_contraction_indices_to_ind_rel_pos,
).annotations(&[("return", "list[list[_IndPos]]")])
.borrow_objects();

pub fn editarraycontraction_get_contraction_indices_to_ind_rel_pos(
    c: &Ctx<'_>,
    a: &Args,
) -> Result<Value> {
    let result = row_lists(c, &a.value(0))?;
    let args = enumerate_attr(c, &a.value(0), "args_with_ind")?;
    while let Some(pair) = c.host.next_object(&args)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        let indices = enumerate_attr(c, &pair[1], "indices")?;
        while let Some(entry) = c.host.next_object(&indices)? {
            let entry = crate::context::readers::unpack(c, &entry, 2)?;
            if !c.host.same_object(&entry[1], &Value::None) {
                let row = slot::get_item(c, &result, &entry[1])?;
                attr::call_lazy(c, &row, "append", || {
                    Ok(vec![indpos(c, pair[0].clone(), entry[0].clone())?])
                })?;
            }
        }
    }
    Ok(result)
}

/// `count_args_with_index(self, index: 'int') -> 'int'`
pub static EDITARRAYCONTRACTION_COUNT_ARGS_WITH_INDEX: Op = Op::method(
    "_EditArrayContraction.count_args_with_index",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.count_args_with_index",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    editarraycontraction_count_args_with_index,
)
.annotations(&[("index", "int"), ("return", "int")])
.borrow_objects();

pub fn editarraycontraction_count_args_with_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut count = 0;
    let entries = iter::of(c, &attr::get(c, &a.value(0), "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&entries)? {
        if slot::contains(c, &attr::get(c, &arg, "indices")?, &a.value(1))? {
            count += 1;
        }
    }
    Ok(Value::int(count))
}

/// `get_args_with_index(self, index: 'int') -> 'list[_ArgE]'`
pub static EDITARRAYCONTRACTION_GET_ARGS_WITH_INDEX: Op = Op::method(
    "_EditArrayContraction.get_args_with_index",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_args_with_index",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_args_with_index,
)
.annotations(&[("index", "int"), ("return", "list[_ArgE]")])
.borrow_objects();

pub fn editarraycontraction_get_args_with_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = fresh_list(c, vec![])?;
    let entries = iter::of(c, &attr::get(c, &a.value(0), "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&entries)? {
        if slot::contains(c, &attr::get(c, &arg, "indices")?, &a.value(1))? {
            attr::call(c, &result, "append", vec![arg])?;
        }
    }
    Ok(result)
}

/// `track_permutation_start(self)`
pub static EDITARRAYCONTRACTION_TRACK_PERMUTATION_START: Op = Op::method(
    "_EditArrayContraction.track_permutation_start",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.track_permutation_start",
    "_EditArrayContraction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    editarraycontraction_track_permutation_start,
).borrow_objects();

pub fn editarraycontraction_track_permutation_start(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let permutation = fresh_list(c, vec![])?;
    let diagonals = fresh_list(c, vec![])?;
    let mut counter = 0;
    let mut diagonal_counter = -1;
    let args = iter::of(c, &attr::get(c, &owner, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&args)? {
        let perm = fresh_list(c, vec![])?;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(index) = c.host.next_object(&indices)? {
            if !c.host.same_object(&index, &Value::None) {
                if c.host.compare("<", &index, &Value::int(0))? {
                    attr::call(c, &diagonals, "append", vec![Value::int(diagonal_counter)])?;
                    diagonal_counter -= 1;
                }
                continue;
            }
            attr::call(c, &perm, "append", vec![Value::int(counter)])?;
            counter += 1;
        }
        attr::call(c, &permutation, "append", vec![perm])?;
    }
    let max_ind = if c.host.truthy(&permutation)? {
        let outer_max = global(c, "max")?;
        let iter = iter::of(c, &permutation)?;
        let values = crate::object::generator::generator(vec![iter], move |c, locals| {
            let Some(row) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            if c.host.truthy(&row)? {
                if c.host.exports_containers() {
                    Ok(Some(c.host.call_object(&global(c, "max")?, vec![row])?))
                } else {
                    Ok(Some(native_max(c, &row)?))
                }
            } else {
                Ok(Some(Value::int(-1)))
            }
        });
        if c.host.exports_containers() {
            c.host.call_object(&outer_max, vec![values])?
        } else {
            native_max(c, &values)?
        }
    } else {
        Value::int(-1)
    };
    let new_diagonals = fresh_list(c, vec![])?;
    let indices = iter::of(c, &diagonals)?;
    while let Some(index) = c.host.next_object(&indices)? {
        let value = crate::raw_ops::binary(c, crate::Arith::Sub, &max_ind, &index)?;
        attr::call(c, &new_diagonals, "append", vec![value])?;
    }
    // Source concatenation creates a new outer list but keeps its row objects.
    let mut rows = iter::items(c, &permutation)?;
    rows.push(new_diagonals);
    attr::set(c, &owner, "_track_permutation", fresh_list(c, rows)?)?;
    Ok(Value::None)
}

/// `track_permutation_merge(self, destination: '_ArgE', from_element: '_ArgE')`
pub static EDITARRAYCONTRACTION_TRACK_PERMUTATION_MERGE: Op = Op::method(
    "_EditArrayContraction.track_permutation_merge",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.track_permutation_merge",
    "_EditArrayContraction",
    &[
        pos("self", Ty::Any),
        pos("destination", Ty::Any),
        pos("from_element", Ty::Any),
    ],
    Ty::Any,
    editarraycontraction_track_permutation_merge,
).annotations(&[("destination", "_ArgE"), ("from_element", "_ArgE")])
.borrow_objects();

pub fn editarraycontraction_track_permutation_merge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let destination = attr::call(
        c,
        &attr::get(c, &this, "args_with_ind")?,
        "index",
        vec![a.value(1)],
    )?;
    let element = attr::call(
        c,
        &attr::get(c, &this, "args_with_ind")?,
        "index",
        vec![a.value(2)],
    )?;
    let permutation = attr::get(c, &this, "_track_permutation")?;
    let target = slot::get_item(c, &permutation, &destination)?;
    attr::call_lazy(c, &target, "extend", || {
        let permutation = attr::get(c, &this, "_track_permutation")?;
        Ok(vec![slot::get_item(c, &permutation, &element)?])
    })?;
    attr::call(
        c,
        &attr::get(c, &this, "_track_permutation")?,
        "pop",
        vec![element],
    )?;
    Ok(Value::None)
}

/// `get_absolute_free_range(self, arg: '_ArgE') -> 'typing.Tuple[int, int]'`
pub static EDITARRAYCONTRACTION_GET_ABSOLUTE_FREE_RANGE: Op = Op::method(
    "_EditArrayContraction.get_absolute_free_range",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_absolute_free_range",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_absolute_free_range,
).annotations(&[("arg", "_ArgE"), ("return", "typing.Tuple[int, int]")])
.borrow_objects();

pub fn editarraycontraction_get_absolute_free_range(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    absolute_range(c, a, true)
}

/// `get_absolute_range(self, arg: '_ArgE') -> 'typing.Tuple[int, int]'`
pub static EDITARRAYCONTRACTION_GET_ABSOLUTE_RANGE: Op = Op::method(
    "_EditArrayContraction.get_absolute_range",
    "sympy.tensor.array.expressions.array_expressions._EditArrayContraction.get_absolute_range",
    "_EditArrayContraction",
    &[pos("self", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    editarraycontraction_get_absolute_range,
)
.annotations(&[("arg", "_ArgE"), ("return", "typing.Tuple[int, int]")])
.borrow_objects();

pub fn editarraycontraction_get_absolute_range(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    absolute_range(c, a, false)
}

crate::register_ops! {
    EDITARRAYCONTRACTION_DUNDER_INIT,
    EDITARRAYCONTRACTION_INSERT_AFTER,
    EDITARRAYCONTRACTION_GET_NEW_CONTRACTION_INDEX,
    EDITARRAYCONTRACTION_REFRESH_INDICES,
    EDITARRAYCONTRACTION_MERGE_SCALARS,
    EDITARRAYCONTRACTION_TO_ARRAY_CONTRACTION,
    EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES,
    EDITARRAYCONTRACTION_GET_MAPPING_FOR_INDEX,
    EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES_TO_IND_REL_POS,
    EDITARRAYCONTRACTION_COUNT_ARGS_WITH_INDEX,
    EDITARRAYCONTRACTION_GET_ARGS_WITH_INDEX,
    EDITARRAYCONTRACTION_TRACK_PERMUTATION_START,
    EDITARRAYCONTRACTION_TRACK_PERMUTATION_MERGE,
    EDITARRAYCONTRACTION_GET_ABSOLUTE_FREE_RANGE,
    EDITARRAYCONTRACTION_GET_ABSOLUTE_RANGE,
}

pub const MODULE: &str = "sympy.tensor.array.expressions.array_expressions";
pub fn fresh_list(c: &Ctx<'_>, items: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.list_value(&Value::Tuple(items))
    } else {
        Ok(Value::Shared(list::new(items).object()))
    }
}
pub fn source_equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        c.host.eq(left, right)
    } else {
        c.host
            .truthy(&crate::object::compare::rich_equal(c, left, right)?)
    }
}
pub fn absolute_range(c: &Ctx<'_>, a: &Args, free: bool) -> Result<Value> {
    let mut counter = 0;
    let entries = iter::of(c, &attr::get(c, &a.value(0), "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&entries)? {
        let indices = attr::get(c, &arg, "indices")?;
        let length = if free {
            let mut n = 0;
            let indices = iter::of(c, &indices)?;
            while let Some(i) = c.host.next_object(&indices)? {
                if c.host.same_object(&i, &Value::None) {
                    n += 1;
                }
            }
            n
        } else {
            slot::len(c, &indices)? as i64
        };
        if source_equal(c, &arg, &a.value(1))? {
            return Ok(Value::Tuple(vec![
                Value::int(counter),
                Value::int(counter + length),
            ]));
        }
        counter += length;
    }
    Err(Error::Index("argument not found".into()).into())
}
pub fn number_of_diagonal_indices(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    use crate::object::set;
    let values = set::new(c, set::Flavor::Set)?;
    let entries = iter::of(c, &attr::get(c, this, "args_with_ind")?)?;
    while let Some(arg) = c.host.next_object(&entries)? {
        // The source finishes the comprehension before updating the outer set.
        let inner = set::new(c, set::Flavor::Set)?;
        let indices = iter::of(c, &attr::get(c, &arg, "indices")?)?;
        while let Some(i) = c.host.next_object(&indices)? {
            if !c.host.same_object(&i, &Value::None) && c.host.compare("<", &i, &Value::int(0))? {
                attr::call(c, &Value::Shared(inner.object()), "add", vec![i])?;
            }
        }
        attr::call(
            c,
            &Value::Shared(values.object()),
            "update",
            vec![Value::Shared(inner.object())],
        )?;
    }
    Ok(Value::int(
        slot::len(c, &Value::Shared(values.object()))? as i64
    ))
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.expressions.array_expressions._EditArrayContraction",
    name: "_EditArrayContraction",
    module: MODULE,
    properties: &[Property {
        name: "number_of_diagonal_indices",
        get: number_of_diagonal_indices,
        set: None,
    }],
    methods: &[
        &EDITARRAYCONTRACTION_DUNDER_INIT,
        &EDITARRAYCONTRACTION_INSERT_AFTER,
        &EDITARRAYCONTRACTION_GET_NEW_CONTRACTION_INDEX,
        &EDITARRAYCONTRACTION_REFRESH_INDICES,
        &EDITARRAYCONTRACTION_MERGE_SCALARS,
        &EDITARRAYCONTRACTION_TO_ARRAY_CONTRACTION,
        &EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES,
        &EDITARRAYCONTRACTION_GET_MAPPING_FOR_INDEX,
        &EDITARRAYCONTRACTION_GET_CONTRACTION_INDICES_TO_IND_REL_POS,
        &EDITARRAYCONTRACTION_COUNT_ARGS_WITH_INDEX,
        &EDITARRAYCONTRACTION_GET_ARGS_WITH_INDEX,
        &EDITARRAYCONTRACTION_TRACK_PERMUTATION_START,
        &EDITARRAYCONTRACTION_TRACK_PERMUTATION_MERGE,
        &EDITARRAYCONTRACTION_GET_ABSOLUTE_FREE_RANGE,
        &EDITARRAYCONTRACTION_GET_ABSOLUTE_RANGE,
    ],
};
crate::register_classes! { CLASS, }

pub fn row_lists(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let range = base::global_value(c, MODULE, "range", Value::Builtin("range"))?;
    let n = attr::get(c, this, "number_of_contraction_indices")?;
    let values = if c.host.exports_containers() {
        c.host.call_object(&range, vec![n])?
    } else {
        let n = c.index(&n, "range")?;
        let mut i = 0;
        Value::iter(move || {
            if i >= n {
                return Ok(None);
            }
            let out = Value::int(i);
            i += 1;
            Ok(Some(out))
        })
    };
    let result = fresh_list(c, vec![])?;
    let values = iter::of(c, &values)?;
    while c.host.next_object(&values)?.is_some() {
        attr::call(c, &result, "append", vec![fresh_list(c, vec![])?])?;
    }
    Ok(result)
}
pub fn enumerate_attr(c: &Ctx<'_>, owner: &Value, name: &str) -> Result<Value> {
    let enumerate = base::global_value(c, MODULE, "enumerate", Value::Builtin("enumerate"))?;
    let values = attr::get(c, owner, name)?;
    if c.host.exports_containers() {
        let out = c.host.call_object(&enumerate, vec![values])?;
        return iter::of(c, &out);
    }
    let values = iter::of(c, &values)?;
    let mut position = 0;
    Ok(crate::object::generator::generator(
        vec![values],
        move |c, locals| match c.host.next_object(&locals[0])? {
            None => Ok(None),
            Some(value) => {
                let out = Value::Tuple(vec![Value::int(position), value]);
                position += 1;
                Ok(Some(out))
            }
        },
    ))
}
pub fn indpos(c: &Ctx<'_>, arg: Value, rel: Value) -> Result<Value> {
    let class = base::global_value(
        c,
        MODULE,
        "_IndPos",
        Value::ClassIdentity(super::ind_pos_object::CLASS.identity()),
    )?;
    base::construct(c, &class, vec![arg, rel], vec![])
}

pub fn fresh_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }
}
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let fallback = match name {
        "ArrayContraction" | "ArrayTensorProduct" | "ArrayDiagonal" | "Mul" => {
            Value::Class(name.into())
        }
        _ => Value::Builtin(name),
    };
    base::global_value(c, MODULE, name, fallback)
}
pub fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Builtin(name) = function
        && let Some(op) = crate::find(name)
    {
        let args = crate::bind(op, args, std::iter::empty::<(&str, Value)>())?;
        return op.run(c, &args);
    }
    c.host.call_object(function, args)
}
pub fn is_instance(
    c: &Ctx<'_>,
    value: impl FnOnce() -> Result<Value>,
    name: &'static str,
) -> Result<bool> {
    let function = global(c, "isinstance")?;
    let value = value()?;
    let class = global(c, name)?;
    if c.host.exports_containers() {
        c.host
            .truthy(&c.host.call_object(&function, vec![value, class])?)
    } else {
        c.host.instance_of(&value, &class)
    }
}
pub fn source_len(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let f = global(c, "len")?;
    if c.host.exports_containers() {
        c.host.call_object(&f, vec![value.clone()])
    } else {
        Ok(Value::int(slot::len(c, value)? as i64))
    }
}
pub fn mapping_attr(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let f = base::global_value(
        c,
        MODULE,
        "_get_mapping_from_subranks",
        Value::Builtin("_get_mapping_from_subranks"),
    )?;
    invoke(c, &f, vec![attr::get(c, value, "subranks")?])
}
pub fn new_arg(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    let class = base::global_value(
        c,
        MODULE,
        "_ArgE",
        Value::ClassIdentity(super::array_editor9::CLASS.identity()),
    )?;
    base::construct(c, &class, args, vec![])
}
pub fn enumerated(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    enumerate_with(c, global(c, "enumerate")?, values)
}
pub fn enumerate_with(c: &Ctx<'_>, function: Value, values: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return iter::of(c, &c.host.call_object(&function, vec![values.clone()])?);
    }
    let values = iter::of(c, values)?;
    let mut index = 0;
    Ok(crate::object::generator::generator(
        vec![values],
        move |c, locals| match c.host.next_object(&locals[0])? {
            None => Ok(None),
            Some(value) => {
                let out = Value::Tuple(vec![Value::int(index), value]);
                index += 1;
                Ok(Some(out))
            }
        },
    ))
}
pub fn native_max(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let values = iter::of(c, values)?;
    let Some(mut maximum) = c.host.next_object(&values)? else {
        return Err(Error::InvalidArgument("max() iterable argument is empty".into()).into());
    };
    while let Some(value) = c.host.next_object(&values)? {
        if c.host.compare(">", &value, &maximum)? {
            maximum = value;
        }
    }
    Ok(maximum)
}

pub fn count(c: &Ctx<'_>, counts: &Value, key: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        slot::get_item(c, counts, key)
    } else {
        attr::call(c, counts, "get", vec![key.clone(), Value::int(0)])
    }
}
pub fn histogram(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let counts = fresh_dict(c)?;
    let values = iter::of(c, values)?;
    while let Some(value) = c.host.next_object(&values)? {
        let count = attr::call(c, &counts, "get", vec![value.clone(), Value::int(0)])?;
        let count = crate::raw_ops::binary(c, crate::Arith::Add, &count, &Value::int(1))?;
        slot::set_item(c, &counts, value, count)?;
    }
    Ok(counts)
}
pub fn af_invert(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let f = base::global_value(c, MODULE, "_af_invert", Value::Builtin("_af_invert"))?;
    if c.host.exports_containers() {
        return c.host.call_object(&f, vec![values.clone()]);
    }
    let n = slot::len(c, values)?;
    let inverse = fresh_list(c, vec![Value::int(0); n])?;
    let values = enumerated(c, values)?;
    while let Some(pair) = c.host.next_object(&values)? {
        let pair = crate::context::readers::unpack(c, &pair, 2)?;
        slot::set_item(c, &inverse, pair[1].clone(), pair[0].clone())?;
    }
    Ok(inverse)
}
