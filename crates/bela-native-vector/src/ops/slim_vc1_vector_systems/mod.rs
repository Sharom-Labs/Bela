//! Coordinate-system, point and orienter method policy shared by all callers.
use super::slim_vc1_geometry::ArgumentCodec;
use super::slim_vc1_vector::{Output, arg, expressions, tuple};
use super::slim_vc1_vector_nodes::{matrix_in, names, none};
use crate::object::callable::{Function, function};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Ctx, MatrixClass, Result, Value};
use std::sync::Arc;
use bela_core::assume::Fact;
use bela_core::{Compound, Error, Expr, Node};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_vector::coordsys::{
    curvilinear::InverseAt,
    relations::{parent_of, root_of},
    sys_name, sys_names, sys_transformation,
};
use bela_vector::prelude::*;

pub fn matrix(value: bela_core::matrix_data::Matrix, mutable: bool) -> Value {
    matrix_owner::values::from_arc(Arc::new((
        value,
        if mutable {
            MatrixClass::MutableDense
        } else {
            MatrixClass::ImmutableDense
        },
    )))
}
fn string(expression: &Expr) -> String {
    match expression.node() {
        Node::Str(text) => text.to_string(),
        _ => expression.to_string(),
    }
}
fn optional(c: &Ctx<'_>, args: &[Value], i: usize) -> Result<Option<Expr>> {
    args.get(i)
        .filter(|value| !none(c, value))
        .map(|value| c.convert(value))
        .transpose()
}
fn inverse_at(c: &Ctx<'_>, system: &Expr, values: &[Expr; 3]) -> Result<Value> {
    Ok(match c.core.inverse_transformation_at(system, values)? {
        InverseAt::Tuple(values) => tuple(values),
        InverseAt::Matrix(value) => matrix(value, false),
    })
}
pub fn inverse_function(system: Expr) -> Value {
    function(Function {
        op: &INVERSE,
        captures: Value::Tuple(vec![Value::Expr(system)]),
        capture_names: &["system"],
        defaults: vec![],
        name: "transformation_from_parent",
        qualname: "transformation_from_parent",
        module: "sympy_bela._sympy_bela",
    })
}
pub fn inverse_value(c: &Ctx<'_>, system: &Expr, args: &[Value]) -> Result<Value> {
    let values = [
        c.convert(arg(args, 0)?)?,
        c.convert(arg(args, 1)?)?,
        c.convert(arg(args, 2)?)?,
    ];
    inverse_at(c, system, &values)
}
static INVERSE: Op = Op::function(
    "_slim_vc1_inverse_at",
    "sympy_bela._runtime._slim_vc1_inverse_at",
    &[
        pos("_captures", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let captured = crate::context::readers::list(c, &a.value(0))?;
        inverse_value(c, &c.convert(&captured[0])?, &a.varargs)
    },
)
.borrow_objects();

pub fn systems(
    c: &Ctx<'_>,
    name: &str,
    receiver: &Value,
    args: &[Value],
    codec: &dyn ArgumentCodec,
) -> Result<Option<Output>> {
    let e = || c.convert(receiver);
    let a = |i| c.convert(arg(args, i)?);
    let value = match name {
        "_name" => {
            let value = e()?;
            Value::str(&match bela_vector::class(&value) {
                Some(Compound::CoordSys3D) => sys_name(&value).to_string(),
                Some(Compound::Point) => string(&value.args()[0]),
                _ => value.to_string(),
            })
        }
        "_pretty_form" => bela_vector::print::pretty_form(&e()?)
            .map(|text| Value::str(&text))
            .unwrap_or(Value::None),
        "_latex_form" => bela_vector::print::latex_form(&e()?)
            .map(|text| Value::str(&text))
            .unwrap_or(Value::None),
        "precedence" => Value::int(i64::from(bela_vector::print::precedence(&e()?))),
        "system" | "_system" => Value::Expr(e()?.args()[1].clone()),
        "_id" => {
            let value = e()?;
            tuple([value.args()[0].clone(), value.args()[1].clone()])
        }
        "attr" => {
            let system = e()?;
            let attr = c.host.to_str(arg(args, 0)?)?;
            if let Some(value) = c.core.sys_attr(&system, &attr) {
                Value::Expr(value)
            } else if let Some(fact) = attr.strip_prefix("is_").and_then(Fact::from_name) {
                bela_core::assume::ask(&system, fact)
                    .map(Value::Bool)
                    .unwrap_or(Value::None)
            } else {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute '{attr}'",
                    c.host.type_name(receiver)
                ))
                .into());
            }
        }
        "base_vectors" => tuple(c.core.base_vectors(&e()?)),
        "base_scalars" => tuple(c.core.base_scalars(&e()?)),
        "lame_coefficients" => tuple(c.core.lame_coefficients(&e()?)?),
        "origin" | "_origin" => {
            let value = e()?;
            Value::Expr(if bela_vector::is_coordsys(&value) {
                c.core.sys_origin(&value)
            } else {
                value
            })
        }
        "_parent" => parent_of(&e()?).map(Value::Expr).unwrap_or(Value::None),
        "_root" => Value::Expr(root_of(&e()?)),
        "_vector_names" | "_variable_names" => {
            let value = e()?;
            let (vectors, scalars) = sys_names(&value);
            Value::List(
                if name == "_vector_names" {
                    vectors
                } else {
                    scalars
                }
                .into_iter()
                .map(Value::str)
                .collect(),
            )
        }
        "_transformation" => Value::Expr(sys_transformation(&e()?).clone()),
        "_parent_rotation_matrix" => matrix(c.core.parent_rotation(&e()?), false),
        "_inverse_rotation_matrix" => matrix(
            bela_vector::legacy::inverse_parent_rotation(c.core, &e()?)?,
            false,
        ),
        "transformation_to_parent" => tuple(c.core.transformation_to_parent(&e()?)?),
        "transformation_from_parent" => {
            let value = e()?;
            let parent = bela_vector::coordsys::sys_parent(&value)
                .cloned()
                .ok_or_else(|| {
                    Error::InvalidArgument(
                        "no parent coordinate system, use `transformation_from_parent_function()`"
                            .into(),
                    )
                })?;
            inverse_at(c, &value, &c.core.base_scalars(&parent))?
        }
        "transformation_from_parent_function" => return Ok(Some(Output::Inverse(e()?))),
        "_calculate_inv_trans_equations" => {
            let value = e()?;
            c.core
                .inverse_transformation_at(&value, &c.core.base_scalars(&value))?;
            Value::None
        }
        "_check_orthogonality" => Value::Bool(c.core.check_orthogonality(&a(0)?)?),
        "_rotation_trans_equations" => {
            let value = matrix_in(c, arg(args, 0)?, codec)?
                .unwrap_or_else(|| bela_core::matrix_data::Matrix::eye(c.core, 3));
            let column = expressions(c, arg(args, 1)?, codec)?;
            let column = bela_core::matrix_data::Matrix::new(column.len(), 1, column);
            tuple(
                bela_matrix::prelude::RootContext::matrix_multiply(c.core, &value, &column, None)
                    .data,
            )
        }
        "rotation_matrix" => {
            let value = e()?;
            if bela_vector::orienters::is_orienter(&value) {
                matrix(
                    c.core
                        .orienter_matrix(&value, optional(c, args, 0)?.as_ref())?,
                    false,
                )
            } else {
                let (value, mutable) = c.core.rotation_matrix(&value, &a(0)?)?;
                matrix(value, mutable)
            }
        }
        "position_wrt" => {
            let value = e()?;
            Value::Expr(if bela_vector::is_coordsys(&value) {
                c.core.sys_position_wrt(&value, &a(0)?)?
            } else {
                c.core.point_position_wrt(&value, &a(0)?)?
            })
        }
        "orient_new" => {
            let orienter = arg(args, 1)?;
            let converted = codec
                .converted(orienter)?
                .filter(bela_vector::orienters::is_orienter);
            let (orienters, single) = match converted {
                Some(value) => (vec![value], true),
                None => (expressions(c, orienter, codec)?, false),
            };
            let vector_names = args
                .get(3)
                .map(|value| names(c, value, "vector_names", codec))
                .transpose()?
                .flatten();
            let variable_names = args
                .get(4)
                .map(|value| names(c, value, "variable_names", codec))
                .transpose()?
                .flatten();
            let system = e()?;
            let name = c.host.to_str(arg(args, 0)?)?;
            let location = optional(c, args, 2)?;
            Value::Expr(c.core.orient_new(
                &system,
                &name,
                &orienters,
                single,
                location,
                vector_names,
                variable_names,
            )?)
        }
        "_pos" => Value::Expr(e()?.args()[1].clone()),
        "angle" | "angle1" | "q0" => Value::Expr(e()?.args()[0].clone()),
        "axis" | "angle2" | "q1" => Value::Expr(e()?.args()[1].clone()),
        "angle3" | "q2" => Value::Expr(e()?.args()[2].clone()),
        "q3" => Value::Expr(e()?.args()[3].clone()),
        "rot_order" => Value::str(&string(&e()?.args()[3])),
        "_parent_orient" => matrix(c.core.orienter_matrix(&e()?, None)?, false),
        _ => return Ok(None),
    };
    Ok(Some(Output::Value(value)))
}
crate::register_ops! { INVERSE }
