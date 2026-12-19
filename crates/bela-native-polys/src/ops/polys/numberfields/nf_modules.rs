//! `sympy.polys.numberfields.modules`' module functions over values.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_core::Error;
use bela_polys::matrices::Rep;

use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

pub static TO_COL: Op = Op::function(
    "to_col",
    "sympy.polys.numberfields.modules.to_col",
    &[pos("coeffs", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        let items = match &v {
            Value::List(xs) | Value::Tuple(xs) => xs.clone(),
            _ => ctx.host.iter_items(&v, false)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(&v)
                )))
            })?,
        };
        // `ZZ(c)` of each coefficient: Python's `int(c)`.
        let cs = items
            .iter()
            .map(|c| Ok(ctx.host.int(c)?.to_big()))
            .collect::<Result<Vec<_>>>()?;
        let col = bela_polys::numberfields::modules::to_col(&cs);
        Ok(Value::DomainMatrix(Arc::new(Rep::Dense(col))))
    },
);
