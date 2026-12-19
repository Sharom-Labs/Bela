//! Modular helpers previously private to the Python extension. Both hosts
//! now reach the same ntheory engine, including RSA factorization helpers.
use crate::context::readers::{integer, ints, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;
use bela_ntheory as n;

fn unsigned(c: &Ctx<'_>, v: &Value) -> Result<u32> {
    let i = integer(c, v)?;
    if i.sign() == num_bigint::Sign::Minus {
        return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
    }
    i.to_u32().ok_or_else(|| {
        Error::Overflow("out of range integral type conversion attempted".into()).into()
    })
}
fn invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = integer(c, &a.value(0))?;
    let modulus = integer(c, &a.value(1))?;
    Ok(n::invert(&x, &modulus)
        .map(|i| Value::Int(i.into()))
        .unwrap_or(Value::None))
}
fn totient(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut factors = Vec::new();
    for pair in list(c, &a.value(0))? {
        let pair = list(c, &pair)?;
        if pair.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "expected sequence of length 2 (got {})",
                pair.len()
            ))
            .into());
        }
        factors.push((integer(c, &pair[0])?, unsigned(c, &pair[1])?));
    }
    let carmichael = c.host.strict_bool(&a.value(1), "carmichael")?;
    Ok(Value::Int(
        if carmichael {
            n::reduced_totient_from_factors(&factors)
        } else {
            n::totient_from_factors(&factors)
        }
        .into(),
    ))
}
fn matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let entries = list(c, &a.value(0))?
        .iter()
        .map(|v| integer(c, v))
        .collect::<Result<Vec<_>>>()?;
    let size = integer(c, &a.value(1))?;
    if size.sign() == num_bigint::Sign::Minus {
        return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
    }
    let size = size
        .to_usize()
        .ok_or_else(|| Error::Overflow("out of range integral type conversion attempted".into()))?;
    let modulus = integer(c, &a.value(2))?;
    Ok(n::matrix_inv_mod(&entries, size, &modulus)
        .map(ints)
        .unwrap_or(Value::None))
}

pub static INVERT: Op = Op::function(
    "_slim_lv1_nt_invert",
    "sympy_bela._runtime._slim_lv1_nt_invert",
    &[pos("a", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    invert,
);
pub static TOTIENT: Op = Op::function(
    "_slim_lv1_nt_totient_factors",
    "sympy_bela._runtime._slim_lv1_nt_totient_factors",
    &[pos("factors", Ty::Any), pos("carmichael", Ty::Any)],
    Ty::Any,
    totient,
);
pub static MATRIX: Op = Op::function(
    "_slim_lv1_nt_matrix_inv_mod",
    "sympy_bela._runtime._slim_lv1_nt_matrix_inv_mod",
    &[pos("a", Ty::Any), pos("size", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    matrix,
);
crate::register_ops! { INVERT, TOTIENT, MATRIX }
