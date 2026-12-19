//! Live finite-space compositions over ordinary data protocols and shared math.
use crate::object::{attr, base, dict, init, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_stats::prelude::FrvContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;
const MODULE: &str = "sympy.stats.frv";

/// LOAD_GLOBAL falls back to the runtime's current builtins, not an imported
/// snapshot. The ordinary module-call helper deliberately requires a global.
fn builtin(
    c: &Ctx<'_>,
    name: &'static str,
    args: Vec<Value>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, name, Value::Builtin(name))?;
        c.host.call_kw_preserving(&function, args, vec![])
    } else {
        native(c, args)
    }
}

fn zero(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        attr::get(c, &base::global_value(c, MODULE, "S", Value::None)?, "Zero")
    } else {
        Ok(Value::Expr(c.core.zero()))
    }
}
fn dictionary(c: &Ctx<'_>, values: Vec<(Value, Value)>) -> Result<Value> {
    let state = dict::new(dict::Flavor::Dict);
    for (k, v) in values {
        dict::set_item(c, &state, k, v)?;
    }
    Ok(Value::Shared(state.object()))
}
pub(super) fn construct_density(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    base::call_global(c, MODULE, "FiniteDensity", args, vec![], |c, args| {
        base::construct(
            c,
            &Value::ClassIdentity(super::finite_density_object::FINITE_DENSITY.identity()),
            args,
            vec![],
        )
    })
}

pub static PRODUCTFINITEPSPACE_COMPUTE_DENSITY: Op = Op::method(
    "ProductFinitePSpace.compute_density",
    "sympy.stats.frv.ProductFinitePSpace.compute_density",
    "ProductFinitePSpace",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let canonical = Value::Builtin("FinitePSpace");
        let class = base::global_value(c, MODULE, "FinitePSpace", canonical.clone())?;
        let values = vec![a.value(0), a.value(1)];
        if c.host.same_object(&class, &canonical) {
            let op = &super::stats::queries::FINITEPSPACE_COMPUTE_DENSITY;
            return op.run(c, &crate::bind::<String>(op, values, vec![])?);
        }
        let method = attr::get(c, &class, "compute_density")?;
        c.host.call_kw_preserving(&method, values, vec![])
    },
)
.borrow_objects()
.runtime_class(MODULE, "ProductFinitePSpace");

/// The base method's source loop. Runtime receivers retain live values/domain,
/// replacement helpers, xreplace/prob_of overrides, and the FiniteDensity type.
/// Standalone canonical spaces retain the existing optimized typed kernel.
pub fn finite_density(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !c.host.exports_containers()
        && let Value::Expr(space) = &this
        && matches!(
            bela_stats::class_of(space),
            Some(
                bela_stats::StatsClass::FinitePSpace
                    | bela_stats::StatsClass::SingleFinitePSpace
                    | bela_stats::StatsClass::ProductFinitePSpace
            )
        )
    {
        let expression = c.sympify_expr(&a.value(1))?;
        let items = c.core.finite_pspace_compute_density(space, &expression)?;
        let data = dictionary(
            c,
            items
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        )?;
        return construct_density(c, vec![data]);
    }
    let helper = base::global_value(c, MODULE, "rv_subs", Value::Builtin("rv_subs"))?;
    let values = attr::get(c, &this, "values")?;
    let arguments = vec![a.value(1), values];
    let expression = if !c.host.exports_containers() && matches!(&helper, Value::Builtin("rv_subs"))
    {
        let op = &super::stats::rv_helpers::RV_SUBS;
        op.run(c, &crate::bind::<String>(op, arguments, vec![])?)?
    } else {
        c.host.call_kw_preserving(&helper, arguments, vec![])?
    };
    let density = construct_density(c, vec![])?;
    let domain = attr::get(c, &this, "domain")?;
    let iterator = iter::of(c, &domain)?;
    while let Some(element) = c.host.next_object(&iterator)? {
        let replace = attr::get(c, &expression, "xreplace")?;
        let substitutions = builtin(c, "dict", vec![element.clone()], |c, args| {
            let state = dict::new(dict::Flavor::Dict);
            init::dict_merge(c, &state, &args[0])?;
            Ok(Value::Shared(state.object()))
        })?;
        let value = c
            .host
            .call_kw_preserving(&replace, vec![substitutions], vec![])?;
        let probability = attr::call(c, &this, "prob_of", vec![element])?;
        let old = if c.host.exports_containers() {
            let get = attr::get(c, &density, "get")?;
            c.host
                .call_kw_preserving(&get, vec![value.clone(), zero(c)?], vec![])?
        } else {
            attr::call(c, &density, "get", vec![value.clone(), zero(c)?])?
        };
        let sum = crate::raw_ops::binary(c, Arith::Add, &old, &probability)?;
        slot::set_item(c, &density, value, sum)?;
    }
    Ok(density)
}

pub static FINITEPSPACE_PROB_OF: Op = Op::method(
    "FinitePSpace.prob_of",
    "sympy.stats.frv.FinitePSpace.prob_of",
    "FinitePSpace",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    |c, a| {
        let element =
            base::call_global(c, MODULE, "sympify", vec![a.value(1)], vec![], |c, args| {
                c.sympify(&args[0])
            })?;
        let this = a.value(0);
        let density = if !c.host.exports_containers()
            && let Value::Expr(space) = &this
            && matches!(
                bela_stats::class_of(space),
                Some(
                    bela_stats::StatsClass::FinitePSpace
                        | bela_stats::StatsClass::SingleFinitePSpace
                        | bela_stats::StatsClass::ProductFinitePSpace
                )
            ) {
            dictionary(
                c,
                c.core
                    .finite_space_density(space)?
                    .into_iter()
                    .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                    .collect(),
            )?
        } else {
            attr::get(c, &this, "_density")?
        };
        let keys = attr::call(c, &density, "keys", vec![])?;
        let keys = builtin(c, "list", vec![keys], |c, args| {
            Ok(Value::List(iter::items(c, &args[0])?))
        })?;
        let first = slot::get_item(c, &keys, &Value::int(0))?;
        let class = base::global_value(c, MODULE, "FiniteSet", Value::Class("FiniteSet".into()))?;
        let check = builtin(c, "isinstance", vec![first, class], |c, args| {
            Ok(Value::Bool(c.host.instance_of(&args[0], &args[1])?))
        })?;
        let key = if c.truthy(&check)? {
            element
        } else {
            let tuple = builtin(c, "tuple", vec![element], |c, args| {
                Ok(Value::Tuple(iter::items(c, &args[0])?))
            })?;
            let first = slot::get_item(c, &tuple, &Value::int(0))?;
            slot::get_item(c, &first, &Value::int(1))?
        };
        if c.host.exports_containers() {
            let get = attr::get(c, &density, "get")?;
            c.host.call_kw_preserving(&get, vec![key, zero(c)?], vec![])
        } else {
            attr::call(c, &density, "get", vec![key, zero(c)?])
        }
    },
)
.borrow_objects()
.runtime_class(MODULE, "FinitePSpace");

crate::register_ops! { PRODUCTFINITEPSPACE_COMPUTE_DENSITY, FINITEPSPACE_PROB_OF, }
