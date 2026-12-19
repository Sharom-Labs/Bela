//! Shared native simplification entry, independent of the compatibility flags.
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, posonly};
use crate::value::Value;
use std::time::Duration;
use bela_core::{Error, Expr};
use bela_fullsimplify::packs::{self, CustomMethods, Kind, Strategy};
use bela_native_report as transport;

use super::native_simplify_custom::{Customs, is_custom, names as custom_names};

const PARAMETERS: [crate::op::Param; 7] = [
    posonly("e", Ty::Expr),
    opt("method", Ty::Any, Lit::Str("all")),
    kwonly("method_exclude", Ty::Any, Lit::EmptyTuple),
    kwonly("strategy", Ty::Str, Lit::Str("passes")),
    kwonly("budget", Ty::Any, Lit::None),
    kwonly("method_custom", Ty::Any, Lit::None),
    kwonly("checked", Ty::Truthy, Lit::Bool(false)),
];

pub static SIMPLIFY: Op = Op::function(
    "native.simplify",
    "sympy_bela.Expression.simplify",
    &PARAMETERS,
    Ty::Any,
    |c, a| {
        let (expr, choices, strategy, work_limit, time_limit, mut custom) = arguments(c, a)?;
        let result = match custom.as_mut() {
            // Custom methods may call back into the host.
            Some(custom) => {
                let result =
                    packs::simplify(expr, choices, strategy, work_limit, time_limit, custom);
                if let Some(error) = custom.take_error() {
                    return Err(error);
                }
                result?
            }
            None => c.detached(|| {
                packs::simplify(
                    expr,
                    choices,
                    strategy,
                    work_limit,
                    time_limit,
                    &mut packs::NoCustom,
                )
            })?,
        };
        // Out of budget, this is the best result so far; the report says
        // how much work was done.
        Ok(Value::Expr(result.expression))
    },
)
.positional_overflow_hint("e.simplify([{names}])");

pub static SIMPLIFY_REPORT: Op = Op::function(
    "native.simplify.report",
    "sympy_bela.Expression.simplify.report",
    &[
        PARAMETERS[0],
        PARAMETERS[1],
        PARAMETERS[2],
        PARAMETERS[3],
        PARAMETERS[4],
        kwonly("minimum_evidence", Ty::Str, Lit::None),
        PARAMETERS[5],
        PARAMETERS[6],
    ],
    Ty::Any,
    |c, a| {
        let (expr, choices, strategy, work_limit, time_limit, mut custom) = arguments(c, a)?;
        let minimum = transport::minimum(c, &a.value(5))?;
        let name = |kind, method: &str| public_method(SIMPLIFY_METHODS, kind, Some(method));
        let report = match custom.as_mut() {
            Some(custom) => {
                let report = packs::simplify_report(
                    expr,
                    choices,
                    name,
                    strategy,
                    work_limit,
                    time_limit,
                    minimum.is_some(),
                    custom,
                );
                if let Some(error) = custom.take_error() {
                    return Err(error);
                }
                report?
            }
            None => c.detached(|| {
                packs::simplify_report(
                    expr,
                    choices,
                    name,
                    strategy,
                    work_limit,
                    time_limit,
                    minimum.is_some(),
                    &mut packs::NoCustom,
                )
            })?,
        };
        transport::finish(c, "simplify", report, minimum)
    },
)
.positional_overflow_hint("e.simplify.report([{names}])");
crate::register_ops! { SIMPLIFY, SIMPLIFY_REPORT }

type Arguments<'a, 'h> = (
    Expr,
    Vec<packs::Pack>,
    Strategy,
    Option<u64>,
    Option<Duration>,
    Option<Customs<'a, 'h>>,
);

/// The built-in and custom selections. Without `method_custom` every name
/// is a built-in one. With it, `custom...` names select custom methods (all
/// of them when `method` names none) and `"all"` means the built-in ones.
fn methods<'a, 'h>(
    c: &'a Ctx<'h>,
    a: &Args,
    custom_index: usize,
) -> Result<(Vec<packs::Pack>, Option<Customs<'a, 'h>>)> {
    let custom = a.value(custom_index);
    if matches!(custom, Value::None) {
        let choices = selection(c, "simplify", &a.value(1), &a.value(2), SIMPLIFY_METHODS)?;
        return Ok((choices, None));
    }
    let method = custom_names(c, "method", &a.value(1))?;
    let exclude = custom_names(c, "method_exclude", &a.value(2))?;
    let checked = a.truthy(c, index(a, "checked"))?;
    let customs = Customs::new(c, &custom, &method, &exclude, checked)?;
    let builtin = |names: &[String]| {
        Value::List(
            names
                .iter()
                .filter(|n| !is_custom(n))
                .map(|n| Value::str(n))
                .collect(),
        )
    };
    let wanted = builtin(&method);
    let choices = if matches!(&wanted, Value::List(names) if names.is_empty()) {
        Vec::new()
    } else {
        selection_or_none(c, "simplify", &wanted, &builtin(&exclude), SIMPLIFY_METHODS)?
    };
    if choices.is_empty() && customs.count() == 0 {
        return Err(Error::InvalidArgument("no methods left".into()).into());
    }
    Ok((choices, Some(customs)))
}

fn arguments<'a, 'h>(c: &'a Ctx<'h>, a: &Args) -> Result<Arguments<'a, 'h>> {
    let expr = c.sympify_expr(&a.value(0))?;
    let strategy = match c.string(&a.value(3), "strategy")?.as_str() {
        "passes" => Strategy::Passes,
        "search" => Strategy::Search,
        bad => {
            return Err(Error::InvalidArgument(format!(
                "unknown simplify strategy {bad:?}; valid choices: passes, search"
            ))
            .into());
        }
    };
    let (choices, customs) = methods(c, a, index(a, "method_custom"))?;
    let budget = crate::ops::patterns::budget::budget(c, &a.value(index(a, "budget")))?;
    Ok((expr, choices, strategy, budget.work, budget.time, customs))
}

/// The position of parameter `name` of this operation.
fn index(a: &Args, name: &str) -> usize {
    a.op
        .params
        .iter()
        .position(|p| p.name == name)
        .expect("a simplify parameter")
}

/// Public umbrella/leaf spellings in engine execution order. A leaf's
/// right-hand spelling belongs to the engine and is not part of the API.
pub(super) struct Family<K> {
    kind: K,
    name: &'static str,
    leaves: &'static [(&'static str, &'static str)],
}

pub(super) const SIMPLIFY_METHODS: &[Family<Kind>] = &[
    Family {
        kind: Kind::Trig,
        name: "trig",
        leaves: &[("trig.matching", "matching"), ("trig.fu", "fu")],
    },
    Family {
        kind: Kind::Powers,
        name: "powers",
        leaves: &[
            ("powers.combine", "powsimp"),
            ("powers.denest", "powdenest"),
        ],
    },
    Family {
        kind: Kind::Logs,
        name: "logs",
        leaves: &[],
    },
    Family {
        kind: Kind::Radicals,
        name: "radicals",
        leaves: &[
            ("radicals.denest", "sqrtdenest"),
            ("radicals.rationalize", "radsimp"),
        ],
    },
    Family {
        kind: Kind::Rational,
        name: "rational",
        leaves: &[],
    },
    Family {
        kind: Kind::Gamma,
        name: "gamma",
        leaves: &[
            ("gamma.functions", "gammasimp"),
            ("gamma.combinatorial", "combsimp"),
        ],
    },
    Family {
        kind: Kind::Bessel,
        name: "bessel",
        leaves: &[],
    },
    Family {
        kind: Kind::Kronecker,
        name: "kronecker",
        leaves: &[],
    },
    Family {
        kind: Kind::Piecewise,
        name: "piecewise",
        leaves: &[],
    },
    Family {
        kind: Kind::Components,
        name: "components",
        leaves: &[],
    },
    Family {
        kind: Kind::UncommonTrig,
        name: "uncommon_trig",
        leaves: &[],
    },
];

pub(super) const EXPAND_METHODS: &[Family<Option<bela_simplify::native_expand::Kind>>] = {
    use bela_simplify::native_expand::Kind;
    &[
        Family {
            kind: Some(Kind::Products),
            name: "products",
            leaves: &[
                ("products.distribute", "expand_mul"),
                ("products.multinomial", "expand_multinomial"),
            ],
        },
        Family {
            kind: Some(Kind::Log),
            name: "logs",
            leaves: &[],
        },
        Family {
            kind: Some(Kind::Trig),
            name: "trig",
            leaves: &[],
        },
        Family {
            kind: Some(Kind::Powers),
            name: "powers",
            leaves: &[
                ("powers.base", "expand_power_base"),
                ("powers.exponent", "expand_power_exp"),
            ],
        },
        Family {
            kind: Some(Kind::Complex),
            name: "complex",
            leaves: &[],
        },
        Family {
            kind: Some(Kind::Special),
            name: "special",
            leaves: &[
                ("special.functions", "expand_func"),
                ("special.hypergeometric", "hyperexpand"),
            ],
        },
        Family {
            kind: None,
            name: "components",
            leaves: &[],
        },
        Family {
            kind: Some(Kind::UncommonTrig),
            name: "uncommon_trig",
            leaves: &[],
        },
    ]
};

/// Validate every name even when an umbrella subsumes it. Return a
/// canonical sequence so order and duplicates never affect engine work.
pub(super) fn public_method<K: Copy + PartialEq>(
    families: &[Family<K>],
    kind: K,
    method: Option<&str>,
) -> &'static str {
    let family = families
        .iter()
        .find(|family| family.kind == kind)
        .expect("registered method family");
    family
        .leaves
        .iter()
        .find_map(|&(public, kernel)| (Some(kernel) == method).then_some(public))
        .unwrap_or(family.name)
}

/// Expand umbrellas independently before subtracting exclusions. Emit the
/// remaining algorithms in engine order, merging a complete set into its pack.
pub(super) fn selection<K: Copy>(
    c: &Ctx<'_>,
    op: &str,
    method: &Value,
    method_exclude: &Value,
    families: &[Family<K>],
) -> Result<Vec<(K, Option<&'static str>)>> {
    let choices = selection_or_none(c, op, method, method_exclude, families)?;
    if choices.is_empty() {
        return Err(Error::InvalidArgument("no methods left".into()).into());
    }
    Ok(choices)
}

/// [`selection`], allowing nothing to be left.
pub(super) fn selection_or_none<K: Copy>(
    c: &Ctx<'_>,
    op: &str,
    method: &Value,
    method_exclude: &Value,
    families: &[Family<K>],
) -> Result<Vec<(K, Option<&'static str>)>> {
    let included = method_mask(c, op, "method", method, families)?;
    let excluded = method_mask(c, op, "method_exclude", method_exclude, families)?;
    let mut choices = Vec::new();
    for (family, (mut keep, exclude)) in families.iter().zip(included.into_iter().zip(excluded)) {
        for (keep, exclude) in keep.iter_mut().zip(exclude) {
            *keep &= !exclude;
        }
        if keep.iter().all(|&enabled| enabled) {
            choices.push((family.kind, None));
        } else {
            choices.extend(
                family
                    .leaves
                    .iter()
                    .zip(keep)
                    .filter_map(|(&(_, kernel), enabled)| {
                        enabled.then_some((family.kind, Some(kernel)))
                    }),
            );
        }
    }
    Ok(choices)
}

fn method_mask<K>(
    c: &Ctx<'_>,
    op: &str,
    argument: &str,
    value: &Value,
    families: &[Family<K>],
) -> Result<Vec<Vec<bool>>> {
    let mut selected: Vec<_> = families
        .iter()
        .map(|f| vec![false; f.leaves.len().max(1)])
        .collect();
    let mut add = |name: &str| -> Result<()> {
        if name == "all" {
            selected.iter_mut().for_each(|s| s.fill(true));
            return Ok(());
        }
        let (umbrella, leaf) = name
            .split_once('.')
            .map_or((name, None), |(a, b)| (a, Some(b)));
        if let Some(i) = families.iter().position(|f| f.name == umbrella) {
            if leaf.is_some() {
                if let Some(j) = families[i]
                    .leaves
                    .iter()
                    .position(|&(public, _)| public == name)
                {
                    selected[i][j] = true;
                    return Ok(());
                }
            } else {
                selected[i].fill(true);
                return Ok(());
            }
        }
        let mut valid = vec!["all".to_owned()];
        for family in families {
            valid.push(family.name.to_owned());
            valid.extend(family.leaves.iter().map(|(leaf, _)| (*leaf).to_owned()));
        }
        Err(Error::InvalidArgument(format!(
            "unknown {op} {argument} {name:?}; valid choices: {}",
            valid.join(", ")
        ))
        .into())
    };
    if let Some(name) = c.string_value(value) {
        add(&name)?;
    } else {
        let Some(Items::Sequence(items) | Items::Set(items)) = c.items(value)? else {
            return Err(Error::Type(format!(
                "{op} {argument} must be a string or a non-mapping collection of strings"
            ))
            .into());
        };
        if items.is_empty() && argument == "method" {
            return Err(Error::InvalidArgument("empty collection of methods".into()).into());
        }
        for item in items {
            let name = c.string_value(&item).ok_or_else(|| {
                Error::Type(format!(
                    "{op} {argument} collections must contain only strings"
                ))
            })?;
            add(&name)?;
        }
    }
    Ok(selected)
}
