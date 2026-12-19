//! Legacy domain-name and domain-record decoding, without Python mathematics.
use crate::object::{attr, base};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polys::rings::PolyRing;

pub fn domain(c: &Ctx<'_>, v: &Value) -> Result<Dom> {
    if let Some(d) = bela_native_polys::models::transport::domain(&(v)) {
        return Ok(d.clone());
    }
    if let Some(d) = c.host.domain_object(v)? {
        return Ok(d);
    }
    if let Some((r, field)) = c.poly_ring(v)? {
        return Ok(if field { Dom::Frac(r) } else { Dom::Poly(r) });
    }
    let name = match c.string_value(v) {
        Some(s) => s,
        None => c.host.to_str(v)?,
    };
    let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
    if name.starts_with("GF(") || name.starts_with("FF(") {
        let p = attr::get(c, v, "mod");
        let symmetric = attr::get(c, v, "sym");
        let (p, symmetric) = match (p, symmetric) {
            (Ok(p), Ok(s)) => (
                c.host.index_integer(&p)?.to_big(),
                c.host.strict_bool(&s, "sym")?,
            ),
            _ => {
                let n = name[3..name.len() - 1]
                    .parse::<num_bigint::BigInt>()
                    .map_err(|_| Error::InvalidArgument(format!("invalid finite field {name}")))?;
                (n, true)
            }
        };
        return Ok(Dom::FF(Arc::new(bela_polys::ff::FFDom::new(p, symmetric))));
    }
    if let Some(k) = bela_polytools::options_schema::ground_domain(c.core, &name) {
        return Ok(k);
    }
    let unsupported = || Error::NotImplemented(format!("domain {name} is not supported"));
    let (ground, gens, field) =
        bela_polytools::options_schema::composite_parts(&name).ok_or_else(unsupported)?;
    let k = domain(c, &Value::str(&ground))?;
    let sympify = base::global_value(c, "sympy", "sympify", Value::Builtin("sympify"))?;
    let mut symbols = vec![];
    for g in gens {
        let value = if c.host.exports_containers() {
            base::construct(c, &sympify, vec![Value::str(&g)], vec![])?
        } else {
            c.host.sympify(c.core, &Value::str(&g))?
        };
        symbols.push(bela_polytools::bridge::expr_gen(&c.basic(&value)?));
    }
    let r = PolyRing::new(symbols, k);
    Ok(if field { Dom::Frac(r) } else { Dom::Poly(r) })
}
pub static DOMAIN_DECODE: Op = Op::function(
    "_po1_domain_decode",
    "sympy_bela._runtime._po1_domain_decode",
    &[pos("domain", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Domain(domain(c, &a.value(0))?)),
)
.borrow_objects();
crate::register_ops! {DOMAIN_DECODE}
