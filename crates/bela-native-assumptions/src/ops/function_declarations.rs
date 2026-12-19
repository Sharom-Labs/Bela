//! Shared bindings for native abstract function declarations.
use bela_assumptions_typed::{
    Convexity, FunctionDeclaration, FunctionFacts, Monotonicity, Regularity, RegularityBound,
    RegularityLevel, Symmetry, declaration_conditions,
};
use bela_core::raw::FunctionRef;
use bela_core::{Compound, Error, Expr, Node, Number};

use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Ctx, Result, Value};

fn type_error(message: &str) -> Error {
    Error::Type(message.into())
}

fn optional_expr(c: &Ctx<'_>, value: Value, name: &str) -> Result<Option<Expr>> {
    Ok(Some(match value {
        Value::None => return Ok(None),
        Value::Expr(e) => e,
        Value::Int(n) => c.core.integer(n),
        Value::Float(x) => c.core.float(x),
        Value::Payload(_) if value.to_expr().is_some() => c.convert(&value)?,
        _ => return Err(type_error(&format!("{name} must be a native expression")).into()),
    }))
}

fn optional_bool(value: Value, name: &str) -> Result<Option<bool>> {
    Ok(match value {
        Value::None => None,
        Value::Bool(b) => Some(b),
        _ => return Err(type_error(&format!("{name} must be a bool")).into()),
    })
}

fn optional_choice<T>(
    c: &Ctx<'_>,
    value: Value,
    parse: impl FnOnce(&str) -> bela_core::Result<T>,
) -> Result<Option<T>> {
    if matches!(value, Value::None) {
        return Ok(None);
    }
    let text = c
        .string_value(&value)
        .ok_or_else(|| type_error("expected a fact name"))?;
    Ok(Some(parse(&text)?))
}

fn regularity(c: &Ctx<'_>, value: Value) -> Result<Regularity> {
    let bounds = match value {
        Value::Tuple(values) | Value::List(values) => values,
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            e.args().iter().cloned().map(Value::Expr).collect()
        }
        value => vec![value],
    };
    let parse = |value| -> Result<RegularityBound> {
        if let Some(name) = c.string_value(&value) {
            return Ok(RegularityBound::Level(RegularityLevel::parse(&name)?));
        }
        let order = match value {
            Value::Int(n) => n,
            Value::Expr(e) => match e.as_number() {
                Some(Number::Integer(n)) => n.clone(),
                _ => {
                    return Err(
                        type_error("regularity requires a level name or an integer order").into(),
                    );
                }
            },
            _ => {
                return Err(
                    type_error("regularity requires a level name or an integer order").into(),
                );
            }
        };
        Ok(RegularityBound::ContinuousOrder(order))
    };
    let bounds = bounds.into_iter().map(parse).collect::<Result<Vec<_>>>()?;
    Ok(Regularity::new(bounds)?)
}

pub static FUNCTION: Op = Op::function(
    "native.Function",
    "sympy_bela.ext.native.Function",
    &[
        pos("name", Ty::Str),
        kwonly("domain", Ty::Any, Lit::None),
        kwonly("codomain", Ty::Any, Lit::None),
        kwonly("regularity", Ty::Any, Lit::Str("smooth")),
        kwonly("symmetry", Ty::Any, Lit::None),
        kwonly("period", Ty::Any, Lit::None),
        kwonly("antiperiod", Ty::Any, Lit::None),
        kwonly("monotonicity", Ty::Any, Lit::None),
        kwonly("convexity", Ty::Any, Lit::None),
        kwonly("injective", Ty::Any, Lit::None),
        kwonly("support", Ty::Any, Lit::None),
        kwonly("bounded", Ty::Any, Lit::None),
        kwonly("conjugate_symmetric", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let name = c
            .string_value(&a.value(0))
            .ok_or_else(|| type_error("name must be a string"))?;
        let domain = optional_expr(c, a.value(1), "domain")?
            .unwrap_or_else(|| c.core.set_singleton(Compound::Reals));
        let codomain = optional_expr(c, a.value(2), "codomain")?
            .unwrap_or_else(|| c.core.set_singleton(Compound::Complexes));
        let regularity = regularity(c, a.value(3))?;
        let facts = FunctionFacts {
            symmetry: optional_choice(c, a.value(4), Symmetry::parse)?,
            period: optional_expr(c, a.value(5), "period")?,
            antiperiod: optional_expr(c, a.value(6), "antiperiod")?,
            monotonicity: optional_choice(c, a.value(7), Monotonicity::parse)?,
            convexity: optional_choice(c, a.value(8), Convexity::parse)?,
            injective: optional_bool(a.value(9), "injective")?,
            support: optional_expr(c, a.value(10), "support")?,
            bounded: optional_bool(a.value(11), "bounded")?,
            conjugate_symmetric: optional_bool(a.value(12), "conjugate_symmetric")?,
        };
        let head =
            FunctionDeclaration::declare(c.core, &name, domain, codomain, regularity, facts)?;
        Ok(Value::Function(FunctionRef::Head(head)))
    },
);

pub static DECLARATION: Op = Op::function(
    "function_declaration",
    "sympy_bela.ext.native.function_declaration",
    &[pos("function", Ty::Any)],
    Ty::Any,
    |c, a| {
        let Some(FunctionRef::Head(head)) = c.host.function_reference(&a.value(0))? else {
            return Err(type_error("expected a native Function declaration").into());
        };
        let d = FunctionDeclaration::of(&head)
            .ok_or_else(|| type_error("expected a native Function declaration"))?;
        let expr = |v: Option<&Expr>| -> Result<Value> {
            Ok(match v {
                Some(e) => Value::Expr(c.core.import(e)?),
                None => Value::None,
            })
        };
        let choice = |name| Option::map_or(name, Value::None, Value::str);
        let boolean = |v: Option<bool>| v.map_or(Value::None, Value::Bool);
        let facts = &d.facts;
        let regularity = &d.regularity;
        Ok(Value::Dict(vec![
            (Value::str("domain"), expr(Some(&d.domain))?),
            (Value::str("codomain"), expr(Some(&d.codomain))?),
            (
                Value::str("regularity"),
                Value::Tuple(
                    regularity
                        .declared()
                        .iter()
                        .map(|bound| match bound {
                            RegularityBound::Level(level) => Value::str(level.name()),
                            RegularityBound::ContinuousOrder(n) => Value::Int(n.clone()),
                        })
                        .collect(),
                ),
            ),
            (
                Value::str("regularity_levels"),
                Value::Tuple(
                    regularity
                        .levels()
                        .map(|level| Value::str(level.name()))
                        .collect(),
                ),
            ),
            (
                Value::str("continuous_order"),
                regularity
                    .continuous_order()
                    .map_or(Value::None, Value::Int),
            ),
            (
                Value::str("symmetry"),
                choice(facts.symmetry.map(Symmetry::name)),
            ),
            (Value::str("period"), expr(facts.period.as_ref())?),
            (Value::str("antiperiod"), expr(facts.antiperiod.as_ref())?),
            (Value::str("induced_period"), expr(d.induced_period())?),
            (
                Value::str("monotonicity"),
                choice(facts.monotonicity.map(Monotonicity::name)),
            ),
            (
                Value::str("convexity"),
                choice(facts.convexity.map(Convexity::name)),
            ),
            (Value::str("injective"), boolean(facts.injective)),
            (Value::str("support"), expr(facts.support.as_ref())?),
            (Value::str("bounded"), boolean(facts.bounded)),
            (
                Value::str("conjugate_symmetric"),
                boolean(facts.conjugate_symmetric),
            ),
        ]))
    },
);

pub static DEFINEDNESS: Op = Op::function(
    "function_definedness",
    "sympy_bela.ext.native.function_definedness",
    &[pos("expression", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        Ok(Value::Tuple(
            declaration_conditions(c.core, &e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);

crate::register_ops! { FUNCTION, DECLARATION, DEFINEDNESS }
