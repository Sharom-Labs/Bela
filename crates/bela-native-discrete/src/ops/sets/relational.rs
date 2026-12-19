//! Relational views of existing native set expressions.
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::PropsContext as _;
use bela_sets::prelude::RangeContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;
use bela_core::Error;

macro_rules! relational {
    ($id:ident, $class:literal, $home:literal, $parameter:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".as_relational"),
            concat!($home, ".as_relational"),
            $class,
            &[pos("self", Ty::Basic), pos($parameter, Ty::Any)],
            Ty::Any,
            relation,
        )
        .borrow_objects();
    };
}
relational!(
    INTERVAL_AS_RELATIONAL,
    "Interval",
    "sympy.sets.sets.Interval",
    "x"
);
relational!(
    FINITESET_AS_RELATIONAL,
    "FiniteSet",
    "sympy.sets.sets.FiniteSet",
    "symbol"
);
relational!(
    UNION_AS_RELATIONAL,
    "Union",
    "sympy.sets.sets.Union",
    "symbol"
);
relational!(
    INTERSECTION_AS_RELATIONAL,
    "Intersection",
    "sympy.sets.sets.Intersection",
    "symbol"
);
relational!(
    COMPLEMENT_AS_RELATIONAL,
    "Complement",
    "sympy.sets.sets.Complement",
    "symbol"
);
relational!(
    SYMMETRICDIFFERENCE_AS_RELATIONAL,
    "SymmetricDifference",
    "sympy.sets.sets.SymmetricDifference",
    "symbol"
);
relational!(
    INTEGERS_AS_RELATIONAL,
    "Integers",
    "sympy.sets.fancysets.Integers",
    "x"
);
relational!(
    NATURALS_AS_RELATIONAL,
    "Naturals",
    "sympy.sets.fancysets.Naturals",
    "x"
);
relational!(
    RANGE_AS_RELATIONAL,
    "Range",
    "sympy.sets.fancysets.Range",
    "x"
);
relational!(
    CONDITIONSET_AS_RELATIONAL,
    "ConditionSet",
    "sympy.sets.conditionset.ConditionSet",
    "other"
);

pub static EMPTYSET_AS_RELATIONAL: Op = Op::method(
    "EmptySet.as_relational",
    "sympy.sets.sets.EmptySet.as_relational",
    "EmptySet",
    &[pos("self", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    |ctx, _| Ok(Value::Expr(ctx.core.boolean(false))),
);
pub static UNIVERSALSET_AS_RELATIONAL: Op = Op::method(
    "UniversalSet.as_relational",
    "sympy.sets.sets.UniversalSet.as_relational",
    "UniversalSet",
    &[pos("self", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    |ctx, _| Ok(Value::Expr(ctx.core.boolean(true))),
);
pub static PRODUCTSET_AS_RELATIONAL: Op = Op::method(
    "ProductSet.as_relational",
    "sympy.sets.sets.ProductSet.as_relational",
    "ProductSet",
    &[pos("self", Ty::Basic), varargs("symbols", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = a.expr(ctx, 0)?;
        let symbols = a
            .varargs
            .iter()
            .map(|v| ctx.strict_sympify(v))
            .collect::<Result<Vec<_>>>()?;
        // Validate using the existing kernel before dispatching child views.
        ctx.core
            .validate_product_set_relational_symbols(&s, &symbols)?;
        let children = s
            .args()
            .iter()
            .zip(symbols)
            .map(|(set, symbol)| child_relation(ctx, set, &Value::Expr(symbol)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.core.and_or(true, children)?))
    },
)
.borrow_objects();
pub static CONTAINS_AS_SET: Op = Op::method(
    "Contains.as_set",
    "sympy.sets.contains.Contains.as_set",
    "Contains",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| {
        let s = a.expr(ctx, 0)?;
        s.args()
            .get(1)
            .cloned()
            .map(Value::Expr)
            .ok_or_else(|| Error::Index("tuple index out of range".into()).into())
    },
);

fn relation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.expr(ctx, 0)?;
    let raw = a.value(1);
    let raw = ctx.host.primitive_value(&raw)?.unwrap_or(raw);
    Ok(Value::Expr(relation_expr(ctx, &s, &raw)?))
}

fn child_relation(ctx: &Ctx<'_>, s: &bela_core::Expr, raw: &Value) -> Result<bela_core::Expr> {
    let value = Value::Expr(s.clone());
    if matches!(bela_core::set_node::set_kind(s), Some(k) if matches!(k,
        bela_core::Compound::Interval | bela_core::Compound::Reals |
        bela_core::Compound::FiniteSet | bela_core::Compound::Union |
        bela_core::Compound::Intersection | bela_core::Compound::Complement |
        bela_core::Compound::SymmetricDifference | bela_core::Compound::EmptySet |
        bela_core::Compound::UniversalSet | bela_core::Compound::Integers |
        bela_core::Compound::Naturals | bela_core::Compound::Naturals0 |
        bela_core::Compound::Range | bela_core::Compound::ConditionSet
    )) && ctx.host.overrides(&value, "as_relational")
    {
        let result =
            ctx.host
                .call_method_preserving(&value, "as_relational", vec![raw.clone()], vec![])?;
        return ctx.strict_sympify(&result);
    }
    relation_expr(ctx, s, raw)
}

fn relation_expr(ctx: &Ctx<'_>, s: &bela_core::Expr, raw: &Value) -> Result<bela_core::Expr> {
    use bela_core::Compound as K;
    if bela_core::set_node::set_kind(s) == Some(K::ConditionSet) {
        return condition_relation(ctx, s, raw);
    }
    if bela_core::set_node::set_kind(s) == Some(K::Range)
        && matches!(raw, Value::Int(_) | Value::Float(_))
    {
        let x = ctx.sympify_expr(raw)?;
        return Ok(ctx.core.range_as_relational_reflected(s, &x)?);
    }
    if bela_core::set_node::set_kind(s) == Some(K::Range)
        && matches!(raw, Value::Foreign(_))
        && ctx.host.basic_expr(raw)?.is_none()
    {
        return ctx.core.range_as_relational_with(
            s,
            |anchor| {
                let other = Value::Expr(anchor.clone());
                let difference = ctx.host.binary_operator("-", raw, &other)?.ok_or_else(|| {
                    Error::Type(format!(
                        "unsupported operand type(s) for -: '{}' and '{}'",
                        ctx.host.type_name(raw),
                        bela_core::order::class_name(anchor)
                    ))
                })?;
                ctx.sympify_expr(&difference)
            },
            |kind, bound| {
                if kind == K::Equality {
                    return Ok(ctx
                        .core
                        .relational(kind, &relational_symbol(ctx, raw)?, bound)?);
                }
                let operator = match kind {
                    K::StrictLessThan => "<",
                    K::LessThan => "<=",
                    K::StrictGreaterThan => ">",
                    K::GreaterThan => ">=",
                    _ => unreachable!("range variable relation"),
                };
                let result = ctx
                    .host
                    .binary_operator(operator, raw, &Value::Expr(bound.clone()))?
                    .ok_or_else(|| {
                        Error::Type(format!(
                            "'{operator}' not supported between instances of '{}' and '{}'",
                            ctx.host.type_name(raw),
                            bela_core::order::class_name(bound)
                        ))
                    })?;
                ctx.strict_sympify(&result)
            },
        );
    }
    if matches!(
        bela_core::set_node::set_kind(s),
        Some(K::Union | K::Intersection | K::Complement | K::SymmetricDifference)
    ) && let Some(symbol) = ctx.host.basic_expr(raw)?
        && native_children(ctx, s)
    {
        // Keep the engine's adopted punctured-interval canonicalization.
        // No conversion/customization is skipped: symbol is already Basic and
        // every child uses an installed native view.
        return Ok(ctx.core.set_as_relational(s, &symbol)?);
    }
    match (bela_core::set_node::set_kind(s), s.args()) {
        (Some(K::EmptySet), _) => return Ok(ctx.core.boolean(false)),
        (Some(K::UniversalSet), _) => return Ok(ctx.core.boolean(true)),
        (Some(K::FiniteSet), elements) => {
            let mut equalities = Vec::with_capacity(elements.len());
            for element in elements.iter() {
                let symbol = relational_symbol(ctx, raw)?;
                equalities.push(ctx.core.relational(K::Equality, &symbol, element)?);
            }
            return Ok(ctx.core.and_or(false, equalities)?);
        }
        (
            Some(kind @ (K::Union | K::Intersection | K::Complement | K::SymmetricDifference)),
            children,
        ) => {
            let views = children
                .iter()
                .map(|child| child_relation(ctx, child, raw))
                .collect::<Result<Vec<_>>>()?;
            return Ok(match kind {
                K::Union => ctx.core.and_or(false, views)?,
                K::Intersection => ctx.core.and_or(true, views)?,
                K::Complement => ctx
                    .core
                    .and_or(true, vec![views[0].clone(), ctx.core.not(&views[1])?])?,
                _ => ctx.core.xor(views)?,
            });
        }
        _ => {}
    }
    let x = match bela_core::set_node::set_kind(s) {
        Some(K::Interval | K::Reals) => {
            let normalized = match raw {
                Value::None => Value::None,
                Value::List(values) => Value::List(
                    values
                        .iter()
                        .map(|v| {
                            if v.is_none() {
                                Ok(Value::None)
                            } else {
                                ctx.sympify(v)
                            }
                        })
                        .collect::<Result<Vec<_>>>()?,
                ),
                _ => ctx.sympify(raw)?,
            };
            if matches!(normalized, Value::None | Value::List(_) | Value::Dict(_)) {
                let op = if s
                    .args()
                    .get(3)
                    .is_some_and(|v| v == &ctx.core.boolean(true))
                {
                    "<"
                } else {
                    "<="
                };
                let end = s
                    .args()
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| ctx.core.special(bela_core::Special::Infinity));
                return Err(Error::Type(format!(
                    "'{op}' not supported between instances of '{}' and '{}'",
                    ctx.host.type_name(&normalized),
                    bela_core::order::class_name(&end),
                ))
                .into());
            }
            ctx.basic(&normalized)?
        }
        Some(K::Integers | K::Naturals | K::Naturals0)
            if matches!(raw, Value::None | Value::List(_)) =>
        {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_Number'",
                ctx.host.type_name(raw)
            ))
            .into());
        }
        Some(K::Range) if matches!(raw, Value::None | Value::Str(_) | Value::List(_)) => {
            let start = &s.args()[0];
            let anchor = if matches!(
                start.node(),
                bela_core::Node::Special(
                    bela_core::Special::Infinity | bela_core::Special::NegativeInfinity
                )
            ) {
                ctx.core.range_reversed(s)?.args()[0].clone()
            } else {
                start.clone()
            };
            return Err(Error::Type(format!(
                "unsupported operand type(s) for -: '{}' and '{}'",
                ctx.host.type_name(raw),
                bela_core::order::class_name(&anchor)
            ))
            .into());
        }
        Some(K::Range) if matches!(raw, Value::Bool(_)) => {
            let size = ctx.core.range_size(s)?;
            if size == ctx.core.integer(0) || size == ctx.core.integer(1) {
                return Ok(ctx.core.boolean(false));
            }
            let inf = ctx.core.set_inf(s).unwrap_or_else(|_| s.args()[0].clone());
            let op = if matches!(
                inf.node(),
                bela_core::Node::Special(
                    bela_core::Special::Infinity | bela_core::Special::NegativeInfinity
                )
            ) {
                ">"
            } else {
                ">="
            };
            return Err(Error::Type(format!(
                "'{op}' not supported between instances of 'bool' and '{}'",
                bela_core::order::class_name(&inf)
            ))
            .into());
        }
        _ => relational_symbol(ctx, raw)?,
    };
    Ok(ctx.core.set_as_relational(s, &x)?)
}

fn condition_relation(
    ctx: &Ctx<'_>,
    s: &bela_core::Expr,
    raw: &Value,
) -> Result<bela_core::Expr> {
    use bela_core::{Compound, Node};
    let parts = s.args();
    let arguments = if matches!(parts[0].node(), Node::Compound(Compound::Tuple, _)) {
        let items = match raw {
            Value::Tuple(items) | Value::List(items) => Some(items.clone()),
            Value::Str(text) => Some(text.chars().map(|ch| Value::str(&ch.to_string())).collect()),
            _ => ctx.host.iter_items(raw, false)?,
        };
        items.ok_or_else(|| {
            let lambda = ctx.core.lambda_new(&parts[0], &parts[1]);
            Error::Type(format!(
                "{} argument after * must be an iterable, not {}",
                lambda.map_or_else(|_| "Lambda".into(), |e| e.to_string()),
                ctx.host.type_name(raw)
            ))
        })?
    } else {
        vec![raw.clone()]
    };
    ctx.core
        .condition_set_relational_check(s, arguments.len())?;
    let converted = arguments
        .iter()
        .map(|arg| {
            let literal = ctx
                .host
                .primitive_value(arg)?
                .unwrap_or_else(|| arg.clone());
            if literal.is_none() || matches!(literal, Value::List(_)) {
                return relational_symbol(ctx, &literal);
            }
            ctx.sympify_expr(arg)
        })
        .collect::<Result<Vec<_>>>()?;
    let condition = ctx.core.condition_set_relational_apply(s, &converted)?;
    let base = Value::Expr(parts[2].clone());
    let membership = if ctx.host.overrides(&base, "contains") {
        ctx.host
            .call_method_preserving(&base, "contains", vec![raw.clone()], vec![])?
    } else {
        let arguments = crate::bind::bind(
            &super::SET_CONTAINS,
            vec![base, raw.clone()],
            std::iter::empty::<(String, Value)>(),
        )?;
        super::SET_CONTAINS.run(ctx, &arguments)?
    };
    Ok(ctx
        .core
        .and_or(true, vec![condition, ctx.strict_sympify(&membership)?])?)
}

fn native_children(ctx: &Ctx<'_>, s: &bela_core::Expr) -> bool {
    s.args()
        .iter()
        .filter(|child| bela_core::set_node::is_set(child))
        .all(|child| {
            !ctx.host
                .overrides(&Value::Expr(child.clone()), "as_relational")
                && native_children(ctx, child)
        })
}

fn relational_symbol(ctx: &Ctx<'_>, value: &Value) -> Result<bela_core::Expr> {
    if value.is_none() {
        return Err(crate::NativeError::Sympify {
            value: Value::None,
            message: "SympifyError: None".into(),
        });
    }
    ctx.strict_sympify(value)
}
