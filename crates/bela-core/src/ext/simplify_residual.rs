//! S1: expression-only residual simplification stages supplied by simplify.
//! Polynomial powsimp/factor_nc continue to use `ext::simplify`'s existing
//! service. No subsystem types, callbacks or scoped state live here.
use std::sync::OnceLock;

use crate::build::simplification_options::{EqualsValue, NsimplifyOpts};
use crate::build::simplify_settings::SimplifyOpts;
use crate::{Context, Expr, Result};

/// Evaluated expression or insertion-ordered dict pairs (`evaluate=False`).
pub type Collected = std::result::Result<Expr, Vec<(Expr, Expr)>>;
pub type GcdTerms = (Expr, Expr, Expr);

type SplitSurds = fn(&Context, &Expr) -> Result<(Expr, Expr, Expr)>;
type Collect = fn(&Context, &Expr, &[Expr], bool, Option<bool>, Option<bool>) -> Result<Collected>;

/// Published together, so a caller never observes a partially installed S1.
/// Each pointer retains the original stage's options and error contract.
pub struct Stages {
    pub exact_rational_nonzero_witness: fn(&Context, &Expr) -> bool,
    pub exact_interval_nonzero_witness: fn(&Context, &Expr) -> bool,
    pub radsimp: fn(&Context, &Expr, bool, usize) -> Result<Expr>,
    pub rad_rationalize: fn(&Context, &Expr, &Expr) -> Result<(Expr, Expr)>,
    pub split_surds: SplitSurds,
    pub gcd_terms_list: fn(&Context, &[Expr], bool) -> Expr,
    pub collect: Collect,
    pub factor_terms: fn(&Context, &Expr, bool, bool, bool, bool) -> Expr,
    pub gcd_terms: fn(&Context, &Expr, bool, bool) -> Expr,
    pub gcd_terms_unmasked: fn(&Context, &[Expr], bool) -> GcdTerms,
    pub logcombine: fn(&Context, &Expr, bool) -> Expr,
    pub powdenest: fn(&Context, &Expr) -> Expr,
    pub powdenest_opts: fn(&Context, &Expr, bool, bool) -> Result<Expr>,
    pub powdenest_polar: fn(&Context, &Expr) -> Result<Expr>,
    pub nsimplify: fn(&Context, &Expr, &NsimplifyOpts) -> Result<Expr>,
    pub equals: fn(&Context, &Expr, &Expr) -> Result<Option<bool>>,
    pub equals_diff: fn(&Context, &Expr, &Expr) -> Result<Expr>,
    pub equals_is_true: fn(&Context, &Expr, &Expr) -> Result<bool>,
    pub equals_full: fn(&Context, &Expr, &Expr, bool) -> Result<EqualsValue>,
    pub relational: fn(&Context, &Expr, SimplifyOpts) -> Result<Expr>,
    pub univariate: fn(&Context, &Expr) -> Result<Expr>,
}

static STAGES: OnceLock<Stages> = OnceLock::new();

/// First registration wins, just as for the existing simplify services.
pub fn register(stages: Stages) {
    let _ = STAGES.set(stages);
}

/// Missing stages fail explicitly. Expr-only kernel facades defer this error
/// and return NaN, using the same error stamp/channel as their former bodies;
/// they must never invent a successful identity rewrite for a constructor.
pub fn stages(operation: &str) -> Result<&'static Stages> {
    STAGES.get().ok_or_else(|| {
        crate::ext::required::missing(
            "bela-simplify",
            &format!("{operation}: the simplification subsystem is not installed"),
        )
    })
}

// Polynomial tools sit below simplify and share its exact radical stages.
// Keep the algorithms above, crossing only expression-valued callbacks.
pub fn radsimp(c: &Context, e: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr> {
    (stages("radsimp")?.radsimp)(c, e, symbolic, max_terms)
}

pub fn rad_rationalize(c: &Context, n: &Expr, d: &Expr) -> Result<(Expr, Expr)> {
    (stages("rad_rationalize")?.rad_rationalize)(c, n, d)
}

pub fn split_surds(c: &Context, e: &Expr) -> Result<(Expr, Expr, Expr)> {
    (stages("split_surds")?.split_surds)(c, e)
}

pub fn gcd_terms_list(c: &Context, terms: &[Expr], fraction: bool) -> Expr {
    match stages("gcd_terms_list") {
        Ok(s) => (s.gcd_terms_list)(c, terms, fraction),
        Err(error) => {
            crate::build::defer_error(error);
            c.nan()
        }
    }
}

/// No certificate is inferred when the proof stage has not been installed.
pub fn exact_rational_nonzero_witness(c: &Context, e: &Expr) -> bool {
    stages("exact_rational_nonzero_witness").is_ok_and(|s| (s.exact_rational_nonzero_witness)(c, e))
}

pub fn exact_interval_nonzero_witness(c: &Context, e: &Expr) -> bool {
    stages("exact_interval_nonzero_witness").is_ok_and(|s| (s.exact_interval_nonzero_witness)(c, e))
}
