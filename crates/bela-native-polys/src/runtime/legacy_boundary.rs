//! Original legacy symbol arguments and polynomial result projection.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::payload::Attempt;
use crate::{Ctx, Result, Value, ValueExt};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::{Expr, Node};
use bela_polytools::prelude::*;
pub fn symbol_value(e: &Expr) -> Option<Value> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    if !matches!(s.name(), "ZZ" | "QQ") {
        return None;
    }
    Some({
        Value::Domain(if s.name() == "ZZ" {
            bela_polys::domain::Dom::ZZ
        } else {
            bela_polys::domain::Dom::QQ
        })
    })
}
pub fn project(ctx: &Ctx<'_>, v: &Value) -> Result<Attempt<Expr>> {
    let c = ctx.core;
    Ok(Attempt::Handled(match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            c.poly_node(&p.poly, p.pure)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let g = crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let items: Vec<Expr> =
                    g.g.basis
                        .iter()
                        .map(|p| {
                            if g.polys {
                                c.poly_node(p, false)
                            } else {
                                c.poly_as_expr(p)
                            }
                        })
                        .collect();
                c.tuple(&items)?
            }
        }
        _ => return Ok(Attempt::Declined),
    }))
}
pub const ROUTE: crate::registry::LegacyRoute = crate::registry::LegacyRoute {
    key: "n16.polynomial_projection",
    decode: |_, _, _, _| Ok(Attempt::Declined),
    project,
};
