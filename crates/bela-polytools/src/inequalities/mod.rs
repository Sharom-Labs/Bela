//! Polynomial and rational inequality engines; set operations stay in the kernel.
use super::poly::Poly;
use crate::assume::facts;
use crate::build::inequality_types::RatItem;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::set_node::is_false;
use crate::set_node::is_finiteset;
use crate::set_node::is_true;
use crate::set_node::set_kind;
use crate::traverse::post_order;
use bela_sets::inequalities::rel_op;
use bela_sets::inequalities::rel_parts;

pub mod isolation;
pub mod polynomial;
pub mod rational;

fn reversed_kind(k: Compound) -> Compound {
    match k {
        Compound::StrictLessThan => Compound::StrictGreaterThan,
        Compound::StrictGreaterThan => Compound::StrictLessThan,
        Compound::LessThan => Compound::GreaterThan,
        Compound::GreaterThan => Compound::LessThan,
        k => k,
    }
}

/// What `classify` in `_solve_inequality` finds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cls {
    True,
    False,
    Unknown,
    NaN,
}

fn rhs_of(ie: &Expr) -> Expr {
    ie.args()[1].clone()
}
