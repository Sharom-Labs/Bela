//! Generic polynomial systems with live generator metadata and strictness.
use crate::object::{attr, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

pub static SOLVE_GENERIC: Op = Op::function(
    "solve_generic",
    "sympy.solvers.polysys.solve_generic",
    &[
        pos("polys", Ty::Any),
        pos("opt", Ty::Any),
        opt("strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    solve_generic,
)
.borrow_objects();
crate::register_ops! { SOLVE_GENERIC, }

fn solve_generic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let mut system = Vec::new();
    loop {
        let item = match &iterator {
            Value::Iter(f) => (f
                .lock()
                .map_err(|_| bela_core::Error::Type("iterator state poisoned".into()))?)(
            )?,
            _ => c.host.next_object(&iterator)?,
        };
        let Some(item) = item else {
            break;
        };
        if let Some(poly) = bela_native_polys::models::transport::poly(&(&item)) {
            system.push(c.core.poly_as_expr(&poly.poly));
        } else if c.truthy(
            &c.host
                .optional_attribute(&item, "is_Poly")?
                .unwrap_or(Value::Bool(false)),
        )? {
            system.push(c.sympify_expr(&attr::call(c, &item, "as_expr", vec![])?)?);
        } else {
            system.push(c.sympify_expr(&item)?);
        }
    }
    let options = a.value(1);
    let generators = if let Some(poly) = bela_native_polys::models::transport::poly(&(&options)) {
        poly.poly.gens.iter().cloned().map(Value::Expr).collect()
    } else {
        iter::items(c, &attr::get(c, &options, "gens")?)?
    };
    let generators = generators
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let strict = c.truthy(&a.value(2))?;
    let result = c.detached(|| c.core.solve_generic_exprs(&system, &generators, strict))?;
    Ok(result
        .map(|rows| {
            Value::List(
                rows.into_iter()
                    .map(|row| Value::Tuple(row.into_iter().map(Value::Expr).collect()))
                    .collect(),
            )
        })
        .unwrap_or(Value::None))
}
