//! The `IPolys` methods that convert between a ring's elements and dense
//! polynomials themselves: `wrap`, `to_dense`, `from_dense`, and
//! `dup_real_imag`, whose argument is a bivariate ring's element free of
//! the second generator.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{PolyRing, SPoly};

use super::super::dense::{IntoVal, coef_in};
use super::{dense, from_dense, items};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

fn ring(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Arc<PolyRing>> {
    let (r, _) = ctx.poly_ring(&a.value(0))?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "descriptor '{name}' requires a 'PolyRing' object but received a '{}'",
            ctx.host.type_name(&a.value(0))
        )))
    })?;
    Ok(r)
}

/// `R.wrap(element)`: an element of the ring as is, a ground element as
/// the ring's constant; SymPy converts no other ring's element.
fn wrap(ctx: &Ctx<'_>, r: &Arc<PolyRing>, v: &Value) -> Result<Value> {
    let element = crate::elements::element_of(ctx, v)?;
    if let Some((Dom::Poly(other), Coef::Poly(_))) = &element {
        if other == r {
            return Ok(v.clone());
        }
        return Err(NativeError::Core(Error::NotImplemented(
            "domain conversions".into(),
        )));
    }
    let c = coef_in(ctx, v, &r.dom)?;
    Ok(Value::element(
        &Dom::Poly(r.clone()),
        Coef::Poly(Arc::new(SPoly::ground(r, c))),
    ))
}

macro_rules! ring_method {
    ($stat:ident, $name:literal, $param:literal, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!("IPolys.", $name),
            concat!("sympy.polys.compatibility.IPolys.", $name),
            "IPolys",
            &[pos("self", Ty::Any), pos($param, Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let kernel: fn(&Ctx<'_>, &Arc<PolyRing>, &Value) -> Result<Value> = $kernel;
                kernel(ctx, &ring(ctx, a, $name)?, &a.value(1))
            },
        );
    };
}

ring_method!(IP_WRAP, "wrap", "element", wrap);
ring_method!(IP_TO_DENSE, "to_dense", "element", |ctx, r, v| dense(
    ctx,
    r,
    &wrap(ctx, r, v)?
));
ring_method!(IP_FROM_DENSE, "from_dense", "element", from_dense);
ring_method!(IP_DUP_REAL_IMAG, "dup_real_imag", "f", |ctx, r, v| {
    let f = wrap(ctx, r, v)?;
    let Coef::Poly(f) = coef_in(ctx, &f, &Dom::Poly(r.clone()))? else {
        return Err(NativeError::Core(Error::Type(
            "expected an element of the ring".into(),
        )));
    };
    if r.ngens() < 2 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "invalid generator index: 1".into(),
        )));
    }
    let univariate = f
        .drop_gen(1)
        .map_err(|_| NativeError::Core(Error::InvalidArgument("Cannot drop 1".into())))?
        .to_dense();
    let func = crate::ops::find("dup_real_imag")
        .ok_or_else(|| NativeError::Core(Error::NotImplemented("dup_real_imag".into())))?;
    let args = crate::bind::bind(
        func,
        vec![
            univariate.val(ctx, Some(&r.dom))?,
            Value::Domain(r.dom.clone()),
        ],
        Vec::<(&'static str, Value)>::new(),
    )?;
    let parts = items(ctx, &func.run(ctx, &args)?)?;
    Ok(Value::Tuple(
        parts
            .iter()
            .map(|part| from_dense(ctx, r, part))
            .collect::<Result<_>>()?,
    ))
});
