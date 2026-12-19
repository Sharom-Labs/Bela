//! Abstract category queries deliberately left undefined by SymPy 1.14.
//! Neither query observes its receiver or operands, in either adapter.
use crate::bind::Args;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub static CATEGORY_HOM: Op = Op::method(
    "Category.hom",
    "sympy.categories.baseclasses.Category.hom",
    "Category",
    &[pos("self", Ty::Any), pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    hom,
)
.borrow_objects();

pub static CATEGORY_ALL_MORPHISMS: Op = Op::method(
    "Category.all_morphisms",
    "sympy.categories.baseclasses.Category.all_morphisms",
    "Category",
    &[pos("self", Ty::Any)],
    Ty::Any,
    all_morphisms,
)
.borrow_objects();

fn hom(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Err(Error::NotImplemented("hom-sets are not implemented in Category.".into()).into())
}

fn all_morphisms(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Err(Error::NotImplemented(
        "Obtaining the class of morphisms is not implemented in Category.".into(),
    )
    .into())
}

crate::register_ops!(CATEGORY_HOM, CATEGORY_ALL_MORPHISMS);
