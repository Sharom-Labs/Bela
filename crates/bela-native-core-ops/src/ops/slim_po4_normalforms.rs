//! Polynomial-matrix normal forms and LLL: validation and publication above
//! the shared polys algorithms, without a Python-only implementation.
use super::slim_po4_matrix_output as output;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::polys::domainmatrix::dm_err;
use crate::{Args, Ctx, NativeError, Result, Value};
use num_rational::BigRational;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{lll, normalforms};

pub static HERMITE: Op = Op::function(
    "_hermite_normal_form",
    "sympy_bela.polys.matrices.normalforms._hermite_normal_form",
    &[pos("a", Ty::Any)],
    Ty::Any,
    hermite,
)
.borrow_objects();
pub static HERMITE_MODULO: Op = Op::function(
    "_hermite_normal_form_modulo_D",
    "sympy_bela.polys.matrices.normalforms._hermite_normal_form_modulo_D",
    &[pos("a", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    hermite_modulo,
)
.borrow_objects();
pub static DDM_LLL: Op = Op::function(
    "_ddm_lll",
    "sympy_bela.polys.matrices.lll._ddm_lll",
    &[
        pos("x", Ty::Any),
        opt("delta", Ty::Any, Lit::None),
        opt("return_transform", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    ddm_lll,
)
.borrow_objects();

use super::slim_po4_matrix_input::domain_matrix as read;
fn domain_error(c: &Ctx<'_>, message: &str) -> NativeError {
    NativeError::raised(
        c,
        "sympy.polys.matrices.exceptions",
        "DMDomainError",
        vec![Value::str(message)],
    )
}
fn hermite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let matrix = read(c, &input)?;
    let result = normalforms::hermite_normal_form(&matrix).map_err(dm_err)?;
    output::domain_matrix(c, &result, &input)
}
fn hermite_modulo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let matrix = read(c, &input)?;
    if *matrix.dom() != Dom::ZZ {
        return Err(domain_error(c, "Matrix must be over domain ZZ."));
    }
    let modulus = a.value(1);
    if !c.host.builtin_type_is(&modulus, "int", false)? {
        return Err(domain_error(
            c,
            "Modulus D must be positive element of domain ZZ.",
        ));
    }
    let modulus = c.host.index_integer(&modulus)?.to_big();
    let result = normalforms::hermite_normal_form_modulo_d(&matrix, &modulus).map_err(dm_err)?;
    output::domain_matrix(c, &result, &input)
}
fn ddm_lll(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // This was a typed PyO3 bool argument, converted before entering the body.
    let transform = super::slim_po4_source_types::boolean(c, &a.value(2), "return_transform")?;
    let input = a.value(0);
    let matrix = super::slim_po4_matrix_input::dense(c, &input)?;
    let delta = if a.value(1).is_none() {
        BigRational::new(3.into(), 4.into())
    } else {
        let Coef::Rat(delta) = crate::elements::convert(c, &a.value(1), &Dom::QQ)? else {
            unreachable!("QQ coefficient")
        };
        delta
    };
    let (result, transformation) = lll::lll(&matrix, &delta, transform).map_err(dm_err)?;
    let transformation = match transformation {
        Some(matrix) => output::dense(c, &matrix, &input)?,
        None => Value::None,
    };
    Ok(Value::Tuple(vec![
        output::dense(c, &result, &input)?,
        transformation,
    ]))
}

crate::register_ops! { HERMITE, HERMITE_MODULO, DDM_LLL, }
