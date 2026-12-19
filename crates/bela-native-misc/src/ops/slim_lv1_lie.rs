//! Remaining Cartan constructor/root helpers, shared by the two adapters.
//! Public live-object methods continue to use lie5/lie7/etc.; these kernels
//! preserve the private Python helper's plain (series, rank) protocol.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::{Error, Integer};
use bela_liealgebras::{self as lie, CartanType, Scalar, Series, weyl_group};

fn error(e: lie::Error) -> NativeError {
    match e {
        lie::Error::Value(s) => Error::InvalidArgument(s),
        lie::Error::Index(s) => Error::Index(s),
    }.into()
}
fn cartan(c: &Ctx<'_>, a: &Args) -> Result<CartanType> {
    let series = c.string(&a.value(0), "series")?;
    let series = Series::from_letter(&series).ok_or_else(|| {
        Error::InvalidArgument(format!("unknown Cartan series {series:?}"))
    })?;
    CartanType::new(series, c.index(&a.value(1), "n")?).map_err(error)
}
fn scalar(c: &Ctx<'_>, s: Scalar) -> Result<Value> {
    Ok(match s {
        Scalar::Int(n) => Value::int(n),
        Scalar::Float(n) => Value::Float(n),
        Scalar::Rational(p, q) => Value::Expr(c.core.rational(p, q)?),
    })
}
fn check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cartan(c, a)?;
    Ok(Value::None)
}
fn positives(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::List(cartan(c, a)?.positive_roots().into_iter().map(|root| {
        root.into_iter().map(|v| scalar(c, v)).collect::<Result<Vec<_>>>().map(Value::List)
    }).collect::<Result<Vec<_>>>()?))
}
fn diagrams(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ct = cartan(c, a)?;
    Ok(Value::Tuple(vec![Value::str(&ct.dynkin_diagram()), Value::str(&ct.coxeter_diagram())]))
}
fn order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = weyl_group::group_order(&cartan(c, a)?);
    Ok(Value::Tuple(vec![Value::Int(Integer::from_big(num_bigint::BigInt::from(o.value))), Value::Bool(o.is_float)]))
}
macro_rules! helper {
    ($id:ident, $name:literal, $kernel:ident) => {
        pub static $id: Op = Op::function($name, concat!("sympy_bela._runtime.", $name),
            &[pos("series", Ty::Str), pos("n", Ty::Int)], Ty::Any, $kernel);
    };
}
helper!(CHECK, "_slim_lv1_lie_check", check);
helper!(POSITIVE_ROOTS, "_slim_lv1_lie_positive_roots", positives);
helper!(DIAGRAMS, "_slim_lv1_lie_diagrams", diagrams);
helper!(GROUP_ORDER, "_slim_lv1_lie_group_order", order);
crate::register_ops! { CHECK, POSITIVE_ROOTS, DIAGRAMS, GROUP_ORDER }
