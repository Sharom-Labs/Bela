//! Original host-sensitive simplify certification, outside primitive fast paths.
use crate::Ctx;
use bela_core::Expr;
pub fn safe(ctx: &Ctx<'_>, entries: &[Expr]) -> bool {
    // With a units registry (always, in Python), `simplify` calls it only
    // on expressions holding a quantity, and none appears from entries
    // without one.
    if ctx.host.has_units()
        && bela_core::traverse::post_order(entries)
            .iter()
            .any(bela_physics::units::is_quantity)
    {
        return false;
    }
    true
}
