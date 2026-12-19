//! Region argument handling and vector-integration dispatch.
use crate::object::base;
use crate::{Ctx, Result, Value};
use super::slim_vc1_geometry::ArgumentCodec;
use super::slim_vc1_vector::{arg, expressions, tuple};
use super::slim_vc1_vector_nodes::none;
use bela_core::{Compound, Error};
use bela_geometry::prelude::RegionsContext as _;
use bela_vector::prelude::*;
use bela_vector::implicit_region::RegionParam;

fn defaults() -> Vec<RegionParam> { vec![RegionParam::Name("t".into()), RegionParam::Name("s".into())] }
fn parameters(c: &Ctx<'_>, value: Option<&Value>, codec: &dyn ArgumentCodec) -> Result<Vec<RegionParam>> {
    let Some(value) = value.filter(|value| !none(c, value)) else { return Ok(defaults()); };
    let one = |value: &Value| -> Result<RegionParam> {
        if let Ok(Some(text)) = codec.strict_text(value) { return Ok(RegionParam::Name(text)); }
        Ok(RegionParam::Symbol(c.convert(value)?))
    };
    if c.host.is_tuple(value)? { c.host.tuple_items(value)?.iter().map(one).collect() }
    else { Ok(vec![one(value)?]) }
}
pub fn regions(c: &Ctx<'_>, name: &str, receiver: &Value, args: &[Value], codec: &dyn ArgumentCodec) -> Result<Option<Value>> {
    let e = || c.convert(receiver);
    let a = |i| c.convert(arg(args, i)?);
    let value = match name {
        "definition" | "variables" => Value::Expr(e()?.args()[0].clone()), "equation" => Value::Expr(e()?.args()[1].clone()),
        "parameters" => tuple(c.core.region_parameters(&e()?)),
        "limits" => Value::Dict(c.core.region_limits(&e()?).into_iter().map(|[parameter, lo, hi]| (Value::Expr(parameter), tuple([lo, hi]))).collect()),
        "dimensions" => Value::int(c.core.region_limits(&e()?).len() as i64),
        "degree" => Value::Expr(c.core.integer(c.core.total_degree(&e()?.args()[1])?)),
        "rational_parametrization" => {
            let params = parameters(c, args.first(), codec)?;
            let point = args.get(1).filter(|value| !none(c, value)).map(|value| expressions(c, value, codec)).transpose()?;
            tuple(c.core.rational_parametrization(&e()?, &params, point.as_deref())?)
        }
        "parametric_region_list" => {
            let region = e()?;
            if bela_vector::class(&region) == Some(Compound::ImplicitRegion) {
                let params = parameters(c, args.first(), codec)?;
                Value::List(vec![Value::Expr(c.core.implicit_region_parametric(&region, &params)?)])
            } else {
                let parameter = match args.first().filter(|value| !none(c, value)) {
                    Some(value) => match codec.strict_text(value)? { Some(text) => bela_geometry::GArg::Str(text), None => bela_geometry::GArg::Expr(c.convert(value)?) },
                    None => bela_geometry::GArg::Str("t".into()),
                };
                let regions = c.core.geometry_region_list(&region, &parameter)?.ok_or_else(|| Error::InvalidArgument("SymPy cannot determine parametric representation of the region.".into()))?;
                Value::List(regions.into_iter().map(Value::Expr).collect())
            }
        }
        "parametric_integral" => Value::Expr(c.core.parametric_integral(&e()?, &a(0)?)?),
        "vector_integrate" => {
            if args.len() == 1 {
                let region = a(0)?;
                let converted = match bela_vector::class(&region) {
                    Some(Compound::ImplicitRegion) => Some(c.core.implicit_region_parametric(&region, &defaults())?),
                    Some(Compound::ParametricRegion) => Some(region), _ => None,
                };
                if let Some(region) = converted { return Ok(Some(Value::Expr(c.core.parametric_integral(&e()?, &region)?))); }
                let parameter = bela_geometry::GArg::Str("t".into());
                if let Some(regions) = c.core.geometry_region_list(&a(0)?, &parameter)? {
                    return Ok(Some(Value::Expr(bela_geometry::regions::vector_integral_sum(c.core, &e()?, &regions)?)));
                }
            }
            let mut all = vec![receiver.clone()]; all.extend(args.iter().cloned());
            let integrate = base::global_value(c, "sympy.integrals", "integrate", Value::Builtin("integrate"))?;
            c.host.call_kw_preserving(&integrate, all, vec![])?
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}
