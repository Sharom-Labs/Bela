//! The scoped quantity simplifier belongs to the simplify owner.
use crate::Ctx;
use crate::call_hooks::{HostRef, Stash, stash};
use std::rc::Rc;
use bela_core::Expr;

fn run(ctx: &Ctx<'_>, errors: &Stash, f: &mut dyn FnMut()) {
    // Runtime retains its original has_units check, first-error cell and
    // result on its caller stack. Their lifetime/drop order remains unchanged.
    let host = HostRef::new(ctx.host);
    let errs = errors.clone();
    let units = Rc::new(move |e: &Expr| -> Expr {
        host.get().units_simplify(e).unwrap_or_else(|err| {
            stash(&errs, err);
            e.clone()
        })
    });
    bela_simplify::settings::with_quantity_simplifier(units, f)
}
static SCOPE: crate::runtime_services::QuantityScope =
    crate::runtime_services::QuantityScope { run };
static SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.quantity-scope/v1",
    value: &SCOPE,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
