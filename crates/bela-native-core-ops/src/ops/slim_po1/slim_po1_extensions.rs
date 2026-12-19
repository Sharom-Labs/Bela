//! Finite-extension construction and projections shared by the adapters.
use super::slim_po1_options::items;
use crate::object::{attr, base};
use crate::op::{Ty, pos};
use crate::ops::polys::dense::perr;
use crate::{Args, Ctx, Op, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polytools::prelude::*;

pub fn finite_extension(c: &Ctx<'_>, m: &Value) -> Result<Dom> {
    let poly = if c.host.exports_containers() {
        let class = base::global_value(c, "sympy.polys", "Poly", Value::Class("Poly".into()))?;
        if !c.host.instance_of(m, &class)? {
            return Err(Error::Type("modulus must be a univariate Poly".into()).into());
        }
        let rep = attr::get(c, m, "_rep")?;
        c.host
            .polynomial_record(&rep)?
            .ok_or_else(|| Error::Type("expected a polynomial record".into()))?
    } else {
        c.poly_of(m)?
            .ok_or_else(|| Error::Type("modulus must be a univariate Poly".into()))?
            .0
    };
    Ok(Dom::FinExt(c.core.finite_extension(&poly)?))
}
fn extension(c: &Ctx<'_>, v: &Value) -> Result<Arc<bela_polys::finext::FinExtDom>> {
    match super::slim_po1_conversion::domain(c, v)? {
        Dom::FinExt(e) => Ok(e),
        _ => Err(Error::Type("not a finite extension".into()).into()),
    }
}
pub fn field(c: &Ctx<'_>, domain: &Dom, name: &str) -> Result<Value> {
    let Dom::FinExt(e) = domain else {
        return Err(Error::Type("not a finite extension".into()).into());
    };
    Ok(match name {
        "domain" | "dom" => Value::Domain(e.dom.clone()),
        "rank" => Value::int_u64(e.rank() as u64),
        "modulus" => {
            let poly = c.core.finite_extension_modulus(e);
            if c.host.exports_containers() {
                let cls =
                    base::global_value(c, "sympy.polys", "Poly", Value::Class("Poly".into()))?;
                attr::call(c, &cls, "_new", vec![c.host.own_polynomial_record(poly)?])?
            } else {
                Value::poly(poly, false)
            }
        }
        "mod" => {
            let p = c.core.finite_extension_modulus(e);
            Value::DensePolynomial(Arc::new(crate::dense_polynomial::DensePolynomialValue {
                rep: p.rep,
                lev: 0,
                dom: p.dom,
                raw_rep: None,
                source: None,
            }))
        }
        "ring" => {
            crate::Host::borrow_attr(&crate::NativeHost, &Value::Domain(domain.clone()), "ring")?
        }
        "symbol" => Value::Expr(c.core.gen_expr(&e.symbol)),
        "generator" => Value::element(domain, e.generator().map_err(perr)?),
        "basis" => {
            let mut basis = vec![];
            for i in 0..e.rank() {
                let mut rep = vec![e.dom.zero(); i + 1];
                rep[0] = e.dom.one();
                basis.push(Value::element(domain, e.element(&rep).map_err(perr)?));
            }
            Value::Tuple(basis)
        }
        _ => return Err(Error::Attribute(name.into()).into()),
    })
}
fn set_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = extension(c, &a.value(0))?;
    let input = a.value(1);
    let d = if c.string_value(&input).is_some() {
        let value = super::slim_po1_options::domain(c, &input)?;
        super::slim_po1_conversion::domain(c, &value)?
    } else {
        super::slim_po1_conversion::domain(c, &input)?
    };
    Ok(Value::Domain(Dom::FinExt(Arc::new(
        e.set_domain(&d).map_err(perr)?,
    ))))
}
fn drop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = extension(c, &a.value(0))?;
    let gens = items(c, &a.value(1))?
        .iter()
        .map(|v| c.basic(v).map(|s| c.core.expr_gen(&s)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Domain(Dom::FinExt(Arc::new(
        e.drop_symbols(&gens).map_err(perr)?,
    ))))
}
pub static FINITE_EXTENSION: Op = Op::function(
    "_po1_finite_extension",
    "sympy_bela._runtime._po1_finite_extension",
    &[pos("modulus", Ty::Any)],
    Ty::Any,
    |c, a| finite_extension(c, &a.value(0)).map(Value::Domain),
)
.borrow_objects();
pub static FIELD: Op = Op::function(
    "_po1_extension_field",
    "sympy_bela._runtime._po1_extension_field",
    &[pos("domain", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let d = super::slim_po1_conversion::domain(c, &a.value(0))?;
        field(c, &d, &c.string(&a.value(1), "name")?)
    },
)
.borrow_objects();
pub static SET_DOMAIN: Op = Op::function(
    "_set_domain",
    "sympy_bela._runtime._po1_set_domain",
    &[pos("k", Ty::Any), pos("k1", Ty::Any)],
    Ty::Any,
    set_domain,
)
.borrow_objects();
pub static DROP: Op = Op::function(
    "_drop",
    "sympy_bela._runtime._po1_drop",
    &[pos("k", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    drop,
)
.borrow_objects();
crate::register_ops! {FINITE_EXTENSION,FIELD,SET_DOMAIN,DROP, AR4_SET_DOMAIN, }

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_SET_DOMAIN: Op = {
    let mut op = Op::function_alias(
        &SET_DOMAIN,
        "_adapter.ar4._set_domain",
        "sympy_bela._runtime.adapter.ar4._set_domain",
    )
    .source_documentation(Some("`K.set_domain(K1)`."));
    op.bind_policy.diagnostic_name = Some("_set_domain");
    op
};
