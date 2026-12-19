//! Array-expression properties and index bookkeeping. No Python dependency.
use super::slim_te1_protocol::*;
use crate::context::readers::type_error;
use crate::object::{attr, slot};
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use ae::{ArrClass, contraction, elements, permute, utils};
use bela_core::{Error, Expr, Node};
use bela_tensor::array_expr as ae;

pub static METHOD: Op = Op::function(
    "_slim_te1_arrexpr",
    "sympy_bela._runtime._slim_te1_arrexpr",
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
fn positions(v: impl IntoIterator<Item = Option<usize>>) -> Value {
    Value::Tuple(
        v.into_iter()
            .map(|i| i.map(|i| Value::int_u64(i as u64)).unwrap_or(Value::None))
            .collect(),
    )
}
fn keys(c: &Ctx<'_>, v: &Value) -> Result<Vec<String>> {
    list(c, v)?.iter().map(|v| c.host.repr(v)).collect()
}
pub fn shape(e: &Expr) -> Result<Value> {
    match ae::shape::shape_attr(e)? {
        None => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'shape'",
            bela_core::order::class_name(e)
        ))
        .into()),
        Some(None) => Ok(Value::None),
        Some(Some(s)) => Ok(Value::Tuple(s.into_iter().map(Value::Expr).collect())),
    }
}
fn push(
    c: &Ctx<'_>,
    cls: &str,
    down: bool,
    g: &[Vec<usize>],
    ind: &[usize],
    rank: Option<&Value>,
) -> Result<Value> {
    if cls == "ArrayContraction" {
        return Ok(if down {
            int_tuple(utils::contraction_push_down(g, ind)?)
        } else {
            positions(utils::contraction_push_up(g, ind))
        });
    }
    let rank = rank.ok_or_else(|| type_error("missing 1 required positional argument: 'rank'"))?;
    let r = usize_value(c, rank, "negative rank")?;
    Ok(if down {
        Value::Tuple(
            utils::diagonal_push_down(g, ind, r)
                .into_iter()
                .map(|p| match p {
                    Some(utils::Pos::Axis(a)) => Value::int_u64(a as u64),
                    Some(utils::Pos::Group(v)) => int_tuple(v),
                    None => Value::None,
                })
                .collect(),
        )
    } else {
        positions(utils::diagonal_push_up(g, ind, r))
    })
}
fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    method(c, &text(c, &args.value(0))?, args.value(1), &args.varargs)
}
pub fn method(c: &Ctx<'_>, name: &str, obj: Value, a: &[Value]) -> Result<Value> {
    match name {
        "_push_indices_down" | "_push_indices_up" => {
            let g = groups(c, &list(c, &a[0])?)?;
            return push(
                c,
                &text(c, &obj)?,
                name == "_push_indices_down",
                &g,
                &axes(c, &a[1])?,
                a.get(2),
            );
        }
        "_contraction_tuples_to_contraction_indices" => {
            let expr = sym(c, &a[0])?;
            let tuple_groups = list(c, &a[1])?
                .iter()
                .map(|t| {
                    list(c, t)?
                        .iter()
                        .map(|p| {
                            let p = list(c, p)?;
                            Ok((
                                usize_value(c, &p[0], "negative axis")?,
                                usize_value(c, &p[1], "negative axis")?,
                            ))
                        })
                        .collect::<Result<Vec<_>>>()
                })
                .collect::<Result<Vec<_>>>()?;
            return Ok(tuples(contraction::tuples_to_indices(
                &expr,
                &tuple_groups,
            )?));
        }
        "_check_shape" => {
            elements::check_shape(&sym(c, &a[0])?, &sequence(c, &a[1])?)?;
            return Ok(Value::None);
        }
        "_get_permutation_from_index_orders" => {
            return Ok(ints(permute::from_index_orders(
                &keys(c, &a[0])?,
                &keys(c, &a[1])?,
                integer(c, &a[2])?,
            )?));
        }
        _ => (),
    }
    let e = sym(c, &obj)?;
    let ex = |r: bela_core::Result<Expr>| r.map(Value::Expr).map_err(Into::into);
    match name {
        "shape" => shape(&e),
        "elementwise_shape" => {
            let inner = &e.args()[1];
            if matches!(inner.node(), Node::Opaque(..)) || ae::shape::shape_attr(inner)?.is_some() {
                let args = attr::get(c, &obj, "args")?;
                attr::get(c, &slot::get_item(c, &args, &Value::int(1))?, "shape")
            } else {
                shape(&e)
            }
        }
        "subranks" => Ok(Value::List(
            ae::shape::codegen_subranks(&e)?
                .into_iter()
                .map(Value::int)
                .collect(),
        )),
        "subrank" => Ok(Value::int(ae::shape::codegen_subranks(&e)?.iter().sum())),
        "_canonicalize" => ex(ae::canonicalize(&e)),
        "doit" => {
            let deep = a
                .first()
                .map(|v| c.host.truthy(v))
                .transpose()?
                .unwrap_or(true);
            ex(if deep {
                c.core.doit(&e)
            } else if ae::is(&e, ArrClass::Reshape) {
                elements::reshape_doit(&e)
            } else {
                ae::canonicalize(&e)
            })
        }
        "getitem" => {
            let item = &a[0];
            let idx = if matches!(item, Value::Tuple(_) | Value::List(_))
                || instance(c, item, "builtins", "tuple")?
                || instance(c, item, "builtins", "list")?
            {
                sequence(c, item)?
            } else if let Some(e) = c.host.basic_expr(item)?
                && matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _))
            {
                e.args().to_vec()
            } else {
                vec![sym(c, item)?]
            };
            ex(elements::getitem(&e, idx))
        }
        "as_explicit" => super::slim_te1_explicit::evaluate(c, obj, &e),
        "_get_contraction_tuples" => Ok(Value::List(
            contraction::contraction_tuples(&e)?
                .into_iter()
                .map(|g| Value::List(g.into_iter().map(|(a, b)| int_tuple([a, b])).collect()))
                .collect(),
        )),
        "_push_indices_up_nonstatic" => Ok(positions(utils::diagonal_push_up(
            &ae::groups(&e)?,
            &axes(c, &a[0])?,
            ae::shape::rank(&e.args()[0])?,
        ))),
        "free_indices" => Ok(ints(contraction::free_indices_to_position(&e)?)),
        "free_indices_to_position" => Ok(Value::Dict(
            contraction::free_indices_to_position(&e)?
                .into_iter()
                .map(|i| {
                    let i = Value::int_u64(i as u64);
                    (i.clone(), i)
                })
                .collect(),
        )),
        "_get_contraction_links" => Ok(Value::Dict(
            utils::contraction_links(&ae::shape::ucodegen_subranks(&e)?, &ae::groups(&e)?)?
                .into_iter()
                .map(|(k, v)| {
                    (
                        Value::int_u64(k as u64),
                        Value::Dict(
                            v.into_iter()
                                .map(|(p, q)| (Value::int_u64(p as u64), int_tuple([q.0, q.1])))
                                .collect(),
                        ),
                    )
                })
                .collect(),
        )),
        "_get_index_shifts" => Ok(ints(contraction::index_shifts(&e)?)),
        "_get_function_fdiff" => ex(elements::function_fdiff(&e.args()[0])),
        "_contraction_indices_to_components" => {
            if !ae::is(&e.args()[0], ArrClass::ArrayTensorProduct) {
                return Err(Error::NotImplemented(
                    "only for contractions of tensor products".into(),
                )
                .into());
            }
            Ok(Value::Dict(
                utils::mapping_from_subranks(&ae::shape::ucodegen_subranks(&e.args()[0])?)
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| (Value::int_u64(i as u64), int_tuple([p.0, p.1])))
                    .collect(),
            ))
        }
        _ => Err(Error::Attribute(format!("no array expression method {name}")).into()),
    }
}
