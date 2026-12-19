//! Expression-level adapters for SAT models and ODE solution checks.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use crate::{Kwargs, arity, is_tuple, items};
#[allow(unused_imports)]
use bela_logic::prelude::*;
use bela_solvers::ode_contract::CheckOut;
use bela_solvers::ode_contract::service;

pub(crate) const NAMES: &[&str] = &["checkodesol", "satisfiable"];

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    Ok(Some(match name {
        "satisfiable" => {
            arity(name, args, 1, 5)?;
            let positional = ["algorithm", "all_models", "minimal", "use_lra_theory"];
            let extra: Vec<_> = positional
                .into_iter()
                .zip(args[1..].iter().cloned())
                .collect();
            let mut pos = Kwargs::new(name, &extra);
            let algorithm = if args.len() > 1 {
                pos.string("algorithm", "dpll2")?
            } else {
                kw.string("algorithm", "dpll2")?
            };
            let all = if args.len() > 2 {
                pos.bool("all_models", false)?
            } else {
                kw.bool("all_models", false)?
            };
            let _minimal = if args.len() > 3 {
                pos.bool("minimal", false)?
            } else {
                kw.bool("minimal", false)?
            };
            let lra = if args.len() > 4 {
                pos.bool("use_lra_theory", false)?
            } else {
                kw.bool("use_lra_theory", false)?
            };
            if lra && algorithm != "dpll2" {
                return Err(Error::InvalidArgument(format!(
                    "Currently only dpll2 can handle using lra theory. {algorithm} is not handled."
                )));
            }
            match algorithm.as_str() {
                "dpll" => model(c, c.dpll_satisfiable(&args[0])?)?,
                "dpll2" | "minisat22" | "z3" => {
                    let mut stream = crate::inference_sat::Models::legacy(c, &args[0], lra, all)?;
                    let mut models = Vec::new();
                    while let Some(pairs) = stream.next_model() {
                        models.push(model(c, pairs)?);
                        if !all {
                            break;
                        }
                    }
                    if all {
                        c.tuple(&models)?
                    } else {
                        models.remove(0)
                    }
                }
                _ => {
                    return Err(Error::Unsupported(format!(
                        "satisfiable: algorithm {algorithm} is not available"
                    )));
                }
            }
        }
        "checkodesol" => {
            arity(name, args, 2, 5)?;
            for (i, key) in [(2, "func"), (3, "order"), (4, "solve_for_func")] {
                if args.len() > i && kw.unread().contains(&key) {
                    return Err(Error::Type(format!(
                        "checkodesol() got multiple values for argument '{key}'"
                    )));
                }
            }
            let fkw = kw.opt_expr("func");
            let func = match args.get(2).or(fkw.as_ref()) {
                Some(f) => f.clone(),
                None => (service()?.infer_function)(c, &args[0], &items(&args[1]))?,
            };
            let okw = kw.opt_expr("order");
            let order = args
                .get(3)
                .or(okw.as_ref())
                .filter(|o| {
                    !matches!(o.node(), crate::Node::Symbol(_))
                        || crate::display::to_str(o) != "auto"
                })
                .map(|o| {
                    crate::integer_value(o)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| Error::Type("order must be a nonnegative integer".into()))
                })
                .transpose()?;
            let solve = if let Some(v) = args.get(4) {
                let pairs = [("value", v.clone())];
                Kwargs::new(name, &pairs).bool("value", true)?
            } else {
                kw.bool("solve_for_func", true)?
            };
            let check = |s: &Expr| {
                check_out(
                    c,
                    (service()?.check_one)(c, &args[0], s, &func, order, solve)?,
                )
            };
            if is_tuple(&args[1]) {
                c.tuple(
                    &items(&args[1])
                        .iter()
                        .map(check)
                        .collect::<Result<Vec<_>>>()?,
                )?
            } else {
                check(&args[1])?
            }
        }
        _ => return Ok(None),
    }))
}

fn model(c: &Context, pairs: Option<Vec<(Expr, bool)>>) -> Result<Expr> {
    match pairs {
        None => Ok(c.boolean(false)),
        Some(pairs) if pairs.is_empty() => c.pairs_tuple(vec![(c.boolean(true), c.boolean(true))]),
        Some(pairs) => c.pairs_tuple(pairs.into_iter().map(|(e, b)| (e, c.boolean(b))).collect()),
    }
}

fn check_out(c: &Context, out: CheckOut) -> Result<Expr> {
    match out {
        CheckOut::One(b, e) => c.tuple(&[c.boolean(b), e]),
        CheckOut::IntZero => c.tuple(&[c.boolean(true), c.integer(0)]),
        CheckOut::Many(v) => c.tuple(
            &v.into_iter()
                .map(|o| check_out(c, o))
                .collect::<Result<Vec<_>>>()?,
        ),
    }
}
