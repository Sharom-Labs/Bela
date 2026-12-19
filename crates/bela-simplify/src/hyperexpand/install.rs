//! Register the expansion algorithms; kept separate so the peel's generated
//! Context prelude is in scope for every implementation call.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::ext::hyperexpand::{self, Hyperexpand};

/// Install hyperexpand's three expression-only services (idempotent).
/// `bela_simplify::install` calls this in the subsystem's existing slot.
pub fn install() {
    hyperexpand::register(Hyperexpand {
        hyper: |c, ap, bq, z| c.hyperexpand_hyper_run(ap, bq, z),
        hyper_full: |c, ap, bq, z, rewrite| c.hyperexpand_hyper_full_run(ap, bq, z, rewrite),
        meijer: |c, e, allow_hyper, rewrite, place| {
            c.meijerg_hyperexpand_run(e, allow_hyper, rewrite, place)
        },
    });
}
