#![allow(clippy::unnecessary_wraps)]
//! Shared-table operations of `sympy.vector.coordsysrect` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use bela_geometry::prelude::RegionsContext;
#[allow(unused_imports)]
use bela_geometry::prelude::*;
use bela_vector::prelude::BasisContext as _;
use bela_vector::prelude::CoordsysContext as _;
use bela_vector::prelude::CoordsysCurvilinearContext as _;
use bela_vector::prelude::CoordsysRelationsContext as _;
use bela_vector::prelude::ImplicitRegionContext as _;
use bela_vector::prelude::OrientersContext as _;
use bela_vector::prelude::PointContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::Error;
pub mod arguments;
use arguments::{names, optional_expr, region_params, transformation};

fn expressions(items: impl IntoIterator<Item = bela_core::Expr>) -> Value {
    Value::Tuple(items.into_iter().map(Value::Expr).collect())
}
fn matrix(m: bela_core::matrix_data::Matrix, mutable: bool) -> Value {
    matrix_owner::values::from_arc(Arc::new((
        m,
        if mutable {
            MatrixClass::MutableDense
        } else {
            MatrixClass::ImmutableDense
        },
    )))
}

/// `lame_coefficients(self)`
pub static COORDSYS3D_LAME_COEFFICIENTS: Op = Op::method(
    "CoordSys3D.lame_coefficients",
    "sympy.vector.coordsysrect.CoordSys3D.lame_coefficients",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_lame_coefficients,
);

fn coordsys3d_lame_coefficients(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expressions(
        c.core.lame_coefficients(&c.convert(&a.value(0))?)?,
    ))
}

/// `base_scalars(self)`
pub static COORDSYS3D_BASE_SCALARS: Op = Op::method(
    "CoordSys3D.base_scalars",
    "sympy.vector.coordsysrect.CoordSys3D.base_scalars",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_base_scalars,
);

fn coordsys3d_base_scalars(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expressions(c.core.base_scalars(&c.convert(&a.value(0))?)))
}

/// `transformation_to_parent(self)`
pub static COORDSYS3D_TRANSFORMATION_TO_PARENT: Op = Op::method(
    "CoordSys3D.transformation_to_parent",
    "sympy.vector.coordsysrect.CoordSys3D.transformation_to_parent",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_transformation_to_parent,
);

fn coordsys3d_transformation_to_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expressions(
        c.core.transformation_to_parent(&c.convert(&a.value(0))?)?,
    ))
}

/// `base_vectors(self)`
pub static COORDSYS3D_BASE_VECTORS: Op = Op::method(
    "CoordSys3D.base_vectors",
    "sympy.vector.coordsysrect.CoordSys3D.base_vectors",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_base_vectors,
);

fn coordsys3d_base_vectors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expressions(c.core.base_vectors(&c.convert(&a.value(0))?)))
}

/// `position_wrt(self, other)`
pub static COORDSYS3D_POSITION_WRT: Op = Op::method(
    "CoordSys3D.position_wrt",
    "sympy.vector.coordsysrect.CoordSys3D.position_wrt",
    "CoordSys3D",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    coordsys3d_position_wrt,
);

fn coordsys3d_position_wrt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.sys_position_wrt(
        &c.convert(&a.value(0))?,
        &c.convert(&a.value(1))?,
    )?))
}

/// `position_wrt(self, other)`
pub static POINT_POSITION_WRT: Op = Op::method(
    "Point.position_wrt",
    "sympy.vector.point.Point.position_wrt",
    "Point",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    point_position_wrt,
);

fn point_position_wrt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.point_position_wrt(
        &c.convert(&a.value(0))?,
        &c.convert(&a.value(1))?,
    )?))
}

/// `transformation_from_parent_function(self)`
pub static COORDSYS3D_TRANSFORMATION_FROM_PARENT_FUNCTION: Op = Op::method(
    "CoordSys3D.transformation_from_parent_function",
    "sympy.vector.coordsysrect.CoordSys3D.transformation_from_parent_function",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_transformation_from_parent_function,
);

fn coordsys3d_transformation_from_parent_function(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = c.convert(&a.value(0))?;
    // Preserve the existing engine's lazy inverse evaluation, including
    // equation-defined systems after `_calculate_inv_trans_equations`.
    Ok(crate::object::callable::function(
        crate::object::callable::Function {
            op: &INVERSE_AT,
            captures: Value::Tuple(vec![Value::Expr(c.convert(&a.value(0))?)]),
            capture_names: &["system"],
            defaults: vec![],
            name: "<lambda>",
            qualname: if matches!(
                bela_vector::coordsys::sys_transformation(&system).node(),
                bela_core::Node::Str(_)
            ) {
                "CoordSys3D._set_inv_trans_equations.<locals>.<lambda>"
            } else {
                "CoordSys3D.__new__.<locals>.<lambda>"
            },
            module: "sympy.vector.coordsysrect",
        },
    ))
}

/// `orient_new(self, name, orienters, location=None, vector_names=None, variable_names=None)`
pub static COORDSYS3D_ORIENT_NEW: Op = Op::method(
    "CoordSys3D.orient_new",
    "sympy.vector.coordsysrect.CoordSys3D.orient_new",
    "CoordSys3D",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("orienters", Ty::Any),
        opt("location", Ty::Any, Lit::None),
        opt("vector_names", Ty::Any, Lit::None),
        opt("variable_names", Ty::Any, Lit::None),
    ],
    Ty::Any,
    coordsys3d_orient_new,
);

fn coordsys3d_orient_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.value(2);
    let one = c
        .convert(&raw)
        .ok()
        .filter(bela_vector::orienters::is_orienter);
    let single = one.is_some();
    let orienters = match one {
        Some(e) => vec![e],
        None => crate::context::readers::list(c, &raw)?
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?,
    };
    Ok(Value::Expr(c.core.orient_new(
        &c.convert(&a.value(0))?,
        &c.string(&a.value(1), "name")?,
        &orienters,
        single,
        optional_expr(c, &a.value(3))?,
        names(c, &a.value(4), "vector_names")?,
        names(c, &a.value(5), "variable_names")?,
    )?))
}

/// `rotation_matrix(self, other)`
pub static COORDSYS3D_ROTATION_MATRIX: Op = Op::method(
    "CoordSys3D.rotation_matrix",
    "sympy.vector.coordsysrect.CoordSys3D.rotation_matrix",
    "CoordSys3D",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    coordsys3d_rotation_matrix,
);

fn coordsys3d_rotation_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (m, mutable) = c
        .core
        .rotation_matrix(&c.convert(&a.value(0))?, &c.convert(&a.value(1))?)?;
    Ok(matrix(m, mutable))
}

/// `rotation_matrix(self, system)`
pub static AXISORIENTER_ROTATION_MATRIX: Op = Op::method(
    "AxisOrienter.rotation_matrix",
    "sympy.vector.orienters.AxisOrienter.rotation_matrix",
    "AxisOrienter",
    &[pos("self", Ty::Any), pos("system", Ty::Any)],
    Ty::Any,
    axisorienter_rotation_matrix,
);

fn axisorienter_rotation_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = if a.value(1).is_none() {
        None
    } else {
        Some(c.convert(&a.value(1))?)
    };
    Ok(matrix(
        c.core
            .orienter_matrix(&c.convert(&a.value(0))?, system.as_ref())?,
        false,
    ))
}

/// `create_new(self, name, transformation, variable_names=None, vector_names=None)`
pub static COORDSYS3D_CREATE_NEW: Op = Op::method(
    "CoordSys3D.create_new",
    "sympy.vector.coordsysrect.CoordSys3D.create_new",
    "CoordSys3D",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("transformation", Ty::Any),
        opt("variable_names", Ty::Any, Lit::None),
        opt("vector_names", Ty::Any, Lit::None),
    ],
    Ty::Any,
    coordsys3d_create_new,
);

fn coordsys3d_create_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (transformation, rotation, location) = transformation(c, &a.value(2))?;
    Ok(Value::Expr(c.core.coordsys_new(
        bela_vector::coordsys::CoordSysSpec {
            name: c.host.to_str(&a.value(1))?,
            parent: Some(c.convert(&a.value(0))?),
            transformation,
            rotation,
            location,
            vector_names: names(c, &a.value(4), "vector_names")?,
            variable_names: names(c, &a.value(3), "variable_names")?,
        },
    )?))
}

/// `transformation_from_parent(self)`
pub static COORDSYS3D_TRANSFORMATION_FROM_PARENT: Op = Op::method(
    "CoordSys3D.transformation_from_parent",
    "sympy.vector.coordsysrect.CoordSys3D.transformation_from_parent",
    "CoordSys3D",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coordsys3d_transformation_from_parent,
);

fn coordsys3d_transformation_from_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = c.convert(&a.value(0))?;
    let parent = bela_vector::coordsys::sys_parent(&system).ok_or_else(|| {
        Error::InvalidArgument(
            "no parent coordinate system, use `transformation_from_parent_function()`".into(),
        )
    })?;
    match c
        .core
        .inverse_transformation_at(&system, &c.core.base_scalars(parent))?
    {
        bela_vector::coordsys::curvilinear::InverseAt::Tuple(items) => Ok(expressions(items)),
        bela_vector::coordsys::curvilinear::InverseAt::Matrix(m) => Ok(matrix(m, false)),
    }
}

/// `parametric_region_list(reg)`
pub static PARAMETRIC_REGION_LIST: Op = Op::function(
    "parametric_region_list",
    "sympy.vector.parametricregion.parametric_region_list",
    &[
        pos("reg", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    parametric_region_list,
)
.published_signature("(reg)");

fn parametric_region_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let region = c.convert(&a.value(0))?;
    let implicit = bela_vector::class(&region) == Some(bela_core::Compound::ImplicitRegion);
    let point_or_curve = bela_geometry::class(&region)
        .is_some_and(|class| matches!(class.name(), "Point" | "Point2D" | "Point3D" | "Curve"));
    let descriptor = if implicit {
        &IMPLICIT_DISPATCH
    } else if point_or_curve {
        &SINGLE_DISPATCH
    } else {
        &PARAMETER_DISPATCH
    };
    let bound = crate::bind(
        descriptor,
        std::iter::once(a.value(0))
            .chain(a.varargs.iter().cloned())
            .collect(),
        a.varkw.iter().map(|(k, v)| (k.as_str(), v.clone())),
    )?;
    let values = if implicit {
        vec![
            c.core
                .implicit_region_parametric(&region, &region_params(c, &bound.value(1))?)?,
        ]
    } else {
        let parameter = if point_or_curve {
            bela_geometry::GArg::Str("t".into())
        } else {
            let raw = bound.value(1);
            match c.string_value(&raw) {
                Some(name) => bela_geometry::GArg::Str(name),
                None => bela_geometry::GArg::Expr(c.convert(&raw)?),
            }
        };
        c.core
            .geometry_region_list(&region, &parameter)?
            .ok_or_else(|| {
                Error::InvalidArgument(
                    "SymPy cannot determine parametric representation of the region.".into(),
                )
            })?
    };
    Ok(Value::List(values.into_iter().map(Value::Expr).collect()))
}

/// `rational_parametrization(self, parameters=('t', 's'), reg_point=None)`
pub static IMPLICITREGION_RATIONAL_PARAMETRIZATION: Op = Op::method(
    "ImplicitRegion.rational_parametrization",
    "sympy.vector.implicitregion.ImplicitRegion.rational_parametrization",
    "ImplicitRegion",
    &[
        pos("self", Ty::Any),
        opt(
            "parameters",
            Ty::Any,
            Lit::Tuple(&[Lit::Str("t"), Lit::Str("s")]),
        ),
        opt("reg_point", Ty::Any, Lit::None),
    ],
    Ty::Any,
    implicitregion_rational_parametrization,
);

fn implicitregion_rational_parametrization(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let parameters = region_params(c, &a.value(1))?;
    let point = if a.value(2).is_none() {
        None
    } else {
        Some(
            crate::context::readers::list(c, &a.value(2))?
                .iter()
                .map(|v| c.convert(v))
                .collect::<Result<Vec<_>>>()?,
        )
    };
    Ok(expressions(c.core.rational_parametrization(
        &c.convert(&a.value(0))?,
        &parameters,
        point.as_deref(),
    )?))
}

// Source singledispatch signatures; the forwarding wrapper publishes `(reg)`.
static SINGLE_DISPATCH: Op = Op::function(
    "_",
    "sympy.vector.parametricregion._",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::None),
);
static PARAMETER_DISPATCH: Op = Op::function(
    "_",
    "sympy.vector.parametricregion._",
    &[
        pos("obj", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t")),
    ],
    Ty::Any,
    |_, _| Ok(Value::None),
);
static IMPLICIT_DISPATCH: Op = Op::function(
    "_",
    "sympy.vector.parametricregion._",
    &[
        pos("obj", Ty::Any),
        opt(
            "parameters",
            Ty::Any,
            Lit::Tuple(&[Lit::Str("t"), Lit::Str("s")]),
        ),
    ],
    Ty::Any,
    |_, _| Ok(Value::None),
);

static INVERSE_AT: Op = Op::function(
    "_vector_inverse_at",
    "sympy_bela._runtime._vector_inverse_at",
    &[
        pos("_captures", Ty::Any),
        pos("x", Ty::Any),
        pos("y", Ty::Any),
        pos("z", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let captures = crate::context::readers::list(c, &a.value(0))?;
        let system = c.core.import(&c.convert(&captures[0])?)?;
        let xyz = [
            c.sympify_expr(&a.value(1))?,
            c.sympify_expr(&a.value(2))?,
            c.sympify_expr(&a.value(3))?,
        ];
        let xyz = [
            c.core.import(&xyz[0])?,
            c.core.import(&xyz[1])?,
            c.core.import(&xyz[2])?,
        ];
        match c.core.inverse_transformation_at(&system, &xyz)? {
            bela_vector::coordsys::curvilinear::InverseAt::Tuple(items) => Ok(expressions(items)),
            bela_vector::coordsys::curvilinear::InverseAt::Matrix(m) => Ok(matrix(m, false)),
        }
    },
);

crate::register_ops! {
    INVERSE_AT,
    COORDSYS3D_LAME_COEFFICIENTS,
    COORDSYS3D_BASE_SCALARS,
    COORDSYS3D_TRANSFORMATION_TO_PARENT,
    COORDSYS3D_BASE_VECTORS,
    COORDSYS3D_POSITION_WRT,
    POINT_POSITION_WRT,
    COORDSYS3D_TRANSFORMATION_FROM_PARENT_FUNCTION,
    COORDSYS3D_ORIENT_NEW,
    COORDSYS3D_ROTATION_MATRIX,
    AXISORIENTER_ROTATION_MATRIX,
    COORDSYS3D_CREATE_NEW,
    COORDSYS3D_TRANSFORMATION_FROM_PARENT,
    PARAMETRIC_REGION_LIST,
    IMPLICITREGION_RATIONAL_PARAMETRIZATION,
}
