//! `fdiff` of the `sympy.functions.combinatorial` classes.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::functions::fdiff::{Indices, fn_fdiff};

fn_fdiff!(
    FDIFF_FACTORIAL,
    "combinatorial.factorials",
    "factorial",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_BINOMIAL,
    "combinatorial.factorials",
    "binomial",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_HARMONIC,
    "combinatorial.numbers",
    "harmonic",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[2])
);
fn_fdiff!(
    FDIFF_CATALAN,
    "combinatorial.numbers",
    "catalan",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Ignored
);
