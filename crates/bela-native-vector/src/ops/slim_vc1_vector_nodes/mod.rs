//! Vector constructors and runtime-sensitive CoordSys3D argument policy.
use super::slim_vc1_geometry::ArgumentCodec;
use super::slim_vc1_vector::arg;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Ctx, Result, Value};
use bela_core::{Compound, Error, Expr, Node, matrix_data::Matrix};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_vector::prelude::*;
use bela_vector::{
    Family,
    coordsys::{CoordSysSpec, is_lambda},
};

pub fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn builtin(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    c.host.instance_of(
        value,
        &base::global_value(c, "builtins", name, Value::Class(name.into()))?,
    )
}
pub fn names(
    c: &Ctx<'_>,
    value: &Value,
    label: &str,
    codec: &dyn ArgumentCodec,
) -> Result<Option<[String; 3]>> {
    if none(c, value) {
        return Ok(None);
    }
    let iterator = iter::of(c, value)?;
    let mut items = Vec::new();
    while let Some(item) = codec.next(&iterator)? {
        items.push(item);
    }
    let message = format!("{label} must be an iterable of 3 string-types");
    if items.len() != 3 {
        return Err(Error::InvalidArgument(message).into());
    }
    let mut result: [String; 3] = Default::default();
    for (out, value) in result.iter_mut().zip(items) {
        *out = codec
            .strict_text(&value)?
            .ok_or_else(|| Error::Type(message.clone()))?;
    }
    Ok(Some(result))
}
pub fn matrix_in(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<Option<Matrix>> {
    if attr::has(c, value, "_rs")? {
        return codec.matrix(value).map(Some);
    }
    if let Some(matrix) = matrix_owner::get(&(value)) {
        return Ok(Some(matrix.0.clone()));
    }
    Ok(codec
        .converted(value)?
        .filter(bela_matrices::expressions::is_explicit)
        .map(|expression| bela_vector::coordsys::matrix_of(&expression)))
}
fn lambda(c: &Ctx<'_>, signature: Value, body: Value) -> Result<Expr> {
    if c.host.exports_containers() {
        let constructor = base::global_value(
            c,
            "sympy.lambda_function",
            "Lambda",
            Value::Builtin("Lambda"),
        )?;
        c.convert(
            &c.host
                .call_kw_preserving(&constructor, vec![signature, body], vec![])?,
        )
    } else {
        Ok(c.core
            .lambda_new(&c.sympify_expr(&signature)?, &c.sympify_expr(&body)?)?)
    }
}
type Transformation = (Option<Expr>, Option<Matrix>, Option<Expr>);
fn transformation(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<Transformation> {
    let sequence = if c.host.is_tuple(value)? || builtin(c, value, "list")? {
        true
    } else {
        codec
            .converted(value)?
            .is_some_and(|e| matches!(e.node(), Node::Compound(Compound::Tuple, _)))
    };
    if sequence {
        let first = c.host.item_object(c, value, &Value::int(0))?;
        if let Some(matrix) = matrix_in(c, &first, codec)? {
            return Ok((
                None,
                Some(matrix),
                Some(c.convert(&c.host.item_object(c, value, &Value::int(1))?)?),
            ));
        }
        return Ok((
            Some(lambda(
                c,
                first,
                c.host.item_object(c, value, &Value::int(1))?,
            )?),
            None,
            None,
        ));
    }
    if let Some(expression) = codec.converted(value)? {
        if is_lambda(&expression) || matches!(expression.node(), Node::Str(_)) {
            return Ok((Some(expression), None, None));
        }
    }
    if let Some(text) = codec.strict_text(value)? {
        return Ok((Some(c.core.str_atom(&text)), None, None));
    }
    if c.host.is_callable(value) {
        let variables = ["x1", "x2", "x3"]
            .iter()
            .map(|name| c.core.dummy(Some(name), &[], None))
            .collect::<bela_core::Result<Vec<_>>>()?;
        let signature = Value::Tuple(variables.iter().cloned().map(Value::Expr).collect());
        let body = c.host.call_kw_preserving(
            value,
            variables.into_iter().map(Value::Expr).collect(),
            vec![],
        )?;
        return Ok((Some(lambda(c, signature, body)?), None, None));
    }
    Err(Error::Type(format!(
        "transformation: wrong type {}",
        c.host.type_repr(value)
    ))
    .into())
}
pub fn construct(c: &Ctx<'_>, class: &str, args: &[Value]) -> Result<Value> {
    let e = |i| c.convert(arg(args, i)?);
    let all = || {
        args.iter()
            .map(|value| c.convert(value))
            .collect::<Result<Vec<_>>>()
    };
    let value = match class {
        "BaseVector" => c.core.base_vector(&e(0)?, &e(1)?)?,
        "BaseScalar" => c.core.base_scalar(&e(0)?, &e(1)?)?,
        "BaseDyadic" => c.core.base_dyadic(&e(0)?, &e(1)?)?,
        "VectorAdd" => c.core.basis_add(Family::Vector, &all()?)?,
        "DyadicAdd" => c.core.basis_add(Family::Dyadic, &all()?)?,
        "VectorMul" => c.core.basis_mul(Family::Vector, &all()?)?,
        "DyadicMul" => c.core.basis_mul(Family::Dyadic, &all()?)?,
        "VectorZero" => c.core.basis_zero(Family::Vector),
        "DyadicZero" => c.core.basis_zero(Family::Dyadic),
        "Del" => c.core.del_op(),
        "Cross" => c.core.cross_node(&e(0)?, &e(1)?)?,
        "Dot" => c.core.dot_node(&e(0)?, &e(1)?),
        "Gradient" => c.core.operator_node(Compound::Gradient, &e(0)?),
        "Divergence" => c.core.operator_node(Compound::Divergence, &e(0)?),
        "Curl" => c.core.operator_node(Compound::Curl, &e(0)?),
        "Laplacian" => c.core.operator_node(Compound::Laplacian, &e(0)?),
        "AxisOrienter" => c.core.axis_orienter(&e(0)?, &e(1)?)?,
        "BodyOrienter" | "SpaceOrienter" => c.core.three_angle_orienter(
            class == "BodyOrienter",
            [e(0)?, e(1)?, e(2)?],
            &c.host.to_str(arg(args, 3)?)?,
        )?,
        "QuaternionOrienter" => c.core.quaternion_orienter([e(0)?, e(1)?, e(2)?, e(3)?]),
        "ParametricRegion" => {
            let values = all()?;
            let first = values
                .first()
                .ok_or_else(|| Error::InvalidArgument("missing argument 0".into()))?;
            c.core
                .parametric_region(first.args().to_vec(), &values[1..])?
        }
        "ImplicitRegion" => c.core.implicit_region(e(0)?.args().to_vec(), &e(1)?),
        _ => return Err(Error::InvalidArgument(format!("unknown vector class {class:?}")).into()),
    };
    Ok(Value::Expr(value))
}
pub fn point(
    c: &Ctx<'_>,
    name: &Value,
    position: &Value,
    parent: &Value,
    codec: &dyn ArgumentCodec,
) -> Result<Value> {
    let position = codec
        .converted(position)?
        .filter(bela_vector::is_vector)
        .ok_or_else(|| {
            Error::Type(format!(
                "position should be an instance of Vector, not {}",
                c.host.type_repr(position)
            ))
        })?;
    let parent = if none(c, parent) {
        None
    } else {
        Some(
            codec
                .converted(parent)?
                .filter(bela_vector::is_point)
                .ok_or_else(|| {
                    Error::Type(format!(
                        "parent_point should be an instance of Point, not {}",
                        c.host.type_repr(parent)
                    ))
                })?,
        )
    };
    let name = c.host.to_str(name)?;
    Ok(Value::Expr(c.core.point_new(
        &name,
        &position,
        parent.as_ref(),
    )?))
}
#[allow(clippy::too_many_arguments)]
pub fn coordsys(
    c: &Ctx<'_>,
    name: &Value,
    trans: &Value,
    parent: &Value,
    location: &Value,
    rotation: &Value,
    vector_names: &Value,
    variable_names: &Value,
    codec: &dyn ArgumentCodec,
) -> Result<Value> {
    let mut spec = CoordSysSpec {
        name: c.host.to_str(name)?,
        ..Default::default()
    };
    if !none(c, trans) {
        if !none(c, location) || !none(c, rotation) {
            return Err(Error::InvalidArgument(
                "specify either `transformation` or `location`/`rotation_matrix`".into(),
            )
            .into());
        }
        let (trans, rotation, location) = transformation(c, trans, codec)?;
        spec.transformation = trans;
        spec.rotation = rotation;
        spec.location = location;
    }
    if !none(c, rotation) {
        let is_matrix = if c.host.exports_containers() {
            c.host.instance_of(
                rotation,
                &base::global_value(
                    c,
                    "sympy.matrices",
                    "MatrixBase",
                    Value::Class("MatrixBase".into()),
                )?,
            )?
        } else {
            c.host.is_explicit_matrix(rotation)
        };
        spec.rotation = matrix_in(c, rotation, codec)?.filter(|_| is_matrix);
        if spec.rotation.is_none() {
            return Err(Error::Type(
                "rotation_matrix should be an ImmutableMatrix instance".into(),
            )
            .into());
        }
    }
    if !none(c, parent) {
        spec.parent = Some(
            codec
                .converted(parent)?
                .filter(bela_vector::is_coordsys)
                .ok_or_else(|| Error::Type("parent should be a CoordSys3D/None".into()))?,
        );
        if !none(c, location) {
            spec.location = Some(
                codec
                    .converted(location)?
                    .filter(bela_vector::is_vector)
                    .ok_or_else(|| Error::Type("location should be a Vector".into()))?,
            );
        }
    }
    spec.vector_names = names(c, vector_names, "vector_names", codec)?;
    if spec.vector_names.is_some() {
        names(c, vector_names, "variable_names", codec)?;
    }
    if !none(c, variable_names) {
        let iterator = iter::of(c, variable_names)?;
        let mut result = Vec::new();
        while let Some(value) = codec.next(&iterator)? {
            result.push(c.host.to_str(&value)?);
        }
        spec.variable_names = Some(
            result
                .try_into()
                .map_err(|_| Error::Index("list index out of range".into()))?,
        );
    }
    Ok(Value::Expr(c.core.coordsys_new(spec)?))
}
pub static NEW: Op = Op::function(
    "_slim_vc1_vector_new",
    "sympy_bela._runtime._slim_vc1_vector_new",
    &[pos("class_", Ty::Str), varargs("args", Ty::Any)],
    Ty::Expr,
    |c, a| construct(c, &c.string(&a.value(0), "class")?, &a.varargs),
)
.borrow_objects();
pub static POINT: Op = Op::function(
    "_slim_vc1_vector_point",
    "sympy_bela._runtime._slim_vc1_vector_point",
    &[
        pos("name", Ty::Any),
        pos("position", Ty::Any),
        pos("parent", Ty::Any),
    ],
    Ty::Expr,
    |c, a| {
        point(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &super::slim_vc1_geometry::NativeCodec(c),
        )
    },
)
.borrow_objects();
pub static COORDSYS: Op = Op::function(
    "_slim_vc1_vector_coordsys",
    "sympy_bela._runtime._slim_vc1_vector_coordsys",
    &[
        pos("name", Ty::Any),
        pos("transformation", Ty::Any),
        pos("parent", Ty::Any),
        pos("location", Ty::Any),
        pos("rotation_matrix", Ty::Any),
        pos("vector_names", Ty::Any),
        pos("variable_names", Ty::Any),
    ],
    Ty::Expr,
    |c, a| {
        coordsys(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
            &a.value(5),
            &a.value(6),
            &super::slim_vc1_geometry::NativeCodec(c),
        )
    },
)
.borrow_objects();
crate::register_ops! { NEW, POINT, COORDSYS }
