//! Vector field/product shapes over the existing vector engine.
use crate::context::readers::list;
use crate::op::{Lit, kwonly, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::{Compound, Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_vector::Family;
use bela_vector::coordsys::CoordSysSpec;
use bela_vector::prelude::BasisAddContext as _;
use bela_vector::prelude::BasisContext as _;
use bela_vector::prelude::BasisMulContext as _;
use bela_vector::prelude::CoordsysContext as _;
use bela_vector::prelude::CoordsysRelationsContext as _;
use bela_vector::prelude::FunctionsContext as _;
use bela_vector::prelude::ImplicitRegionContext as _;
use bela_vector::prelude::OperatorsContext as _;
use bela_vector::prelude::OrientersContext as _;
use bela_vector::prelude::PointContext as _;
use bela_vector::prelude::ProductsContext as _;
use bela_vector::prelude::RegionsContext as _;
use bela_vector::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;
use bela_vector::{self as v};
fn names(c: &Ctx<'_>, a: &Args, i: usize, label: &str) -> Result<Option<[String; 3]>> {
    let v = a.value(i);
    if v.is_none() {
        return Ok(None);
    }
    let items = list(c, &v)?;
    let message = format!("{label} must be an iterable of 3 string-types");
    if items.len() != 3 {
        return Err(Error::InvalidArgument(message).into());
    }
    let mut names: [String; 3] = Default::default();
    for (out, value) in names.iter_mut().zip(items) {
        *out = c
            .string(&value, label)
            .map_err(|_| Error::Type(message.clone()))?;
    }
    Ok(Some(names))
}
fn ex(c: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    c.sympify_expr(&a.value(i))
}
fn flag(c: &Ctx<'_>, a: &Args, i: usize) -> Result<bool> {
    c.truthy(&a.value(i))
}
fn matrix(m: bela_core::matrix_data::Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((m, MatrixClass::ImmutableDense)))
}
fn kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.name;
    if name == "vector.conic_coeff" {
        let eq = ex(c, a, 1)?;
        if c.core.total_degree(&eq)? != 2 {
            return Err(Error::InvalidArgument(String::new()).into());
        }
        let raw = a.value(0);
        let x = c.sympify_expr(&c.host.sequence_item(&raw, 0)?)?;
        let y = c.sympify_expr(&c.host.sequence_item(&raw, 1)?)?;
        return Ok(Value::Tuple(
            c.core
                .conic_coeff(&[x, y], &eq)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    if name == "vector.orthogonalize" {
        let vs = a
            .varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::List(
            c.core
                .orthogonalize(&vs, flag(c, a, 1)?)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    if name == "vector.matrix_to_vector" {
        let raw = a.value(0);
        let values = if c.host.is_explicit_matrix(&raw) {
            c.host
                .matrix(&raw)?
                .data
                .into_iter()
                .map(Value::Expr)
                .collect()
        } else {
            list(c, &raw)?
        };
        if values.len() > 3 {
            return Err(Error::Index("tuple index out of range".into()).into());
        }
        let data = values
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.matrix_to_vector(
            &bela_core::matrix_data::Matrix::new(data.len(), 1, data),
            &ex(c, a, 1)?,
        )?));
    }
    let e = ex(c, a, 0)?;
    Ok(match name {
        "CoordSys3D.locate_new" => Value::Expr(c.core.locate_new(
            &e,
            &c.string(&a.value(1), "name")?,
            &ex(c, a, 2)?,
            names(c, a, 3, "vector_names")?,
            names(c, a, 4, "variable_names")?,
        )?),
        "Point.locate_new" => Value::Expr(c.core.point_new(
            &c.string(&a.value(1), "name")?,
            &ex(c, a, 2)?,
            Some(&e),
        )?),
        "Point.express_coordinates" => Value::Tuple(
            c.core
                .express_coordinates(&e, &ex(c, a, 1)?)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ),
        "CoordSys3D.scalar_map" => Value::Dict(
            c.core
                .scalar_map(&e, &ex(c, a, 1)?)?
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
        "CoordSys3D.orient_new_axis"
        | "CoordSys3D.orient_new_body"
        | "CoordSys3D.orient_new_space"
        | "CoordSys3D.orient_new_quaternion" => {
            let axis = name.ends_with("axis");
            let orienter = if axis {
                c.core.axis_orienter(&ex(c, a, 2)?, &ex(c, a, 3)?)?
            } else if name.ends_with("quaternion") {
                c.core
                    .quaternion_orienter([ex(c, a, 2)?, ex(c, a, 3)?, ex(c, a, 4)?, ex(c, a, 5)?])
            } else {
                c.core.three_angle_orienter(
                    name.ends_with("body"),
                    [ex(c, a, 2)?, ex(c, a, 3)?, ex(c, a, 4)?],
                    &c.string(&a.value(5), "rotation_order")?,
                )?
            };
            let loc = if axis { 4 } else { 6 };
            let location = if a.value(loc).is_none() {
                None
            } else {
                Some(ex(c, a, loc)?)
            };
            Value::Expr(c.core.orient_new(
                &e,
                &c.string(&a.value(1), "name")?,
                &[orienter],
                true,
                location,
                names(c, a, loc + 1, "vector_names")?,
                names(c, a, loc + 2, "variable_names")?,
            )?)
        }
        "ImplicitRegion.singular_points" => Value::Expr(c.core.region_singular_points(&e)?),
        "ImplicitRegion.multiplicity" => {
            let raw = a.value(1);
            let raw = if let Value::Expr(e) = &raw {
                if matches!(
                    bela_geometry::class(e),
                    Some(bela_geometry::GeomClass::Point2D | bela_geometry::GeomClass::Point3D)
                ) {
                    Value::Tuple(e.args().iter().cloned().map(Value::Expr).collect())
                } else {
                    raw
                }
            } else if matches!(c.host.get_attr(&raw, "is_Point"), Ok(Value::Bool(true))) {
                c.host.get_attr(&raw, "args")?
            } else {
                raw
            };
            let point = list(c, &raw)?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(c.core.integer(c.core.region_multiplicity(&e, &point)?))
        }
        "ImplicitRegion.regular_point" => {
            let (point, ints) = c.core.region_regular_point_typed(&e)?;
            Value::Tuple(
                point
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| {
                        if ints && i < 2 {
                            if let Some(n) = e
                                .as_number()
                                .and_then(|n| n.as_integer())
                                .and_then(|n| n.to_i64())
                            {
                                return Value::int(n);
                            }
                        }
                        Value::Expr(e)
                    })
                    .collect(),
            )
        }
        "Vector.cross" => Value::Expr(c.core.vec_cross(&e, &ex(c, a, 1)?)?),
        "Dyadic.dot" | "Dyadic.cross" => {
            let raw = a.value(1);
            let other = match &raw {
                Value::Expr(e) => Some(e.clone()),
                _ => c.host.basic_expr(&raw)?,
            };
            let valid = other.as_ref().is_some_and(|e| {
                if name.ends_with("dot") {
                    v::family(e).is_some()
                } else {
                    v::is_vector(e)
                }
            });
            if !valid {
                let typ = c.host.repr(&c.host.class_of(&raw)?)?;
                return Err(Error::Type(if name.ends_with("dot") {
                    format!("Inner product is not defined for {typ} and Dyadics.")
                } else {
                    format!("{typ} not supported for cross with dyadics")
                })
                .into());
            }
            let other = other.unwrap();
            Value::Expr(if name.ends_with("dot") {
                c.core.vec_dot(&e, &other)?
            } else {
                c.core.vec_cross(&e, &other)?
            })
        }
        "Vector.outer" => Value::Expr(c.core.outer(&e, &ex(c, a, 1)?)?),
        "Vector.magnitude" => Value::Expr(c.core.vec_magnitude(&e)?),
        "Vector.normalize" => Value::Expr(c.core.vec_normalize(&e)?),
        "Vector.equals" => c
            .core
            .vec_equals(&e, &ex(c, a, 1)?)?
            .map(Value::Bool)
            .unwrap_or(Value::None),
        "Vector.projection" => {
            Value::Expr(c.core.vec_projection(&e, &ex(c, a, 1)?, flag(c, a, 2)?)?)
        }
        "Vector.separate" => Value::Dict(
            c.core
                .separate(&e)?
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
        "Vector.to_matrix" => matrix(c.core.to_matrix(&e, &ex(c, a, 1)?)?),
        "Dyadic.to_matrix" => matrix(c.core.dyadic_to_matrix(
            &e,
            &ex(c, a, 1)?,
            &if a.value(2).is_none() {
                ex(c, a, 1)?
            } else {
                ex(c, a, 2)?
            },
        )?),
        "vector.express" => Value::Expr(
            c.core.express(
                &e,
                &ex(c, a, 1)?,
                if a.value(2).is_none() {
                    None
                } else {
                    Some(ex(c, a, 2)?)
                }
                .as_ref(),
                flag(c, a, 3)?,
            )?,
        ),
        "vector.directional_derivative" => {
            Value::Expr(c.core.directional_derivative(&e, &ex(c, a, 1)?)?)
        }
        "vector.laplacian" => Value::Expr(c.core.laplacian(&e)?),
        "vector.is_conservative" => Value::Bool(c.core.is_conservative(&e)?),
        "vector.is_solenoidal" => Value::Bool(c.core.is_solenoidal(&e)?),
        "vector.scalar_potential" => Value::Expr(c.core.scalar_potential(&e, &ex(c, a, 1)?)?),
        "vector.scalar_potential_difference" => Value::Expr(c.core.scalar_potential_difference(
            &e,
            &ex(c, a, 1)?,
            &ex(c, a, 2)?,
            &ex(c, a, 3)?,
        )?),
        "vector.gradient" => Value::Expr(c.core.gradient(&e, flag(c, a, 1)?)?),
        "vector.divergence" => Value::Expr(c.core.divergence(&e, flag(c, a, 1)?)?),
        "vector.curl" => Value::Expr(c.core.curl(&e, flag(c, a, 1)?)?),
        "vector.dot" => Value::Expr(c.core.dot(&e, &ex(c, a, 1)?)?),
        "vector.cross" => Value::Expr(c.core.cross(&e, &ex(c, a, 1)?)?),
        "Del.dot" => Value::Expr(c.core.divergence(&ex(c, a, 1)?, flag(c, a, 2)?)?),
        "Del.cross" => Value::Expr(c.core.curl(&ex(c, a, 1)?, flag(c, a, 2)?)?),
        "Del.gradient" => Value::Expr(c.core.gradient(&ex(c, a, 1)?, flag(c, a, 2)?)?),
        "Cross.doit" => Value::Expr(c.core.cross(&e.args()[0], &e.args()[1])?),
        "Dot.doit" => Value::Expr(c.core.dot(&e.args()[0], &e.args()[1])?),
        "Gradient.doit" => Value::Expr(c.core.gradient(&e.args()[0], true)?),
        "Divergence.doit" => Value::Expr(c.core.divergence(&e.args()[0], true)?),
        "Curl.doit" => Value::Expr(c.core.curl(&e.args()[0], true)?),
        "Laplacian.doit" => Value::Expr(c.core.laplacian(&e.args()[0])?),
        _ => unreachable!(),
    })
}
// Private C fixture factory: each branch constructs its real checked node kind.
// It is not a public constructor shortcut and never creates undefined heads.
pub static NEW: Op = Op::function(
    "_vector.new",
    "sympy_bela._vector.new",
    &[pos("class_name", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "class_name")?;
        let valid = match name.as_str() {
            "CoordSys3D" => matches!(a.varargs.len(), 1 | 4),
            "Point" => matches!(a.varargs.len(), 2 | 3),
            "BaseVector" | "BaseScalar" | "BaseDyadic" | "Cross" | "Dot" | "ImplicitRegion"
            | "AxisOrienter" => a.varargs.len() == 2,
            "VectorZero" | "Del" => a.varargs.is_empty(),
            "Gradient" | "Divergence" | "Curl" | "Laplacian" => a.varargs.len() == 1,
            "VectorAdd" | "VectorMul" => true,
            _ => false,
        };
        if !valid {
            return Err(Error::Type("invalid checked vector fixture arguments".into()).into());
        }
        let xs = a
            .varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>();
        let e = match name.as_str() {
            "AxisOrienter" => {
                let xs = xs?;
                c.core.axis_orienter(&xs[0], &xs[1])?
            }
            "ImplicitRegion" => {
                let variables = list(c, &a.varargs[0])?
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?;
                c.core
                    .implicit_region(variables, &c.sympify_expr(&a.varargs[1])?)
            }
            "CoordSys3D" => c.core.coordsys_new(CoordSysSpec {
                name: c.string(&a.varargs[0], "name")?,
                parent: a
                    .varargs
                    .get(2)
                    .filter(|v| !v.is_none())
                    .map(|v| c.sympify_expr(v))
                    .transpose()?,
                location: a
                    .varargs
                    .get(3)
                    .filter(|v| !v.is_none())
                    .map(|v| c.sympify_expr(v))
                    .transpose()?,
                ..Default::default()
            })?,
            "BaseVector" => {
                let xs = xs?;
                c.core.base_vector(&xs[0], &xs[1])?
            }
            "BaseScalar" => {
                let xs = xs?;
                c.core.base_scalar(&xs[0], &xs[1])?
            }
            "BaseDyadic" => {
                let xs = xs?;
                c.core.base_dyadic(&xs[0], &xs[1])?
            }
            "VectorAdd" => c.core.basis_add(Family::Vector, &xs?)?,
            "VectorMul" => c.core.basis_mul(Family::Vector, &xs?)?,
            "VectorZero" => c.core.vector_zero(),
            "Point" => {
                let pos = c.sympify_expr(&a.varargs[1])?;
                let parent = a.varargs.get(2).map(|v| c.sympify_expr(v)).transpose()?;
                c.core
                    .point_new(&c.string(&a.varargs[0], "name")?, &pos, parent.as_ref())?
            }
            "Del" => c.core.del_op(),
            "Cross" => {
                let xs = xs?;
                c.core.cross_node(&xs[0], &xs[1])?
            }
            "Dot" => {
                let xs = xs?;
                c.core.dot_node(&xs[0], &xs[1])
            }
            "Gradient" | "Divergence" | "Curl" | "Laplacian" => {
                let k = match name.as_str() {
                    "Gradient" => Compound::Gradient,
                    "Divergence" => Compound::Divergence,
                    "Curl" => Compound::Curl,
                    _ => Compound::Laplacian,
                };
                c.core.operator_node(k, &xs?[0])
            }
            _ => {
                return Err(
                    Error::Type(format!("unsupported checked vector fixture {name}")).into(),
                );
            }
        };
        debug_assert!(v::class(&e).is_some());
        Ok(Value::Expr(e))
    },
);
macro_rules! methods{($($id:ident,$owner:literal,$home:literal,$name:literal,[$($p:expr),*];)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$name),$home,$owner,&[$($p),*],Ty::Any,kernel);
)*};}
macro_rules! functions{($($id:ident,$home:literal,$name:literal,[$($p:expr),*];)*)=>{$(
 pub static $id:Op=Op::function(concat!("vector.",$name),$home,&[$($p),*],Ty::Any,kernel);
)*};}

methods! {
VECTOR_OUTER,"Vector","sympy.vector.vector.Vector.outer","outer",[pos("self",Ty::Any),pos("other",Ty::Any)];
COORDSYS3D_ORIENT_NEW_AXIS,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.orient_new_axis","orient_new_axis",[pos("self",Ty::Any),pos("name",Ty::Any),pos("angle",Ty::Any),pos("axis",Ty::Any),opt("location",Ty::Any,Lit::None),opt("vector_names",Ty::Any,Lit::None),opt("variable_names",Ty::Any,Lit::None)];
DYADIC_TO_MATRIX,"Dyadic","sympy.vector.dyadic.Dyadic.to_matrix","to_matrix",[pos("self",Ty::Any),pos("system",Ty::Any),opt("second_system",Ty::Any,Lit::None)];
VECTOR_TO_MATRIX,"Vector","sympy.vector.vector.Vector.to_matrix","to_matrix",[pos("self",Ty::Any),pos("system",Ty::Any)];
IMPLICITREGION_REGULAR_POINT,"ImplicitRegion","sympy.vector.implicitregion.ImplicitRegion.regular_point","regular_point",[pos("self",Ty::Any)];
COORDSYS3D_LOCATE_NEW,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.locate_new","locate_new",[pos("self",Ty::Any),pos("name",Ty::Any),pos("position",Ty::Any),opt("vector_names",Ty::Any,Lit::None),opt("variable_names",Ty::Any,Lit::None)];
POINT_LOCATE_NEW,"Point","sympy.vector.point.Point.locate_new","locate_new",[pos("self",Ty::Any),pos("name",Ty::Any),pos("position",Ty::Any)];
VECTOR_MAGNITUDE,"Vector","sympy.vector.vector.Vector.magnitude","magnitude",[pos("self",Ty::Any)];
COORDSYS3D_SCALAR_MAP,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.scalar_map","scalar_map",[pos("self",Ty::Any),pos("other",Ty::Any)];
DEL_GRADIENT,"Del","sympy.vector.deloperator.Del.gradient","gradient",[pos("self",Ty::Any),pos("scalar_field",Ty::Any),opt("doit",Ty::Any,Lit::Bool(false))];
IMPLICITREGION_SINGULAR_POINTS,"ImplicitRegion","sympy.vector.implicitregion.ImplicitRegion.singular_points","singular_points",[pos("self",Ty::Any)];
POINT_EXPRESS_COORDINATES,"Point","sympy.vector.point.Point.express_coordinates","express_coordinates",[pos("self",Ty::Any),pos("coordinate_system",Ty::Any)];
IMPLICITREGION_MULTIPLICITY,"ImplicitRegion","sympy.vector.implicitregion.ImplicitRegion.multiplicity","multiplicity",[pos("self",Ty::Any),pos("point",Ty::Any)];
DIVERGENCE_DOIT,"Divergence","sympy.vector.operators.Divergence.doit","doit",[pos("self",Ty::Any),varkw("hints")];
CROSS_DOIT,"Cross","sympy.vector.vector.Cross.doit","doit",[pos("self",Ty::Any),varkw("hints")];
DOT_DOIT,"Dot","sympy.vector.vector.Dot.doit","doit",[pos("self",Ty::Any),varkw("hints")];
CURL_DOIT,"Curl","sympy.vector.operators.Curl.doit","doit",[pos("self",Ty::Any),varkw("hints")];
GRADIENT_DOIT,"Gradient","sympy.vector.operators.Gradient.doit","doit",[pos("self",Ty::Any),varkw("hints")];
LAPLACIAN_DOIT,"Laplacian","sympy.vector.operators.Laplacian.doit","doit",[pos("self",Ty::Any),varkw("hints")];
COORDSYS3D_ORIENT_NEW_BODY,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.orient_new_body","orient_new_body",[pos("self",Ty::Any),pos("name",Ty::Any),pos("angle1",Ty::Any),pos("angle2",Ty::Any),pos("angle3",Ty::Any),pos("rotation_order",Ty::Any),opt("location",Ty::Any,Lit::None),opt("vector_names",Ty::Any,Lit::None),opt("variable_names",Ty::Any,Lit::None)];
COORDSYS3D_ORIENT_NEW_QUATERNION,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.orient_new_quaternion","orient_new_quaternion",[pos("self",Ty::Any),pos("name",Ty::Any),pos("q0",Ty::Any),pos("q1",Ty::Any),pos("q2",Ty::Any),pos("q3",Ty::Any),opt("location",Ty::Any,Lit::None),opt("vector_names",Ty::Any,Lit::None),opt("variable_names",Ty::Any,Lit::None)];
COORDSYS3D_ORIENT_NEW_SPACE,"CoordSys3D","sympy.vector.coordsysrect.CoordSys3D.orient_new_space","orient_new_space",[pos("self",Ty::Any),pos("name",Ty::Any),pos("angle1",Ty::Any),pos("angle2",Ty::Any),pos("angle3",Ty::Any),pos("rotation_order",Ty::Any),opt("location",Ty::Any,Lit::None),opt("vector_names",Ty::Any,Lit::None),opt("variable_names",Ty::Any,Lit::None)];
DEL_CROSS,"Del","sympy.vector.deloperator.Del.cross","cross",[pos("self",Ty::Any),pos("vect",Ty::Any),opt("doit",Ty::Any,Lit::Bool(false))];
DEL_DOT,"Del","sympy.vector.deloperator.Del.dot","dot",[pos("self",Ty::Any),pos("vect",Ty::Any),opt("doit",Ty::Any,Lit::Bool(false))];
VECTOR_EQUALS,"Vector","sympy.vector.vector.Vector.equals","equals",[pos("self",Ty::Any),pos("other",Ty::Any)];
VECTOR_NORMALIZE,"Vector","sympy.vector.vector.Vector.normalize","normalize",[pos("self",Ty::Any)];
VECTOR_PROJECTION,"Vector","sympy.vector.vector.Vector.projection","projection",[pos("self",Ty::Any),pos("other",Ty::Any),opt("scalar",Ty::Any,Lit::Bool(false))];
VECTOR_SEPARATE,"Vector","sympy.vector.vector.Vector.separate","separate",[pos("self",Ty::Any)];
}
functions! {
EXPRESS,"sympy.vector.functions.express","express",[pos("expr",Ty::Any),pos("system",Ty::Any),opt("system2",Ty::Any,Lit::None),opt("variables",Ty::Any,Lit::Bool(false))];
GRADIENT,"sympy.vector.operators.gradient","gradient",[pos("scalar_field",Ty::Any),opt("doit",Ty::Any,Lit::Bool(true))];
DIVERGENCE,"sympy.vector.operators.divergence","divergence",[pos("vect",Ty::Any),opt("doit",Ty::Any,Lit::Bool(true))];
IS_SOLENOIDAL,"sympy.vector.functions.is_solenoidal","is_solenoidal",[pos("field",Ty::Any)];
IS_CONSERVATIVE,"sympy.vector.functions.is_conservative","is_conservative",[pos("field",Ty::Any)];
SCALAR_POTENTIAL,"sympy.vector.functions.scalar_potential","scalar_potential",[pos("field",Ty::Any),pos("coord_sys",Ty::Any)];
CURL,"sympy.vector.operators.curl","curl",[pos("vect",Ty::Any),opt("doit",Ty::Any,Lit::Bool(true))];
LAPLACIAN,"sympy.vector.functions.laplacian","laplacian",[pos("expr",Ty::Any)];
SCALAR_POTENTIAL_DIFFERENCE,"sympy.vector.functions.scalar_potential_difference","scalar_potential_difference",[pos("field",Ty::Any),pos("coord_sys",Ty::Any),pos("point1",Ty::Any),pos("point2",Ty::Any)];
DIRECTIONAL_DERIVATIVE,"sympy.vector.functions.directional_derivative","directional_derivative",[pos("field",Ty::Any),pos("direction_vector",Ty::Any)];
MATRIX_TO_VECTOR,"sympy.vector.functions.matrix_to_vector","matrix_to_vector",[pos("matrix",Ty::Any),pos("system",Ty::Any)];
ORTHOGONALIZE,"sympy.vector.functions.orthogonalize","orthogonalize",[varargs("vlist",Ty::Any),kwonly("orthonormal",Ty::Any,Lit::Bool(false))];
CROSS,"sympy.vector.vector.cross","cross",[pos("vect1",Ty::Any),pos("vect2",Ty::Any)];
DOT,"sympy.vector.vector.dot","dot",[pos("vect1",Ty::Any),pos("vect2",Ty::Any)];
}
methods! {
 VECTOR_CROSS,"Vector","sympy.vector.vector.Vector.cross","cross",[pos("self",Ty::Any),pos("other",Ty::Any)];
 DYADIC_DOT,"Dyadic","sympy.vector.dyadic.Dyadic.dot","dot",[pos("self",Ty::Any),pos("other",Ty::Any)];
 DYADIC_CROSS,"Dyadic","sympy.vector.dyadic.Dyadic.cross","cross",[pos("self",Ty::Any),pos("other",Ty::Any)];
}
functions! {
 CONIC_COEFF,"sympy.vector.implicitregion.conic_coeff","conic_coeff",[pos("variables",Ty::Any),pos("equation",Ty::Any)];
}
