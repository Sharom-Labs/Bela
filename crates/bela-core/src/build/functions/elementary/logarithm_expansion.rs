//! The ordinary logarithm expansion hint (not power simplification).
use super::expand::Hints;
use crate::expr::{Context, Expr};

impl Context {
    /// `expand_log(e)` with the default `force=False`: only the log hint.
    pub fn expand_log_only(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                deep: true,
                power_base: false,
                power_exp: false,
                mul: false,
                log: true,
                multinomial: false,
                basic: false,
                complex: false,
                trig: false,
                force: false,
                factor: false,
            },
        )
    }
}
