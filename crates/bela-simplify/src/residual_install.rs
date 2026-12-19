//! S1 and scoped-state lifecycle registration. Kept in a separate file so
//! the peel-generated Context prelude is imported at the implementation calls.
#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Once;

use crate::ext::lifecycle::{self, Subsystem};
use crate::ext::simplify_residual::{self, Stages};

struct ResidualSimplification;

impl Subsystem for ResidualSimplification {
    fn clear_thread_memos(&self) {
        super::powsimp::clear_memo();
    }

    fn state_at_default(&self) -> bool {
        super::equals::rng_at_default()
            && super::radsimp::at_default()
            && !super::settings::host_hooks_installed()
    }
}

static RESIDUAL_SIMPLIFICATION: ResidualSimplification = ResidualSimplification;

/// Install before changing an owner scope, including calls without a binding.
/// The existing simplify installer invokes this in its existing engine slot.
pub fn install_residual() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        simplify_residual::register(Stages {
            exact_rational_nonzero_witness: |c, e| c.exact_rational_nonzero_witness(e),
            exact_interval_nonzero_witness: |c, e| c.exact_interval_nonzero_witness(e),
            radsimp: |c, e, symbolic, max_terms| c.radsimp(e, symbolic, max_terms),
            rad_rationalize: |c, n, d| c.rad_rationalize(n, d),
            split_surds: |c, e| c.split_surds(e),
            gcd_terms_list: |c, terms, fraction| c.gcd_terms_list(terms, fraction),
            collect: |c, e, syms, evaluate, exact, distribute| match distribute {
                Some(distribute) => c.collect_opts_run(e, syms, evaluate, exact, distribute),
                None => c.collect_run(e, syms, evaluate, exact),
            },
            factor_terms: |c, e, radical, clear, fraction, sign| {
                c.factor_terms_r_run(e, radical, clear, fraction, sign)
            },
            gcd_terms: |c, e, clear, fraction| c.gcd_terms_full_run(e, clear, fraction),
            gcd_terms_unmasked: |c, terms, fraction| c.gcd_terms_unmasked_pub_run(terms, fraction),
            logcombine: |c, e, force| c.logcombine_run(e, force),
            powdenest: |c, e| c.powdenest_run(e),
            powdenest_opts: |c, e, force, polar| c.powdenest_opts_run(e, force, polar),
            powdenest_polar: |c, e| c.powdenest_polar_run(e),
            nsimplify: |c, e, opts| c.nsimplify_run(e, opts),
            equals: |c, a, b| c.equals_run(a, b),
            equals_diff: |c, a, b| c.equals_diff_run(a, b),
            equals_is_true: |c, a, b| c.equals_is_true_run(a, b),
            equals_full: |c, a, b, failing| c.equals_full_run(a, b, failing),
            relational: |c, e, opts| c.simplify_relational_run(e, opts),
            univariate: |c, e| c.simplify_univariate_run(e),
        });
        crate::ext::simplify::register_measure_scopes(crate::ext::simplify::MeasureScopes {
            measure: super::settings::measure,
            enter_default: super::settings::enter_default_measure,
        });
        // Kernel worker cleanup already visits this owner's lifecycle.
        bela_par::register("bela-simplify", super::settings::capture, || {});
        lifecycle::register(&RESIDUAL_SIMPLIFICATION);
    });
}
