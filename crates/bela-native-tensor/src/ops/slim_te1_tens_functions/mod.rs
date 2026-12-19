//! Module functions and TensorManager protocol over the engine-owned registry.
use super::slim_te1_protocol::*;
use super::slim_te1_tens_methods::{free_list, pairs};
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, base};
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_tensor::tens as tn;
use tn::{canon, expr as te, manager, mul};

pub static FUNCTION: Op = Op::function(
    "_slim_te1_tens_fn",
    "sympy_bela._runtime._slim_te1_tens_fn",
    &[pos("name", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {FUNCTION}
fn int_opt(c: Option<i64>) -> Value {
    c.map(Value::int).unwrap_or(Value::None)
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    function(c, &text(c, &a.value(0))?, &a.varargs)
}
pub fn function(c: &Ctx<'_>, name: &str, a: &[Value]) -> Result<Value> {
    let cx = c.core;
    let arg = |i| {
        a.get(i)
            .ok_or_else(|| type_error(format!("{name}() missing an argument")))
            .and_then(|v| sym(c, v))
    };
    Ok(match name {
        "tensor_heads" => {
            let n = names(c, &a[0])?;
            let types = sequence(c, &a[1])?;
            let symmetry = a
                .get(2)
                .filter(|s| !none(c, &s))
                .map(|s| sym(c, s))
                .transpose()?;
            let comm = a
                .get(3)
                .map(|v| sym(c, v))
                .transpose()?
                .unwrap_or_else(|| cx.integer(0));
            let heads = n
                .iter()
                .map(|n| tn::head::head(cx, &cx.symbol(n), types.clone(), symmetry.clone(), &comm))
                .collect::<bela_core::Result<Vec<_>>>()?;
            if heads.len() == 1 {
                Value::Expr(heads[0].clone())
            } else {
                expressions(heads)
            }
        }
        "get_lines" => {
            let (lines, traces, rest) = canon::get_lines(&arg(0)?, &arg(1)?)?;
            let nested = |v: Vec<Vec<usize>>| Value::List(v.into_iter().map(ints).collect());
            Value::Tuple(vec![nested(lines), nested(traces), ints(rest)])
        }
        "get_free_indices" | "get_indices" | "get_dummy_indices" => {
            let t = arg(0)?;
            if !tn::is_tens_expr(&t) {
                Value::Tuple(vec![])
            } else {
                expressions(match name {
                    "get_free_indices" => te::get_free_indices(&t),
                    "get_indices" => te::get_indices(&t),
                    _ => te::get_dummy_indices(&t),
                }?)
            }
        }
        "get_coeff" => Value::Expr(canon::get_coeff(&arg(0)?)?),
        "perm2tensor" => {
            let t = arg(0)?;
            Value::Expr(if !tn::is_tens_expr(&t) {
                t
            } else {
                canon::perm2tensor(&t, &axes(c, &attr::get(c, &a[1], "array_form")?)?)?
            })
        }
        "substitute_indices" => {
            let t = arg(0)?;
            let pairs = a[1..]
                .iter()
                .map(|p| {
                    let v = sequence(c, p)?;
                    if v.len() != 2 {
                        return Err(value_error("expected (old, new) index pairs"));
                    }
                    Ok((v[0].clone(), v[1].clone()))
                })
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(canon::substitute_indices(&t, &pairs)?)
        }
        "_dedupe_indices" => optional(mul::dedupe_indices(&arg(0)?, &sequence(c, &a[1])?)?),
        "is_tens_expr" => Value::Bool(tn::is_tens_expr(&arg(0)?)),
        "class_of" => tn::class(&arg(0)?)
            .map(|c| Value::str(c.name()))
            .unwrap_or(Value::None),
        "comm" => Value::List(
            manager::comm_table()
                .into_iter()
                .map(|row| {
                    Value::Dict(
                        row.into_iter()
                            .map(|(k, v)| (Value::int(k as i64), int_opt(v)))
                            .collect(),
                    )
                })
                .collect(),
        ),
        "_comm_symbols2i" | "_comm_i2symbol" => {
            let mut items = (0..3)
                .map(|i| (Value::int(i), Value::int(i)))
                .collect::<Vec<_>>();
            for (k, n) in manager::symbols() {
                let k = Value::Expr(k);
                let n = Value::int_u64(n as u64);
                items.push(if name == "_comm_symbols2i" {
                    (k, n)
                } else {
                    (n, k)
                });
            }
            Value::Dict(items)
        }
        "from_data" => {
            let free = list(c, &a[2])?
                .iter()
                .map(|p| {
                    let p = list(c, p)?;
                    Ok((sym(c, &p[0])?, usize_value(c, &p[1], "negative position")?))
                })
                .collect::<Result<Vec<_>>>()?;
            let dum = list(c, &a[3])?
                .iter()
                .map(|p| {
                    let p = axes(c, p)?;
                    Ok((p[0], p[1]))
                })
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(mul::from_data(
                cx,
                &arg(0)?,
                &sequence(c, &a[1])?,
                free,
                dum,
            )?)
        }
        "_contract_indices_for_derivative" => {
            let data = tn::partial::contract_for_derivative(&arg(0)?, &sequence(c, &a[1])?)?;
            Value::Tuple(vec![
                expressions(data.args),
                expressions(data.indices),
                free_list(data.free),
                pairs(data.dum),
            ])
        }
        "comm_symbols2i" => Value::int_u64(manager::comm_symbols2i(&c.sympify_expr(&a[0])?) as u64),
        "comm_i2symbol" => {
            let i = integer(c, &a[0])? as usize;
            if i < 3 {
                Value::int_u64(i as u64)
            } else {
                Value::Expr(manager::comm_i2symbol(cx, i)?)
            }
        }
        "set_comm" => {
            let relation = if none(c, &a[2]) {
                None
            } else {
                Some(integer(c, &a[2])?)
            };
            if !matches!(relation, None | Some(0) | Some(1))
                || !none(c, &a[2])
                    && (c.string_value(&a[2]).is_some() || c.host.float(&a[2]).is_err())
            {
                return Err(value_error("`c` can assume only the values 0, 1 or None"));
            }
            manager::set_comm(&c.sympify_expr(&a[0])?, &c.sympify_expr(&a[1])?, relation)?;
            base::call_global(
                c,
                "sympy.core.cache",
                "clear_cache",
                vec![],
                vec![],
                |c, a| call_table(c, "clear_cache", a, vec![]),
            )?;
            Value::None
        }
        "get_comm" => int_opt(manager::get_comm(
            integer(c, &a[0])? as usize,
            integer(c, &a[1])? as usize,
        )),
        "clear" => {
            manager::clear();
            Value::None
        }
        _ => return Err(type_error(format!("no tensor function {name}"))),
    })
}
