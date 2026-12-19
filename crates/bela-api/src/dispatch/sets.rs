//! `sympy.sets` by name: the set classes (`Interval`, `FiniteSet`,
//! `Union`, `Intersection`, `Complement`, `SymmetricDifference`,
//! `ProductSet`, `Range`, `Contains`, `ConditionSet`, `ImageSet`,
//! `ComplexRegion`, `PowerSet`, `DisjointUnion`, the singleton sets),
//! `imageset` and `Lambda`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ByNameContext as _;
use bela_sets::prelude::FancysetsComplexRegionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::{Kwargs, arity, integer_value};
use bela_core::set_node::is_set;
use bela_sets::set_class;

/// The names of this module, sorted.
pub(crate) const NAMES: &[&str] = &[
    "CartesianComplexRegion",
    "Complement",
    "ComplexRegion",
    "Complexes",
    "ConditionSet",
    "Contains",
    "DisjointUnion",
    "EmptySet",
    "FiniteSet",
    "ImageSet",
    "Integers",
    "Intersection",
    "Interval",
    "Lambda",
    "Naturals",
    "Naturals0",
    "PolarComplexRegion",
    "PowerSet",
    "ProductSet",
    "Range",
    "Rationals",
    "Reals",
    "SymmetricDifference",
    "Union",
    "UniversalSet",
];

fn func_name(e: &Expr) -> String {
    crate::order::class_name(e).to_string()
}

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    let new = |k: Compound, a: Vec<Expr>, evaluate: bool| c.set_new(k, a, evaluate);
    let class = |n: &str| set_class(n).expect("a set class");
    Ok(Some(match name {
        "EmptySet" | "UniversalSet" | "Reals" | "Naturals" | "Naturals0" | "Integers"
        | "Rationals" | "Complexes" => {
            arity(name, args, 0, 0)?;
            c.set_singleton(class(name))
        }
        "Interval" => {
            arity(name, args, 2, 4)?;
            let mut a = args.to_vec();
            for (i, k) in [(2, "left_open"), (3, "right_open")] {
                if a.len() <= i {
                    a.push(kw.opt_expr(k).unwrap_or_else(|| c.boolean(false)));
                }
            }
            new(class(name), a, true)?
        }
        "FiniteSet" | "Union" | "Intersection" => {
            let evaluate = kw.bool("evaluate", true)?;
            new(class(name), args.to_vec(), evaluate)?
        }
        "Complement" | "SymmetricDifference" => {
            arity(name, args, 2, 3)?;
            let evaluate = match args.get(2) {
                Some(e) => {
                    !e.is_zero() && !matches!(e.node(), Node::Special(crate::Special::False))
                }
                None => kw.bool("evaluate", true)?,
            };
            new(class(name), args[..2].to_vec(), evaluate)?
        }
        "ProductSet" => {
            if args.iter().any(|s| !is_set(s)) {
                return Err(Error::Type(
                    "Arguments to ProductSet should be of type Set".into(),
                ));
            }
            new(class(name), args.to_vec(), true)?
        }
        "Range" => range(c, args)?,
        "Contains" => {
            arity(name, args, 2, 3)?;
            if !is_set(&args[1]) {
                return Err(Error::Type(format!(
                    "expecting Set, not {}",
                    func_name(&args[1])
                )));
            }
            let evaluate = match args.get(2) {
                Some(e) => !matches!(e.node(), Node::Special(crate::Special::False)),
                None => kw.bool("evaluate", true)?,
            };
            new(class(name), args[..2].to_vec(), evaluate)?
        }
        "ConditionSet" => {
            arity(name, args, 2, 3)?;
            let base = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| c.set_singleton(Compound::UniversalSet));
            if matches!(args[1].node(), Node::Compound(Compound::FiniteSet, _)) {
                return Err(Error::Unsupported(
                    "a FiniteSet condition (deprecated in SymPy)".into(),
                ));
            }
            new(
                class(name),
                vec![args[0].clone(), args[1].clone(), base],
                true,
            )?
        }
        "ImageSet" => {
            arity(name, args, 1, usize::MAX)?;
            new(class(name), args.to_vec(), true)?
        }
        "DisjointUnion" => new(class(name), args.to_vec(), true)?,
        "PowerSet" => {
            arity(name, args, 1, 2)?;
            let _ = kw.opt_expr("evaluate");
            new(class(name), vec![args[0].clone()], true)?
        }
        "CartesianComplexRegion" | "PolarComplexRegion" => {
            arity(name, args, 1, 1)?;
            c.complex_region(&args[0], name == "PolarComplexRegion")?
        }
        "ComplexRegion" => {
            arity(name, args, 1, 2)?;
            let polar = match args.get(1).cloned().or_else(|| kw.opt_expr("polar")) {
                None => false,
                Some(p) => match p.node() {
                    Node::Special(crate::Special::True) => true,
                    Node::Special(crate::Special::False) => false,
                    _ => {
                        return Err(Error::InvalidArgument(
                            "polar should be either True or False".into(),
                        ));
                    }
                },
            };
            c.complex_region(&args[0], polar)?
        }
        "Lambda" => {
            arity(name, args, 2, 2)?;
            c.lambda_new(&args[0], &args[1]).map_err(|e| match e {
                Error::Type(m) => Error::BadSignature(m),
                e => e,
            })?
        }
        _ => return Ok(None),
    }))
}

/// `Range(stop)`, `Range(start, stop)` or `Range(start, stop, step)`.
fn range(c: &Context, args: &[Expr]) -> Result<Expr> {
    arity("Range", args, 1, 3)?;
    let (start, stop, step) = match args {
        [stop] => (c.zero(), stop.clone(), c.integer(1)),
        [start, stop] => (start.clone(), stop.clone(), c.integer(1)),
        [start, stop, step] => (start.clone(), stop.clone(), step.clone()),
        _ => unreachable!("arity checked"),
    };
    if integer_value(&step) == Some(0) {
        return Err(Error::InvalidArgument("step cannot be 0".into()));
    }
    c.set_new(Compound::Range, vec![start, stop, step], true)
}
