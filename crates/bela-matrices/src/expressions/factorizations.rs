//! The factors of matrix factorizations as matrix expressions
//! (`factorizations.py`): `LofLU(A)`, `QofQR(A)`, `SofSVD(A)`, ..., each
//! with the shape of `A` and the predicates its factor has.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use super::MatClass;
use crate::predicate::Pred;

/// Whether `c` is `Factorization` or one of its subclasses.
pub fn is_factorization(c: MatClass) -> bool {
    use MatClass::*;
    matches!(
        c,
        Factorization
            | LofLU
            | UofLU
            | LofCholesky
            | UofCholesky
            | QofQR
            | RofQR
            | EigenVectors
            | EigenValues
            | UofSVD
            | SofSVD
            | VofSVD
    )
}

/// `expr.predicates`: what the factor is known to be.
pub fn predicates(c: MatClass) -> &'static [Pred] {
    use MatClass::*;
    match c {
        LofLU | LofCholesky => &[Pred::LowerTriangular],
        UofLU | UofCholesky | RofQR => &[Pred::UpperTriangular],
        QofQR | EigenVectors | UofSVD | VofSVD => &[Pred::Orthogonal],
        EigenValues | SofSVD => &[Pred::Diagonal],
        _ => &[],
    }
}

/// The SymPy classes of a factorization, most specific first (without
/// `MatrixExpr` and above).
pub fn mro(c: MatClass) -> &'static [&'static str] {
    use MatClass::*;
    match c {
        LofCholesky => &["LofCholesky", "LofLU", "Factorization"],
        UofCholesky => &["UofCholesky", "UofLU", "Factorization"],
        Factorization => &["Factorization"],
        LofLU => &["LofLU", "Factorization"],
        UofLU => &["UofLU", "Factorization"],
        QofQR => &["QofQR", "Factorization"],
        RofQR => &["RofQR", "Factorization"],
        EigenVectors => &["EigenVectors", "Factorization"],
        EigenValues => &["EigenValues", "Factorization"],
        UofSVD => &["UofSVD", "Factorization"],
        SofSVD => &["SofSVD", "Factorization"],
        VofSVD => &["VofSVD", "Factorization"],
        _ => &[],
    }
}
