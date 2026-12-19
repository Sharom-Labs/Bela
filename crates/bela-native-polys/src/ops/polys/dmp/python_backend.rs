//! `DMP_Python`: the methods SymPy's pure-Python backend class defines
//! itself. Each one shares the kernel of the `DMP` method it implements;
//! `per` is the backend's own trusted constructor.

use super::{advanced, algebra, from_rep, ground, polynomial, roots, shape, value};
use crate::Op;
use crate::op::{Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

macro_rules! backend {
    ($($id:ident, $name:literal, $base:expr;)*) => {
        $(pub static $id: Op = Op::alias(
            &$base,
            concat!("DMP_Python.", $name),
            concat!("sympy.polys.polyclasses.DMP_Python.", $name),
            "DMP_Python",
        );)*
        /// Every aliased backend method, in SymPy's definition order.
        pub static ALIASES: &[&Op] = &[$(&$id),*];
    };
}

backend! {
    GROUND_NEW, "ground_new", ground::NEW;
    TO_LIST, "to_list", super::TO_LIST;
    TO_TUPLE, "to_tuple", shape::TO_TUPLE;
    DEFLATE, "deflate", shape::DEFLATE;
    INJECT, "inject", advanced::INJECT;
    EJECT, "eject", advanced::EJECT;
    TERMS_GCD, "terms_gcd", shape::TERMS_GCD;
    ABS, "abs", super::ABS;
    NEG, "neg", super::NEG;
    SQR, "sqr", super::SQR;
    DEGREE_LIST, "degree_list", shape::DEGREE_LIST;
    TOTAL_DEGREE, "total_degree", shape::TOTAL_DEGREE;
    LC, "LC", shape::LC;
    TC, "TC", shape::TC;
    MAX_NORM, "max_norm", shape::MAX_NORM;
    L1_NORM, "l1_norm", shape::L1_NORM;
    L2_NORM_SQUARED, "l2_norm_squared", shape::L2_NORM_SQUARED;
    CLEAR_DENOMS, "clear_denoms", advanced::CLEAR_DENOMS;
    DISCRIMINANT, "discriminant", advanced::DISCRIMINANT;
    MONIC, "monic", algebra::MONIC;
    CONTENT, "content", algebra::CONTENT;
    PRIMITIVE, "primitive", algebra::PRIMITIVE;
    NORM, "norm", advanced::NORM;
    SQF_NORM, "sqf_norm", advanced::SQF_NORM;
    SQF_PART, "sqf_part", algebra::SQF_PART;
    SQF_LIST, "sqf_list", algebra::SQF_LIST;
    SQF_LIST_INCLUDE, "sqf_list_include", algebra::SQF_LIST_INCLUDE;
    FACTOR_LIST, "factor_list", algebra::FACTOR_LIST;
    FACTOR_LIST_INCLUDE, "factor_list_include", algebra::FACTOR_LIST_INCLUDE;
    COUNT_REAL_ROOTS, "count_real_roots", roots::COUNT_REAL;
    COUNT_COMPLEX_ROOTS, "count_complex_roots", roots::COUNT_COMPLEX;
}

/// `f.per(rep)`: `rep` as given, at `f`'s level over `f`'s domain.
pub static PER: Op = Op::method(
    "DMP_Python.per",
    "sympy.polys.polyclasses.DMP_Python.per",
    "DMP_Python",
    &[pos("f", Ty::Any), pos("rep", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        Ok(value(from_rep(ctx, a.value(1), f.lev, f.dom.clone())?))
    },
);
