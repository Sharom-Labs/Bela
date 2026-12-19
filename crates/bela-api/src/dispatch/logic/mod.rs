//! `sympy.logic` by name: the Boolean classes (`And`, `Or`, `Not`, `Xor`,
//! `Nand`, `Nor`, `Xnor`, `Implies`, `Equivalent`, `ITE`, `Exclusive`),
//! the relational classes by their long names (`Equality`, ...,
//! `GreaterThan`), and the normal forms (`to_cnf`, `to_dnf`, `to_nnf`,
//! `simplify_logic`, the `is_*` tests, the distributions,
//! `conjuncts`/`disjuncts`).
//!
//! A Python `bool` result is `true` or `false`; a Python `frozenset` is a
//! `FiniteSet`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Kwargs;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// The names of this module, sorted.
pub(crate) const NAMES: &[&str] = &[
    "And",
    "Eq",
    "Equality",
    "Equivalent",
    "Exclusive",
    "Ge",
    "GreaterThan",
    "Gt",
    "ITE",
    "Implies",
    "Le",
    "LessThan",
    "Lt",
    "Nand",
    "Ne",
    "Nor",
    "Not",
    "Or",
    "StrictGreaterThan",
    "StrictLessThan",
    "Unequality",
    "Xnor",
    "Xor",
];

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    let name = match name {
        "Eq" => "Equality",
        "Ne" => "Unequality",
        "Lt" => "StrictLessThan",
        "Le" => "LessThan",
        "Gt" => "StrictGreaterThan",
        "Ge" => "GreaterThan",
        name => name,
    };
    Ok(Some(match name {
        "And" | "Or" | "Xor" | "Equivalent" | "Not" | "Implies" | "ITE" | "Nand" | "Nor"
        | "Xnor" | "Equality" | "Unequality" | "StrictLessThan" | "LessThan"
        | "StrictGreaterThan" | "GreaterThan" => class_new(c, name, args, kw)?,
        "Exclusive" => {
            // `And(*[Not(And(a, b)) for a, b in combinations(args, 2)])`.
            let _ = kw.opt_expr("evaluate");
            let mut terms = vec![];
            for (i, a) in args.iter().enumerate() {
                for b in &args[i + 1..] {
                    terms.push(c.not(&c.and_or(true, vec![a.clone(), b.clone()])?)?);
                }
            }
            c.and_or(true, terms)?
        }
        _ => return Ok(None),
    }))
}

/// `cls(*args, evaluate=True)` of a Boolean or relational class: `And`,
/// `Or`, `Xor` and `Equivalent` always evaluate (SymPy's constructors
/// ignore `evaluate=False`).
fn class_new(c: &Context, name: &str, args: &[Expr], kw: &mut Kwargs<'_>) -> Result<Expr> {
    let evaluate = kw.bool("evaluate", true)?;
    let always = matches!(name, "And" | "Or" | "Xor" | "Equivalent");
    match name {
        "Implies" if args.len() != 2 => {
            let shown = crate::display::to_str(&c.tuple(args)?);
            return Err(Error::InvalidArgument(format!(
                "{} operand(s) used for an Implies (pairs are required): {shown}",
                args.len()
            )));
        }
        "ITE" if args.len() != 3 => {
            return Err(Error::InvalidArgument("expecting exactly 3 args".into()));
        }
        _ => {}
    }
    c.logic_new(name, args.to_vec(), always || evaluate)
}


pub(crate) mod sat;
