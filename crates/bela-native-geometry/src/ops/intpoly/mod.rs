//! Polytope integration over typed primitive records (not scalar coercions).
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos};
use crate::{Ctx, Value};
use bela_geometry::intpoly::Pv;
#[allow(unused_imports)]
use bela_geometry::prelude::*;

fn input(ctx: &Ctx<'_>, v: Value) -> Result<Pv> {
    let many = |xs: Vec<Value>| {
        xs.into_iter()
            .map(|x| input(ctx, x))
            .collect::<Result<Vec<_>>>()
    };
    Ok(match v {
        Value::None => Pv::None,
        Value::Bool(v) => Pv::Bool(v),
        Value::Int(v) => Pv::Int(v),
        Value::Float(v) => Pv::Float(v),
        Value::Str(v) => Pv::Str(v.to_string()),
        Value::Expr(v) => Pv::E(v),
        Value::Tuple(v) => Pv::Tuple(many(v)?),
        Value::List(v) => Pv::List(many(v)?),
        Value::Set(v) | Value::FrozenSet(v) => Pv::Set(many(v)?),
        Value::Dict(v) => Pv::Dict(
            v.into_iter()
                .map(|(k, v)| Ok((input(ctx, k)?, input(ctx, v)?)))
                .collect::<Result<Vec<_>>>()?,
        ),
        v => {
            if let Some(p) = ctx.host.intpoly_record(&v)? {
                p.into_inner::<Pv>()
            } else {
                Pv::Other(ctx.host.type_name(&v))
            }
        }
    })
}
fn output(v: Pv) -> Value {
    let many = |xs: Vec<Pv>| xs.into_iter().map(output).collect();
    match v {
        Pv::None | Pv::Other(_) => Value::None,
        Pv::Bool(v) => Value::Bool(v),
        Pv::Int(v) => Value::Int(v),
        Pv::Float(v) => Value::Float(v),
        Pv::Str(v) => Value::Str(v.into()),
        Pv::E(v) => Value::Expr(v),
        Pv::Tuple(v) => Value::Tuple(many(v)),
        Pv::List(v) => Value::List(many(v)),
        Pv::Set(v) => Value::Set(many(v)),
        Pv::Dict(v) => Value::Dict(v.into_iter().map(|(k, v)| (output(k), output(v))).collect()),
    }
}
pub fn record_entry(core: &bela_core::Context, name: &str, args: &[Pv]) -> bela_core::Result<Pv> {
    core.intpoly_call(
        name.strip_prefix("intpoly.").expect("intpoly descriptor"),
        args,
    )
}
pub fn entry(core: &bela_core::Context, name: &str, args: &[Pv]) -> Result<Value> {
    Ok(output(record_entry(core, name, args)?))
}
fn invoke(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = (0..a.op.params.len())
        .map(|i| input(ctx, a.value(i)))
        .collect::<Result<Vec<_>>>()?;
    ctx.detached(|| entry(ctx.core, a.op.name, &args))
}

pub static POLYTOPE_INTEGRATE: Op = Op::function(
    "intpoly.polytope_integrate",
    "sympy.integrals.intpoly.polytope_integrate",
    &[
        pos("poly", Ty::Any),
        opt("expr", Ty::Any, Lit::None),
        kwonly("clockwise", Ty::Any, Lit::Bool(false)),
        kwonly("max_degree", Ty::Any, Lit::None),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("polytope_integrate"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static DECOMPOSE: Op = Op::function(
    "intpoly.decompose",
    "sympy.integrals.intpoly.decompose",
    &[
        pos("expr", Ty::Any),
        opt("separate", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("decompose"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static HYPERPLANE_PARAMETERS: Op = Op::function(
    "intpoly.hyperplane_parameters",
    "sympy.integrals.intpoly.hyperplane_parameters",
    &[pos("poly", Ty::Any), opt("vertices", Ty::Any, Lit::None)],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("hyperplane_parameters"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static IS_VERTEX: Op = Op::function(
    "intpoly.is_vertex",
    "sympy.integrals.intpoly.is_vertex",
    &[pos("ent", Ty::Any)],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("is_vertex"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static BEST_ORIGIN: Op = Op::function(
    "intpoly.best_origin",
    "sympy.integrals.intpoly.best_origin",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("lineseg", Ty::Any),
        pos("expr", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("best_origin"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static INTEGRATION_REDUCTION: Op = Op::function(
    "intpoly.integration_reduction",
    "sympy.integrals.intpoly.integration_reduction",
    &[
        pos("facets", Ty::Any),
        pos("index", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("expr", Ty::Any),
        pos("dims", Ty::Any),
        pos("degree", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integration_reduction"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static LINESEG_INTEGRATE: Op = Op::function(
    "intpoly.lineseg_integrate",
    "sympy.integrals.intpoly.lineseg_integrate",
    &[
        pos("polygon", Ty::Any),
        pos("index", Ty::Any),
        pos("line_seg", Ty::Any),
        pos("expr", Ty::Any),
        pos("degree", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("lineseg_integrate"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static MAIN_INTEGRATE: Op = Op::function(
    "intpoly.main_integrate",
    "sympy.integrals.intpoly.main_integrate",
    &[
        pos("expr", Ty::Any),
        pos("facets", Ty::Any),
        pos("hp_params", Ty::Any),
        opt("max_degree", Ty::Any, Lit::None),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("main_integrate"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static MAIN_INTEGRATE3D: Op = Op::function(
    "intpoly.main_integrate3d",
    "sympy.integrals.intpoly.main_integrate3d",
    &[
        pos("expr", Ty::Any),
        pos("facets", Ty::Any),
        pos("vertices", Ty::Any),
        pos("hp_params", Ty::Any),
        opt("max_degree", Ty::Any, Lit::None),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("main_integrate3d"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static NORM: Op = Op::function(
    "intpoly.norm",
    "sympy.integrals.intpoly.norm",
    &[pos("point", Ty::Any)],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("norm"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static DISTANCE_TO_SIDE: Op = Op::function(
    "intpoly.distance_to_side",
    "sympy.integrals.intpoly.distance_to_side",
    &[
        pos("point", Ty::Any),
        pos("line_seg", Ty::Any),
        pos("A", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("distance_to_side"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static POLYGON_INTEGRATE: Op = Op::function(
    "intpoly.polygon_integrate",
    "sympy.integrals.intpoly.polygon_integrate",
    &[
        pos("facet", Ty::Any),
        pos("hp_param", Ty::Any),
        pos("index", Ty::Any),
        pos("facets", Ty::Any),
        pos("vertices", Ty::Any),
        pos("expr", Ty::Any),
        pos("degree", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("polygon_integrate"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static GRADIENT_TERMS: Op = Op::function(
    "intpoly.gradient_terms",
    "sympy.integrals.intpoly.gradient_terms",
    &[
        opt("binomial_power", Ty::Any, Lit::Int(0)),
        opt("no_of_gens", Ty::Any, Lit::Int(2)),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("gradient_terms"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static INTERSECTION: Op = Op::function(
    "intpoly.intersection",
    "sympy.integrals.intpoly.intersection",
    &[
        pos("geom_1", Ty::Any),
        pos("geom_2", Ty::Any),
        pos("intersection_type", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("intersection"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static POINT_SORT: Op = Op::function(
    "intpoly.point_sort",
    "sympy.integrals.intpoly.point_sort",
    &[
        pos("poly", Ty::Any),
        opt("normal", Ty::Any, Lit::None),
        opt("clockwise", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("point_sort"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static LEFT_INTEGRAL2D: Op = Op::function(
    "intpoly.left_integral2D",
    "sympy.integrals.intpoly.left_integral2D",
    &[
        pos("m", Ty::Any),
        pos("index", Ty::Any),
        pos("facets", Ty::Any),
        pos("x0", Ty::Any),
        pos("expr", Ty::Any),
        pos("gens", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("left_integral2D"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static LEFT_INTEGRAL3D: Op = Op::function(
    "intpoly.left_integral3D",
    "sympy.integrals.intpoly.left_integral3D",
    &[
        pos("facets", Ty::Any),
        pos("index", Ty::Any),
        pos("expr", Ty::Any),
        pos("vertices", Ty::Any),
        pos("hp_param", Ty::Any),
        pos("degree", Ty::Any),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("left_integral3D"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static CROSS_PRODUCT: Op = Op::function(
    "intpoly.cross_product",
    "sympy.integrals.intpoly.cross_product",
    &[pos("v1", Ty::Any), pos("v2", Ty::Any), pos("v3", Ty::Any)],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("cross_product"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static STRIP: Op = Op::function(
    "intpoly.strip",
    "sympy.integrals.intpoly.strip",
    &[pos("monom", Ty::Any)],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("strip"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub static INTEGRATION_REDUCTION_DYNAMIC: Op = Op::function(
    "intpoly.integration_reduction_dynamic",
    "sympy.integrals.intpoly.integration_reduction_dynamic",
    &[
        pos("facets", Ty::Any),
        pos("index", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("expr", Ty::Any),
        pos("degree", Ty::Any),
        pos("dims", Ty::Any),
        pos("x_index", Ty::Any),
        pos("y_index", Ty::Any),
        pos("max_index", Ty::Any),
        pos("x0", Ty::Any),
        pos("monomial_values", Ty::Any),
        pos("monom_index", Ty::Any),
        opt("vertices", Ty::Any, Lit::None),
        opt("hp_param", Ty::Any, Lit::None),
    ],
    Ty::Any,
    invoke,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integration_reduction_dynamic"),
})
.borrow_objects()
.fast(crate::Fast::PrimitiveRecords(&RECORD_KERNEL));

pub struct PrimitiveRecordKernel(
    pub fn(&bela_core::Context, &str, &[Pv]) -> bela_core::Result<Pv>,
);
pub static RECORD_KERNEL: PrimitiveRecordKernel = PrimitiveRecordKernel(record_entry);
