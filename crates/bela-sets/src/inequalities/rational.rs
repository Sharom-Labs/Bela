use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesRationalContext {
    /// `s.evalf()` for a set: `Set._eval_evalf` (the arguments' `evalf`),
    /// `Interval._eval_evalf` (the endpoints' `_evalf(53)`, term by term)
    /// and `FiniteSet._eval_evalf` (the elements' `evalf(15)`).
    fn evalf_set(&self, s: &Expr) -> Result<Expr>;
}

impl InequalitiesRationalContext for crate::Context {
    fn evalf_set(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return self
                .evalf(s, 15, &EvalfOptions::default())
                .map_err(|e| Error::Unsupported(format!("evalf: {e:?}")));
        };
        match k {
            Compound::Interval => {
                let a = s.args();
                let ev = |e: &Expr| self.eval_evalf_at(e, 53).unwrap_or_else(|| e.clone());
                self.interval_new(&ev(&a[0]), &ev(&a[1]), &a[2], &a[3])
            }
            Compound::FiniteSet => {
                let mut v = vec![];
                for e in s.args() {
                    v.push(
                        self.evalf(e, 15, &EvalfOptions::default())
                            .map_err(|e| Error::Unsupported(format!("evalf: {e:?}")))?,
                    );
                }
                self.finite_set(v, true)
            }
            Compound::Union | Compound::Intersection | Compound::Complement => {
                let mut args = vec![];
                for a in s.args() {
                    args.push(self.evalf_set(a)?);
                }
                self.set_rebuild(k, args)
            }
            _ => Ok(s.clone()),
        }
    }
}
