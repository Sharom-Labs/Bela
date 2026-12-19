//! Heuristic and modular GCDs of PolyElements, shared by both adapters.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom, PResult},
    modulargcd as mg,
    rings::{SPoly, heugcd},
};

use crate::{
    bind::Args,
    context::Ctx,
    error::{NativeError, Result},
    op::{Op, Ty, pos},
    value::Value,
};

type Gcd = fn(&SPoly, &SPoly) -> PResult<(SPoly, SPoly, SPoly)>;

fn polynomial(ctx: &Ctx<'_>, value: &Value) -> Result<(Arc<SPoly>, Option<Value>)> {
    // C/runtime callers do not pass through the Python detach preparation.
    // Retain the same source owner here until every result has captured it.
    let projected = if matches!(value, Value::Shared(_) | Value::Foreign(_)) {
        super::sparse_element_general14::snapshot_owned(ctx, value)?
    } else {
        None
    };
    let input = projected.as_ref().unwrap_or(value);
    if let Some((_, coefficient)) = crate::elements::element_of(ctx, input)? {
        match coefficient {
            Coef::Poly(p) => return Ok((p, projected)),
            Coef::BigPoly(_) => {
                // Preserve the former binding's explicit limitation, not
                // a misleading missing-ring error for a real PolyElement.
                return Err(Error::Unsupported(
                    "this polynomial operation requires machine-word exponents".into(),
                )
                .into());
            }
            _ => {}
        }
    }
    Err(NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute 'ring'",
        ctx.host.type_name(value)
    ))))
}

fn cofactors(ctx: &Ctx<'_>, a: &Args, gcd: Gcd, algebraic: bool, name: &str) -> Result<Value> {
    let (f, _f_owner) = polynomial(ctx, &a.value(0))?;
    let (g, _g_owner) = polynomial(ctx, &a.value(1))?;
    let valid = if algebraic {
        matches!(f.ring.dom, Dom::Alg(_))
    } else {
        f.ring.dom == Dom::ZZ
    };
    if f.ring != g.ring || !valid {
        return Err(NativeError::Core(Error::Assertion(String::new())));
    }
    let n = f.ring.ngens();
    let nonzero = !f.is_zero() && !g.is_zero();
    if (name == "heugcd" && n == 0) || (name == "modgcd_bivariate" && n < 2 && nonzero) {
        return Err(Error::Index("tuple index out of range".into()).into());
    }
    if name == "modgcd_multivariate" && n == 0 && nonzero {
        return Err(Error::InvalidArgument("invalid generator index: -1".into()).into());
    }
    let (h, cff, cfg) = gcd(&f, &g).map_err(|error| {
        // Heuristic GCD's zero leading coefficient raises ordinary
        // division-by-zero; extracting the content of two zeros raises
        // the distinct polynomial-division error.
        if matches!(error, bela_polys::domain::PolyError::ZeroDivision)
            && f.is_zero() != g.is_zero()
        {
            NativeError::Core(Error::ZeroDivision("integer division or modulo by zero".into()))
        } else {
            super::dense::perr(error)
        }
    })?;
    Ok(Value::Tuple(
        [h, cff, cfg]
            .into_iter()
            .map(|p| {
                let dom = Dom::Poly(p.ring.clone());
                Value::element(&dom, Coef::Poly(Arc::new(p)))
            })
            .collect(),
    ))
}

macro_rules! gcd {
    ($stat:ident, $name:literal, $home:literal, $fun:expr, $algebraic:expr) => {
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.polys.", $home, ".", $name),
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| cofactors(ctx, a, $fun, $algebraic, $name),
        )
        .detached();
    };
}

gcd!(HEUGCD, "heugcd", "heuristicgcd", heugcd, false);
gcd!(
    MODGCD_UNIVARIATE,
    "modgcd_univariate",
    "modulargcd",
    mg::modgcd_univariate,
    false
);
gcd!(
    MODGCD_BIVARIATE,
    "modgcd_bivariate",
    "modulargcd",
    mg::modgcd_bivariate,
    false
);
gcd!(
    MODGCD_MULTIVARIATE,
    "modgcd_multivariate",
    "modulargcd",
    mg::modgcd_multivariate,
    false
);
gcd!(
    FUNC_FIELD_MODGCD,
    "func_field_modgcd",
    "modulargcd",
    mg::func_field_modgcd,
    true
);
