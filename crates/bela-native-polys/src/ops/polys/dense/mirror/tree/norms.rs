//! Reductions preserve the reference's accumulator and first-maximum kinds.
use super::{Ring, Seq, child, eligible};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::Dom;

#[derive(Clone, Copy)]
pub enum Norm {
    Maximum,
    L1,
    L2Squared,
}

impl Ring<'_, '_> {
    fn tree_norm(&self, f: Seq, u: usize, norm: Norm) -> Result<Value> {
        if u == 0 {
            return match norm {
                Norm::Maximum => Ok(self.dup_max_norm(f)),
                Norm::L1 => self.dup_l1_norm(f),
                Norm::L2Squared => self.dup_l2_norm_squared(f),
            };
        }
        let mut values = f
            .items
            .iter()
            .map(|c| self.tree_norm(child(c), u - 1, norm));
        match norm {
            Norm::Maximum => {
                let mut best = values.next().ok_or_else(|| {
                    Error::InvalidArgument("max() iterable argument is empty".into())
                })??;
                for value in values {
                    let value = value?;
                    if super::super::num_gt(&value, &best) {
                        best = value;
                    }
                }
                Ok(best)
            }
            Norm::L1 | Norm::L2Squared => {
                values.try_fold(Value::int(0), |sum, value| self.add(&sum, &value?))
            }
        }
    }
}

pub fn run(ctx: &Ctx<'_>, k: &Dom, f: &Value, u: usize, norm: Norm) -> Option<Result<Value>> {
    if !eligible(k, &[f], &[], u) {
        return None;
    }
    Some(Ring::new(ctx, k).tree_norm(child(f), u, norm))
}
