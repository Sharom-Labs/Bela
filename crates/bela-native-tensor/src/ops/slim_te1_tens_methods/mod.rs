//! Abstract-tensor method/property transport. The tensor family and all its
//! mutable mathematical state remain owned by bela-tensor.
use super::slim_te1_protocol::*;
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, base};
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr, Repl};
use bela_tensor::tens as tn;
use tn::{
    TensClass as T, arrays, canon, element, expr as te, head, index, matching, mul, partial,
    symmetry, tensor,
};

pub static METHOD: Op = Op::function(
    "_slim_te1_tens",
    "sympy_bela._runtime._slim_te1_tens",
    &[
        pos("name", Ty::Any),
        pos("obj", Ty::Any),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {METHOD}
pub fn free_list(v: Vec<(Expr, usize)>) -> Value {
    Value::List(
        v.into_iter()
            .map(|(i, p)| Value::Tuple(vec![Value::Expr(i), Value::int_u64(p as u64)]))
            .collect(),
    )
}
pub fn pairs(v: Vec<(usize, usize)>) -> Value {
    Value::List(v.into_iter().map(|(a, b)| int_tuple([a, b])).collect())
}
pub fn mapping_items(c: &Ctx<'_>, v: &Value, coerce: bool) -> Result<Vec<(Value, Value)>> {
    if let Value::Dict(v) = v {
        return Ok(v.clone());
    }
    let v = if coerce && !instance(c, v, "builtins", "dict")? {
        constructor(c, "builtins", "dict", vec![v.clone()])?
    } else {
        v.clone()
    };
    if let Value::Dict(v) = v {
        return Ok(v);
    }
    let items = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "items",
        vec![v],
        vec![],
    )?;
    list(c, &items)?
        .iter()
        .map(|p| {
            let p = list(c, p)?;
            Ok((p[0].clone(), p[1].clone()))
        })
        .collect()
}
pub fn dict_pairs(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Expr, Expr)>> {
    mapping_items(c, v, true)?
        .iter()
        .map(|(k, v)| Ok((sym(c, k)?, sym(c, v)?)))
        .collect()
}
fn index_pairs(c: &Ctx<'_>, a: &[Value]) -> Result<Vec<(Expr, Expr)>> {
    a.iter()
        .map(|p| {
            let p = sequence(c, p)?;
            if p.len() != 2 {
                return Err(value_error("expected (old, new) index pairs"));
            }
            Ok((p[0].clone(), p[1].clone()))
        })
        .collect()
}
fn arrays_dict(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Expr, Expr)>> {
    let items = mapping_items(c, v, false)?;
    items
        .into_iter()
        .map(|(k, v)| {
            Ok((
                sym(c, &k)?,
                sym(c, &constructor(c, "sympy.tensor.array", "Array", vec![v])?)?,
            ))
        })
        .collect()
}
fn call_indices(c: &Ctx<'_>, h: &Expr, a: &[Value]) -> Result<Vec<Expr>> {
    let types = tn::head_index_types(h);
    a.iter()
        .enumerate()
        .map(|(k, x)| {
            if let Some(raw) = c.string_value(x)
                && k < types.len()
            {
                let n = raw.trim().replace(' ', "");
                let (name, up) = match n.strip_prefix('-') {
                    Some(rest) => (rest, false),
                    None => (n.as_str(), true),
                };
                return Ok(index::tensor_index(
                    c.core,
                    index::IndexName::Name(c.core.symbol(name)),
                    &types[k],
                    up,
                    None,
                )?);
            }
            sym(c, x)
        })
        .collect()
}
fn no_attr(e: &Expr, name: &str) -> crate::NativeError {
    Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        bela_core::order::class_name(e)
    ))
    .into()
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &text(c, &a.value(0))?, a.value(1), &a.varargs)
}
pub fn method(c: &Ctx<'_>, name: &str, obj: Value, a: &[Value]) -> Result<Value> {
    let cx = c.core;
    let e = sym(c, &obj)?;
    let class = tn::class(&e).ok_or_else(|| type_error("not a tensor object"))?;
    let arg = |i| {
        a.get(i)
            .ok_or_else(|| type_error(format!("{name}() missing an argument")))
            .and_then(|v| sym(c, v))
    };
    let optional_int = |v: Option<i64>| v.map(Value::int).unwrap_or(Value::None);
    Ok(match name {
        "name" => match class {
            T::TensorIndexType
            | T::TensorIndex
            | T::WildTensorIndex
            | T::TensorHead
            | T::WildTensorHead => attr::get(c, &Value::Expr(e.args()[0].clone()), "name")?,
            _ => return Err(no_attr(&e, name)),
        },
        "dummy_name" => attr::get(c, &Value::Expr(e.args()[1].clone()), "name")?,
        "dim" => Value::Expr(tn::dim(&e).clone()),
        "eps_dim" => Value::Expr(e.args()[3].clone()),
        "metric" => optional(index::metric(&e)?),
        "delta" => Value::Expr(index::delta(&e)?),
        "epsilon" => optional(index::epsilon(&e)?),
        "set_metric" => {
            let m = a
                .first()
                .filter(|v| !none(c, &v))
                .map(|v| sym(c, v))
                .transpose()?;
            index::set_metric(&e, m);
            Value::None
        }
        "_autogenerated" => expressions(index::autogenerated(&e)),
        "tensor_index_type" => Value::Expr(tn::index_type(&e).clone()),
        "is_up" => Value::Expr(e.args()[2].clone()),
        "ignore_updown" => Value::Expr(e.args()[3].clone()),
        "base" => Value::Expr(e.args()[0].clone()),
        "generators" => Value::Expr(e.args()[1].clone()),
        "rank" => Value::int(match class {
            T::TensorSymmetry => symmetry::rank(&e)?,
            T::TensorHead | T::WildTensorHead => head::head_rank(&e) as i64,
            _ => te::rank(&e)? as i64,
        }),
        "index_types" => match class {
            T::TensorType => Value::Expr(e.args()[0].clone()),
            T::TensorHead | T::WildTensorHead => expressions(tn::head_index_types(&e)),
            T::Tensor | T::WildTensor => expressions(tn::head_index_types(tn::component(&e))),
            T::TensMul => expressions(te::index_structure(&e)?.index_types),
            _ => return Err(no_attr(&e, name)),
        },
        "symmetry" => Value::Expr(if class == T::TensorType {
            e.args()[1].clone()
        } else {
            tn::head_symmetry(&e).clone()
        }),
        "types" => {
            let mut v = vec![];
            for t in e.args()[0].args() {
                if !v.contains(t) {
                    v.push(t.clone());
                }
            }
            v.sort_by(tn::cmp_type);
            expressions(v)
        }
        "comm" => Value::int(tn::head_comm(&e) as i64),
        "unordered_indices" => Value::Expr(e.args()[4].clone()),
        "commutes_with" => {
            if matches!(class, T::TensorHead | T::WildTensorHead) {
                optional_int(head::commutes_with(&e, &arg(0)?))
            } else {
                let o = arg(0)?;
                if !tn::is_tens_expr(&o) {
                    Value::int(0)
                } else if tn::is_tensor(&o) {
                    optional_int(head::commutes_with(tn::component(&e), tn::component(&o)))
                } else {
                    Value::Class("NotImplementedError".into())
                }
            }
        }
        "__call__" => match class {
            T::TensorHead | T::WildTensorHead => {
                Value::Expr(head::call(&e, call_indices(c, &e, a)?)?)
            }
            T::TensorType => {
                let names = names(c, &a[0])?;
                let comm = a
                    .get(1)
                    .map(|v| sym(c, v))
                    .transpose()?
                    .unwrap_or_else(|| cx.integer(0));
                let heads = names
                    .iter()
                    .map(|n| {
                        head::head(
                            cx,
                            &cx.symbol(n),
                            e.args()[0].args().to_vec(),
                            Some(e.args()[1].clone()),
                            &comm,
                        )
                    })
                    .collect::<bela_core::Result<Vec<_>>>()?;
                if heads.len() == 1 {
                    Value::Expr(heads[0].clone())
                } else {
                    expressions(heads)
                }
            }
            T::WildTensExpr => Value::Expr(matching::wild_expr_call(&e, &exprs(c, a)?)?),
            _ => {
                deprecation(
                    c,
                    "\n        Calling a tensor like Tensor(*indices) is deprecated. Use\n        Tensor.substitute_indices() instead.\n        ",
                    "1.5",
                    "deprecated-tensor-fun-eval",
                )?;
                Value::Expr(te::call(&e, &exprs(c, a)?)?)
            }
        },
        "__neg__" => Value::Expr(match class {
            T::TensorIndex | T::WildTensorIndex => tn::neg(&e),
            T::WildTensExpr => tn::raw(
                cx,
                T::WildTensExpr,
                vec![te::times(cx, &e.args()[0], &cx.integer(-1))?],
            ),
            _ => te::neg(&e)?,
        }),
        "__add__" | "__radd__" if class == T::WildTensExpr => {
            let o = arg(0)?;
            if tn::class(&o) != Some(T::WildTensExpr) {
                return Err(type_error(format!(
                    "Cannot add <class 'sympy.tensor.tensor._WildTensExpr'> to {}",
                    c.host.repr(&attr::get(c, &a[0], "func")?)?
                )));
            }
            let (x, y) = if name == "__add__" {
                (&e.args()[0], &o.args()[0])
            } else {
                (&o.args()[0], &e.args()[0])
            };
            Value::Expr(tn::raw(cx, T::WildTensExpr, vec![te::add(x, y)?]))
        }
        "__add__" => Value::Expr(te::add(&e, &arg(0)?)?),
        "__radd__" => Value::Expr(te::add(&arg(0)?, &e)?),
        "__sub__" => Value::Expr(te::sub(&e, &arg(0)?)?),
        "__rsub__" => Value::Expr(te::sub(&arg(0)?, &e)?),
        "__mul__" => Value::Expr(te::mul(&e, &arg(0)?)?),
        "__rmul__" => Value::Expr(te::mul(&arg(0)?, &e)?),
        "__truediv__" => Value::Expr(te::div(&e, &arg(0)?)?),
        "__pow__" => {
            deprecation(
                c,
                "\n        The data attribute of TensorIndexType is deprecated. Use The\n        replace_with_arrays() method instead.\n        ",
                "1.4",
                "deprecated-tensorindextype-attrs",
            )?;
            Value::Expr(if tn::is_head(&e) {
                tn::valued::head_pow(&e, &arg(0)?)?
            } else {
                tn::valued::expr_pow(&e, &arg(0)?)?
            })
        }
        "_iterate_indices" | "_iterate_free_indices" | "_iterate_dummy_indices" => {
            let which = match name {
                "_iterate_indices" => te::Which::All,
                "_iterate_free_indices" => te::Which::Free,
                _ => te::Which::Dummy,
            };
            Value::List(
                te::iterate_indices(&e, which)?
                    .into_iter()
                    .map(|(i, p)| Value::Tuple(vec![Value::Expr(i), int_tuple(p)]))
                    .collect(),
            )
        }
        "coeff" => Value::Expr(te::coeff(&e)?),
        "nocoeff" => Value::Expr(te::nocoeff(&e)?),
        "get_indices" => expressions(te::get_indices(&e)?),
        "get_free_indices" => expressions(te::get_free_indices(&e)?),
        "free_indices" => {
            let v = if class == T::TensorElement {
                element::free_indices(&e)?
            } else {
                te::get_free_indices(&e)?
            };
            if class == T::TensAdd {
                Value::Set(v.into_iter().map(Value::Expr).collect())
            } else {
                expressions(v)
            }
        }
        "free" => free_list(te::free(&e)?),
        "dum" => pairs(te::dum(&e)?),
        "ext_rank" => Value::int(te::ext_rank(&e)? as i64),
        "components" => expressions(te::components(&e)?),
        "component" | "head" => Value::Expr(tn::component(&e).clone()),
        "indices" => expressions(tn::tensor_indices(&e).to_vec()),
        "free_args" => expressions(te::free_args(&e)?),
        "free_in_args" => Value::List(
            mul::free_in_args(&e)?
                .into_iter()
                .map(|(i, p, q)| {
                    Value::Tuple(vec![
                        Value::Expr(i),
                        Value::int_u64(p as u64),
                        Value::int_u64(q as u64),
                    ])
                })
                .collect(),
        ),
        "dum_in_args" => Value::List(
            mul::dum_in_args(&e)?
                .into_iter()
                .map(|(a, b, c, d)| int_tuple([a, b, c, d]))
                .collect(),
        ),
        "_get_indices_to_args_pos" => ints(mul::indices_to_args_pos(&e)?),
        "expr" => Value::Expr(e.args()[0].clone()),
        "variables" => Value::Tuple(e.args()[1..].iter().cloned().map(Value::Expr).collect()),
        "index_map" => Value::Expr(e.args()[1].clone()),
        "doit" => Value::Expr(te::doit(
            &e,
            a.first()
                .map(|v| c.host.truthy(v))
                .transpose()?
                .unwrap_or(true),
        )?),
        "canon_bp" => Value::Expr(canon::canon_bp(&e)?),
        "contract_metric" => Value::Expr(canon::contract_metric(&e, &arg(0)?)?),
        "contract_delta" => Value::Expr(canon::contract_delta(&e, &arg(0)?)?),
        "substitute_indices" => Value::Expr(canon::substitute_indices(&e, &index_pairs(c, a)?)?),
        "_replace_indices" => {
            let repl = dict_pairs(c, &a[0])?;
            Value::Expr(if class == T::PartialDerivative {
                partial::replace_indices(&e, &repl)?
            } else {
                te::replace_indices(&e, &repl)?
            })
        }
        "_set_indices" => {
            let idx = exprs(c, a)?;
            Value::Expr(if class == T::TensMul {
                mul::set_indices(&e, &idx)?
            } else {
                tensor::set_indices(&e, &idx)?
            })
        }
        "_get_symmetrized_forms" => Value::Set(
            tensor::symmetrized_forms(&e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ),
        "replace_with_arrays" => {
            let repl = arrays_dict(c, &a[0])?;
            let idx = match a.get(1) {
                Some(i) if !none(c, &i) && c.host.truthy(i)? => sequence(c, i)?,
                _ => vec![],
            };
            Value::Expr(arrays::replace_with_arrays(&e, &repl, idx)?)
        }
        "_extract_data" => {
            let (idx, v) = arrays::extract(&e, &arrays_dict(c, &a[0])?)?;
            Value::Tuple(vec![expressions(idx), Value::Expr(v)])
        }
        "split" => expressions(canon::split_any(&e)?),
        "sorted_components" => Value::Expr(if class == T::TensMul {
            mul::sorted_components(&e)?
        } else {
            e.clone()
        }),
        "perm2tensor" => Value::Expr(canon::perm2tensor(
            &e,
            &axes(c, &attr::get(c, &a[0], "array_form")?)?,
        )?),
        "expand" => Value::Expr(canon::expand(&e)?),
        "_expand_partial_derivative" => Value::Expr(partial::expand_partial_derivative(&e)?),
        "_perform_derivative" => Value::Expr(partial::perform_derivative(&e)?),
        "_eval_partial_derivative" => Value::Expr(partial::eval_partial(&e, &arg(0)?)?),
        "matches" => {
            let x = arg(0)?;
            let mut repl = Repl::default();
            if let Some(d) = a.get(1).filter(|d| !none(c, &d)) {
                for (k, v) in dict_pairs(c, d)? {
                    repl.insert(&k, &v);
                }
            }
            let old = a
                .get(2)
                .map(|v| c.host.truthy(v))
                .transpose()?
                .unwrap_or(false);
            matching::matches(&e, &x, &repl, old)?
                .map(|r| {
                    Value::Dict(
                        r.0.into_iter()
                            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                            .collect(),
                    )
                })
                .unwrap_or(Value::None)
        }
        _ => return Err(no_attr(&e, name)),
    })
}
