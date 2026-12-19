//! The set-table iteration of simplify_union/simplify_intersection.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::python_hash::py_set_order_by;
use crate::python_hash::structural_hash;
use crate::{Expr, Result};

fn order(args: Vec<Expr>) -> Option<Vec<Expr>> {
    let hashes = args
        .into_iter()
        .map(|e| structural_hash(&e).map(|h| (e, h)))
        .collect::<Option<Vec<_>>>()?;
    Some(
        py_set_order_by(hashes, |(_, h)| *h)
            .into_iter()
            .map(|(e, _)| e)
            .collect(),
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PairwiseHashContextInternal {
    /// None means an unsupported hash: use the non-Python-host path.
    fn pairwise_hash(
        &self,
        args: Vec<Expr>,
        rule: &super::PairRule<'_>,
    ) -> Result<Option<Vec<Expr>>>;
}

impl PairwiseHashContextInternal for crate::Context {
    fn pairwise_hash(
        &self,
        args: Vec<Expr>,
        rule: &super::PairRule<'_>,
    ) -> Result<Option<Vec<Expr>>> {
        let Some(mut args) = order(args) else {
            return Ok(None);
        };
        'outer: loop {
            for s in &args {
                let others = order(args.iter().filter(|a| *a != s).cloned().collect())
                    .expect("hashes already known");
                for t in &others {
                    // Do not defer comparison errors past another pair. Python
                    // stops at the first failure in this exact table traversal.
                    if let Some(new) = rule(s, t)? {
                        let mut rest = order(
                            args.iter()
                                .filter(|a| *a != s && *a != t)
                                .cloned()
                                .collect(),
                        )
                        .expect("hashes already known");
                        rest.extend(new);
                        let Some(next) = order(rest.clone()) else {
                            return self.pairwise(rest, rule).map(Some);
                        };
                        args = next;
                        continue 'outer;
                    }
                }
            }
            return Ok(Some(args));
        }
    }
}
