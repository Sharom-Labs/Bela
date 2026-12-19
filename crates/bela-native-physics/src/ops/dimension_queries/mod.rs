//! Dimension-system queries, using native unit expressions and typed powers.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Items, Result, Value};
use bela_core::{Error, Expr, Node, Number};
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::units::DimensionRules;
use bela_physics::units::TypedDependencies;

fn dim(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(s) = ctx.string_value(v) {
        return Ok(ctx.core.symbol(&s));
    }
    Ok(ctx.core.import(&ctx.sympify_expr(v)?)?)
}
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    match ctx.items(v)? {
        Some(Items::Mapping(kv)) => Ok(kv),
        _ => Err(Error::Type("expected a dimension dependency mapping".into()).into()),
    }
}
fn equal(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if let (Value::Dict(a), Value::Dict(b)) = (a, b) {
        if a.len() != b.len() {
            return Ok(false);
        }
        for (key, value) in a {
            let mut found = false;
            for (other, other_value) in b {
                if ctx.host.same_object(key, other) || ctx.host.eq(key, other)? {
                    if !ctx.host.same_object(value, other_value)
                        && !ctx.host.eq(value, other_value)?
                    {
                        return Ok(false);
                    }
                    found = true;
                    break;
                }
            }
            if !found {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    ctx.host.eq(a, b)
}
fn typed_value(d: TypedDependencies) -> Value {
    Value::Dict(
        d.into_iter()
            .map(|(k, v)| {
                let power = if v.python_int {
                    if let Some(Number::Integer(i)) = v.value.as_number() {
                        Value::Int(i.clone())
                    } else {
                        Value::Expr(v.value)
                    }
                } else {
                    Value::Expr(v.value)
                };
                (Value::Expr(k), power)
            })
            .collect(),
    )
}
fn dependencies(ctx: &Ctx<'_>, system: &Value, dimension: &Value, mark: bool) -> Result<Value> {
    if ctx.host.overrides(system, "get_dimensional_dependencies") {
        return ctx.host.call_method(
            system,
            "get_dimensional_dependencies",
            vec![dimension.clone()],
            if mark {
                vec![("mark_dimensionless".into(), Value::Bool(true))]
            } else {
                vec![]
            },
        );
    }
    own_dependencies(ctx, system, dimension, mark, false)
}
fn own_dependencies(
    ctx: &Ctx<'_>,
    system: &Value,
    dimension: &Value,
    mark: bool,
    private: bool,
) -> Result<Value> {
    if !private
        && ctx
            .host
            .overrides(system, "_get_dimensional_dependencies_for_name")
    {
        let deps = ctx.host.call_method(
            system,
            "_get_dimensional_dependencies_for_name",
            vec![dimension.clone()],
            vec![],
        )?;
        if mark && equal(ctx, &deps, &Value::Dict(vec![]))? {
            return Ok(Value::Dict(vec![(
                Value::Expr(ctx.core.unit_dimension(&ctx.core.one(), None)?),
                Value::int(1),
            )]));
        }
        return Ok(Value::Dict(mapping(ctx, &deps)?));
    }
    Ok(typed_value(ctx.core.unit_typed_dimensional_dependencies(
        &ctx.core.unit_import_dimension_system(&ctx.basic(system)?)?,
        &dim(ctx, dimension)?,
        mark,
    )?))
}

fn custom_dependencies(ctx: &Ctx<'_>, system: &Value) -> bool {
    ctx.host.overrides(system, "get_dimensional_dependencies")
        || ctx
            .host
            .overrides(system, "_get_dimensional_dependencies_for_name")
}
fn base_dimensions(ctx: &Ctx<'_>, system: &Value) -> Result<Vec<Value>> {
    // base_dims is a stored tuple, not a mathematical property.
    if let Some(e) = system.to_expr() {
        return Ok(e.args()[0]
            .args()
            .iter()
            .cloned()
            .map(Value::Expr)
            .collect());
    }
    crate::context::readers::list(ctx, &ctx.host.get_attr(system, "base_dims")?)
}
fn can_vector(
    ctx: &Ctx<'_>,
    system: &Value,
    dimension: &Value,
) -> Result<bela_core::matrix_data::Matrix> {
    if !custom_dependencies(ctx, system) {
        let e = ctx.core.unit_dimension_canonical_vector(
            &ctx.core.unit_import_dimension_system(&ctx.basic(system)?)?,
            &dim(ctx, dimension)?,
        )?;
        return Ok(bela_core::matrix_node::to_matrix(&e)?);
    }
    let mut canonical = Vec::new();
    for base in base_dimensions(ctx, system)? {
        for (key, _) in mapping(ctx, &dependencies(ctx, system, &base, false)?)? {
            let mut found = false;
            for (_, other) in &canonical {
                if ctx.host.eq(&key, other)? {
                    found = true;
                    break;
                }
            }
            if !found {
                canonical.push((ctx.host.to_str(&key)?, key));
            }
        }
    }
    canonical.sort_by(|a, b| a.0.cmp(&b.0));
    let deps = mapping(ctx, &dependencies(ctx, system, dimension, false)?)?;
    let mut data = Vec::new();
    for (_, key) in &canonical {
        let mut value = ctx.core.zero();
        for (k, v) in &deps {
            if ctx.host.eq(key, k)? {
                value = ctx.sympify_expr(v)?;
                break;
            }
        }
        data.push(value);
    }
    Ok(bela_core::matrix_data::Matrix::new(
        data.len(),
        usize::from(!data.is_empty()),
        data,
    ))
}
fn dim_vector(
    ctx: &Ctx<'_>,
    system: &Value,
    dimension: &Value,
) -> Result<bela_core::matrix_data::Matrix> {
    let custom = custom_dependencies(ctx, system);
    let overridden = ctx.host.overrides(system, "dim_can_vector");
    if !custom && !overridden {
        return Ok(bela_core::matrix_node::to_matrix(
            &ctx.core.unit_dimension_vector(
                &ctx.core.unit_import_dimension_system(&ctx.basic(system)?)?,
                &dim(ctx, dimension)?,
            )?,
        )?);
    }
    let vector = |d: &Value| -> Result<bela_core::matrix_data::Matrix> {
        if overridden {
            crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                ctx.core,
                ctx.host,
                "matrix.data",
                &ctx.host
                    .call_method(system, "dim_can_vector", vec![d.clone()], vec![])?,
            )
        } else {
            can_vector(ctx, system, d)
        }
    };
    let mut base = base_dimensions(ctx, system)?
        .into_iter()
        .map(|d| Ok((ctx.host.to_str(&d)?, d)))
        .collect::<Result<Vec<_>>>()?;
    base.sort_by(|a, b| a.0.cmp(&b.0));
    let mut joined = None;
    for (_, d) in base {
        let column = vector(&d)?;
        joined = Some(match joined {
            None => column,
            Some(m) => bela_core::matrix_data::Matrix::row_join(&m, &column)?,
        });
    }
    let matrix = joined
        .ok_or_else(|| Error::Type("reduce() of empty iterable with no initial value".into()))?;
    let inverse = ctx.core.matrix_inv(&matrix)?;
    Ok(ctx
        .core
        .matrix_multiply(&inverse, &vector(dimension)?, None))
}
fn legacy_query(ctx: &Ctx<'_>, system: &Value, dimension: &Value, name: &str) -> Result<Value> {
    let matrix = match name {
        "dim_can_vector" => can_vector(ctx, system, dimension)?,
        "dim_vector" => dim_vector(ctx, system, dimension)?,
        "print_dim_base" => {
            if !custom_dependencies(ctx, system)
                && !ctx.host.overrides(system, "dim_can_vector")
                && !ctx.host.overrides(system, "dim_vector")
            {
                return Ok(Value::Expr(ctx.core.unit_print_dimension_base(
                    &ctx.core.unit_import_dimension_system(&ctx.basic(system)?)?,
                    &dim(ctx, dimension)?,
                )?));
            }
            let vector = if ctx.host.overrides(system, "dim_vector") {
                crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                    ctx.core,
                    ctx.host,
                    "matrix.data",
                    &ctx.host
                        .call_method(system, "dim_vector", vec![dimension.clone()], vec![])?,
                )?
            } else {
                dim_vector(ctx, system, dimension)?
            };
            let mut result = ctx.core.one();
            for (d, power) in base_dimensions(ctx, system)?.iter().zip(vector.data.iter()) {
                let e = ctx.basic(d)?;
                // Display-symbol metadata is intentionally absent from
                // Basic.args but retained by the actual unit node.
                let bela_core::Node::Compound(_, args) = e.node() else {
                    return Err(Error::Type("expected a dimension".into()).into());
                };
                let symbol = if let Some(symbol) = args.get(1)
                    && matches!(symbol.node(), bela_core::Node::Symbol(_))
                {
                    symbol
                } else {
                    &args[0]
                };
                result = ctx.core.mul([result, ctx.core.pow(symbol, power)?])?;
            }
            return Ok(Value::Expr(result));
        }
        _ => unreachable!(),
    };
    Ok(crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot("matrix.storage-read", matrix),
        &[Value::str("MutableDense")],
    ))
}
fn query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let name = a.op.name.rsplit('.').next().unwrap();
    if name == "has_integer_powers" {
        let deps = dependencies(ctx, &a.value(1), &this, false)?;
        for (_, v) in mapping(ctx, &deps)? {
            let flag = match &v {
                Value::Expr(e) => matches!(e.as_number(), Some(Number::Integer(_))),
                Value::Int(_) => {
                    return Err(Error::Attribute(
                        "'int' object has no attribute 'is_Integer'".into(),
                    )
                    .into());
                }
                _ => ctx.truthy(&ctx.host.get_attr(&v, "is_Integer")?)?,
            };
            if !flag {
                return Ok(Value::Bool(false));
            }
        }
        return Ok(Value::Bool(true));
    }
    if matches!(
        name,
        "get_dimensional_dependencies" | "_get_dimensional_dependencies_for_name"
    ) {
        let mark = name == "get_dimensional_dependencies" && a.truthy(ctx, 2)?;
        return own_dependencies(
            ctx,
            &this,
            &a.value(1),
            mark,
            name == "_get_dimensional_dependencies_for_name",
        );
    }

    if name == "equivalent_dims" {
        return Ok(Value::Bool(equal(
            ctx,
            &dependencies(ctx, &this, &a.value(1), false)?,
            &dependencies(ctx, &this, &a.value(2), false)?,
        )?));
    }
    if name == "is_dimensionless" {
        let d = a.value(1);
        let name = if let Value::Expr(e) = &d {
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_physics::units::head::DIMENSION, _)
            ) {
                Value::Expr(e.args()[0].clone())
            } else if matches!(e.node(), bela_core::Node::Symbol(_)) {
                Value::str(&ctx.host.to_str(&d)?)
            } else {
                ctx.host.get_attr(&d, "name")?
            }
        } else {
            ctx.host.get_attr(&d, "name")?
        };
        if ctx.host.eq(&name, &Value::int(1))? {
            return Ok(Value::Bool(true));
        }
        return Ok(Value::Bool(equal(
            ctx,
            &dependencies(ctx, &this, &d, false)?,
            &Value::Dict(vec![]),
        )?));
    }
    legacy_query(ctx, &this, &a.value(1), name)
}

pub static DIM_NEW: Op = Op::function(
    "_dimension_new",
    "sympy_bela._runtime._dimension_new",
    &[pos("name", Ty::Any), opt("symbol", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let symbol = if a.value(1).is_none() {
            None
        } else {
            Some(dim(ctx, &a.value(1))?)
        };
        Ok(Value::Expr(ctx.core.unit_dimension(
            &dim(ctx, &a.value(0))?,
            symbol.as_ref(),
        )?))
    },
);
pub static SYSTEM_NEW: Op = Op::function(
    "_dimension_system_new",
    "sympy_bela._runtime._dimension_system_new",
    &[
        pos("base", Ty::Any),
        pos("derived", Ty::Any),
        pos("dependencies", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let dims = |v: &Value| {
            crate::context::readers::list(ctx, v)?
                .iter()
                .map(|v| dim(ctx, v))
                .collect::<Result<Vec<_>>>()
        };
        let rules = mapping(ctx, &a.value(2))?
            .iter()
            .map(|(k, v)| {
                Ok((
                    dim(ctx, k)?,
                    mapping(ctx, v)?
                        .iter()
                        .map(|(k, v)| Ok((dim(ctx, k)?, ctx.core.import(&ctx.sympify_expr(v)?)?)))
                        .collect::<Result<_>>()?,
                ))
            })
            .collect::<Result<DimensionRules>>()?;
        let node = ctx
            .core
            .unit_dimension_system(dims(&a.value(0))?, dims(&a.value(1))?, rules)?;
        Ok(Value::Shared(
            crate::record::new(
                "DimensionSystem",
                vec![
                    ("_node".into(), Value::Expr(node)),
                    ("_quantity_dimension_map".into(), Value::Dict(vec![])),
                    ("_quantity_scale_factors".into(), Value::Dict(vec![])),
                ],
            )?
            .object(),
        ))
    },
);
macro_rules! query {
    ($($id:ident,$name:literal,$parameter:literal;)+) => {$ (
        pub static $id: Op = Op::method(concat!("DimensionSystem.",$name),
            concat!("sympy.physics.units.dimensions.DimensionSystem.",$name),"DimensionSystem",
            &[pos("self",Ty::Any),pos($parameter,Ty::Any)],Ty::Any,query).borrow_objects();
    )+};
}
query! {
    DIM_CAN_VECTOR,"dim_can_vector","dim";
    DIM_VECTOR,"dim_vector","dim";
    PRINT_DIM_BASE,"print_dim_base","dim";
    IS_DIMENSIONLESS,"is_dimensionless","dimension";
}
pub static HAS_INTEGER_POWERS: Op = Op::method(
    "Dimension.has_integer_powers",
    "sympy.physics.units.dimensions.Dimension.has_integer_powers",
    "Dimension",
    &[pos("self", Ty::Any), pos("dim_sys", Ty::Any)],
    Ty::Any,
    query,
)
.borrow_objects();
pub static GET_DEPENDENCIES: Op = Op::method(
    "DimensionSystem.get_dimensional_dependencies",
    "sympy.physics.units.dimensions.DimensionSystem.get_dimensional_dependencies",
    "DimensionSystem",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("mark_dimensionless", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    query,
)
.borrow_objects();
pub static EQUIVALENT_DIMS: Op = Op::method(
    "DimensionSystem.equivalent_dims",
    "sympy.physics.units.dimensions.DimensionSystem.equivalent_dims",
    "DimensionSystem",
    &[
        pos("self", Ty::Any),
        pos("dim1", Ty::Any),
        pos("dim2", Ty::Any),
    ],
    Ty::Any,
    query,
)
.borrow_objects();

pub static GET_DEPENDENCIES_FOR_NAME: Op = Op::method(
    "DimensionSystem._get_dimensional_dependencies_for_name",
    "sympy.physics.units.dimensions.DimensionSystem._get_dimensional_dependencies_for_name",
    "DimensionSystem",
    &[pos("self", Ty::Any), pos("dimension", Ty::Any)],
    Ty::Any,
    query,
)
.borrow_objects();

fn system_field(ctx: &Ctx<'_>, system: &Value, name: &str) -> Result<Value> {
    if let Value::Shared(owner) = system
        && owner.kind() == "DimensionSystem"
        && let Some(state) = owner.typed::<crate::record::Record>()
    {
        if name.starts_with("_quantity_") {
            return crate::record::get(&state, name);
        }
        let node = ctx.basic(system)?;
        return Ok(match name {
            "base_dims" | "derived_dims" => Value::Tuple(
                node.args()[usize::from(name == "derived_dims")]
                    .args()
                    .iter()
                    .cloned()
                    .map(Value::Expr)
                    .collect(),
            ),
            "dimensional_dependencies" => {
                fn dict(node: &Expr) -> Value {
                    Value::Dict(bela_tensor::array::expr::dict_ordered_pairs(node).iter().map(|pair| {
                        let args = pair.args();
                        let value = if matches!(args[1].node(), Node::Opaque(class, _) if class.name() == "Dict") { dict(&args[1]) } else { Value::Expr(args[1].clone()) };
                        (Value::Expr(args[0].clone()), value)
                    }).collect())
                }
                dict(&node.args()[2])
            }
            _ => unreachable!(),
        });
    }
    ctx.host.borrow_attr(system, name)
}
fn map_entries(ctx: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    if let Value::Shared(owner) = value
        && let Some(state) = owner.typed::<crate::physics_data::Container>()
    {
        return map_entries(ctx, &crate::physics_data::read(&state)?);
    }
    if let Some(Items::Mapping(entries)) = ctx.items(value)? {
        return Ok(entries);
    }
    crate::context::readers::list(ctx, value)?
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let values = crate::context::readers::list(ctx, row)?;
            if values.len() != 2 {
                return Err(Error::InvalidArgument(format!(
                    "dictionary update sequence element #{index} has length {}; 2 is required",
                    values.len()
                ))
                .into());
            }
            Ok((values[0].clone(), values[1].clone()))
        })
        .collect()
}
fn merge_entries(
    ctx: &Ctx<'_>,
    target: &mut Vec<(Value, Value)>,
    incoming: Vec<(Value, Value)>,
) -> Result<()> {
    for (key, value) in incoming {
        let mut found = None;
        for (index, (old, _)) in target.iter().enumerate() {
            let equal = if !ctx.host.runtime_mapping_keys()
                && let (Value::Expr(a), Value::Expr(b)) = (old, &key)
            {
                ctx.core.import(a)? == ctx.core.import(b)?
            } else {
                ctx.host.same_object(old, &key) || ctx.host.eq(old, &key)?
            };
            if equal {
                found = Some(index);
                break;
            }
        }
        if let Some(index) = found {
            target[index].1 = value;
        } else {
            target.push((key, value));
        }
    }
    Ok(())
}
fn build_system(ctx: &Ctx<'_>, values: &[Value]) -> Result<Value> {
    let args = crate::bind(&SYSTEM_NEW, values.to_vec(), Vec::<(&str, Value)>::new())?;
    SYSTEM_NEW.run(ctx, &args)
}
fn extend_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut deps = map_entries(ctx, &system_field(ctx, &this, "dimensional_dependencies")?)?;
    if ctx.host.truthy(&a.value(3))? {
        merge_entries(ctx, &mut deps, map_entries(ctx, &a.value(3))?)?;
    }
    let mut dimensions = Vec::new();
    for (field, index) in [("base_dims", 1), ("derived_dims", 2)] {
        let mut values = crate::context::readers::list(ctx, &system_field(ctx, &this, field)?)?;
        values.extend(crate::context::readers::list(ctx, &a.value(index))?);
        dimensions.push(Value::Tuple(values));
    }
    dimensions.push(Value::Dict(deps));
    let class = ctx.host.module_value(
        "sympy.physics.units.dimensions",
        "DimensionSystem",
        Value::Class("DimensionSystem".into()),
    )?;
    let result = ctx.host.construct_dimension_system(
        ctx,
        &class,
        "DimensionSystem",
        &dimensions,
        build_system,
    )?;
    for name in ["_quantity_dimension_map", "_quantity_scale_factors"] {
        let target = system_field(ctx, &result, name)?;
        if let Value::Shared(owner) = &target
            && let Some(state) = owner.typed::<crate::physics_data::Container>()
        {
            let source = system_field(ctx, &this, name)?;
            let mut entries = map_entries(ctx, &target)?;
            merge_entries(ctx, &mut entries, map_entries(ctx, &source)?)?;
            crate::physics_data::write(&state, Value::Dict(entries))?;
        } else {
            // Bind update before reading its argument, as in the source.
            let update = ctx.host.get_method(&target, "update")?;
            let source = system_field(ctx, &this, name)?;
            ctx.host.call_kw(&update, vec![source], vec![])?;
        }
    }
    Ok(result)
}
pub static EXTEND: Op = Op::method(
    "DimensionSystem.extend",
    "sympy.physics.units.dimensions.DimensionSystem.extend",
    "DimensionSystem",
    &[
        pos("self", Ty::Any),
        pos("new_base_dims", Ty::Any),
        opt("new_derived_dims", Ty::Any, Lit::EmptyTuple),
        opt("new_dim_deps", Ty::Any, Lit::None),
    ],
    Ty::Any,
    extend_system,
)
.borrow_objects();
