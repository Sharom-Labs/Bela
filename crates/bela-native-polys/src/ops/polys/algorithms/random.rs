//! Exact stdlib coefficient draws shared by dense and expression constructors.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{Ctx, NativeError, Op, Result, Ty, Value, op::pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{One, ToPrimitive};
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
pub fn coefficients(
    ctx: &Ctx<'_>,
    n_value: &Value,
    low_value: &Value,
    high_value: &Value,
    domain_value: &Value,
) -> Result<(Vec<Coef>, Dom)> {
    let n = ctx.host.index_integer(n_value)?.to_big();
    if n.sign() == num_bigint::Sign::Minus {
        return Err(Error::Index("list index out of range".into()).into());
    }
    let size = n
        .to_usize()
        .and_then(|n| n.checked_add(1))
        .ok_or(NativeError::Memory)?;

    let domain = if matches!(domain_value, Value::Builtin("ZZ")) {
        Dom::ZZ
    } else {
        super::domains::dom(ctx, domain_value)?
    };
    let low = ctx.host.index_integer(low_value)?.to_big();
    let high = ctx.host.index_integer(high_value)?.to_big();
    let width = &high - &low + num_bigint::BigInt::one();
    if width.sign() != num_bigint::Sign::Plus {
        return Err(
            Error::InvalidArgument(format!("empty range in randint({low}, {high})")).into(),
        );
    }
    let mut rng = bela_native_ntheory_support::primitive_source::typed(
        ctx.host.random_source(&Value::Builtin("_stdlib_random"))?,
    );
    let mut coefficients = Vec::new();
    coefficients
        .try_reserve_exact(size)
        .map_err(|_| NativeError::Memory)?;
    for _ in 0..size {
        coefficients.push(domain.from_int(rng.below(&width)? + &low));
    }
    while coefficients[0].is_zero() {
        coefficients[0] = domain.from_int(rng.below(&width)? + &low);
    }
    Ok((coefficients, domain))
}
pub static DUP_RANDOM: Op = Op::function(
    "dup_random",
    "sympy.polys.densebasic.dup_random",
    &[
        pos("n", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("K", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let (coefficients, k) =
            coefficients(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3))?;
        Ok(Value::List(
            coefficients
                .into_iter()
                .map(|e| Value::element(&k, e))
                .collect(),
        ))
    },
);
