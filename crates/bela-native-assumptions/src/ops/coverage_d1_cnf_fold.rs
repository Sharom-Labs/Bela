//! CNF's variadic source folds: copy once, then invoke each live method.

use crate::object::attr;
use crate::op::{Ty, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

pub static CNF_ALL_AND: Op = Op::method(
    "CNF.all_and",
    "sympy.assumptions.cnf.CNF.all_and",
    "CNF",
    &[pos("cls", Ty::Any), varargs("cnfs", Ty::Any)],
    Ty::Any,
    all_and,
)
.classmethod()
.borrow_objects();

pub static CNF_ALL_OR: Op = Op::method(
    "CNF.all_or",
    "sympy.assumptions.cnf.CNF.all_or",
    "CNF",
    &[pos("cls", Ty::Any), varargs("cnfs", Ty::Any)],
    Ty::Any,
    all_or,
)
.classmethod()
.borrow_objects();

fn fold(c: &Ctx<'_>, a: &Args, method: &str) -> Result<Value> {
    // The source ignores cls and indexes the *cnfs tuple before doing any
    // attribute lookup. In particular, zero operands is not the identity CNF.
    let (first, rest) = a
        .varargs
        .split_first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    let mut result = attr::call(c, first, "copy", vec![])?;
    for operand in rest {
        // Re-read the method on each newly returned object; neither an
        // operand's clauses nor a nominal CNF type is required by the source.
        result = attr::call(c, &result, method, vec![operand.clone()])?;
    }
    Ok(result)
}

fn all_and(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    fold(c, a, "_and")
}

fn all_or(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    fold(c, a, "_or")
}

crate::register_ops! { CNF_ALL_AND, CNF_ALL_OR, }
