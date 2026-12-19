use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsResultsContext {
    /// The roots of `roots_raw`, merged as SymPy's `roots` does without
    /// filters: rescaled, translated, then the zeros added.
    fn roots_merge(&self, raw: RootsRaw) -> Vec<(Expr, usize)>;
    /// Merged roots and the literal kinds left unchanged by transformations.
    fn roots_merge_tagged(&self, raw: RootsRaw) -> (Vec<(Expr, usize)>, Vec<Expr>);
    /// `multiple=True`: each root repeated by its multiplicity, in
    /// `ordered` order.
    fn roots_multiple(&self, result: &[(Expr, usize)]) -> Vec<Expr>;
}

impl RootsResultsContext for crate::Context {
    fn roots_merge(&self, raw: RootsRaw) -> Vec<(Expr, usize)> {
        let mut result = raw.result;
        if let Some(s) = raw.rescale {
            result = result.into_iter().fold(vec![], |mut acc, (k, v)| {
                let key = self.r_mul(&k, &s);
                match acc.iter_mut().find(|(r, _)| *r == key) {
                    Some(e) => e.1 = v,
                    None => acc.push((key, v)),
                }
                acc
            });
        }
        if let Some(t) = raw.translate {
            result = result.into_iter().fold(vec![], |mut acc, (k, v)| {
                let key = self.r_add(&k, &t);
                match acc.iter_mut().find(|(r, _)| *r == key) {
                    Some(e) => e.1 = v,
                    None => acc.push((key, v)),
                }
                acc
            });
        }
        // `result.update(zeros)`
        for (z, k) in raw.zeros {
            match result.iter_mut().find(|(r, _)| *r == z) {
                Some(e) => e.1 = k,
                None => result.push((z, k)),
            }
        }
        result
    }
    fn roots_merge_tagged(&self, raw: RootsRaw) -> (Vec<(Expr, usize)>, Vec<Expr>) {
        let literals = if raw.rescale.is_none() && raw.translate.is_none() {
            raw.literal_integers.clone()
        } else {
            vec![]
        };
        (self.roots_merge(raw), literals)
    }
    fn roots_multiple(&self, result: &[(Expr, usize)]) -> Vec<Expr> {
        let mut keys: Vec<Expr> = result.iter().map(|(r, _)| r.clone()).collect();
        crate::order::ordered(&mut keys);
        let mut out = vec![];
        for k in keys {
            let m = result.iter().find(|(r, _)| *r == k).unwrap().1;
            out.extend(std::iter::repeat_n(k, m));
        }
        out
    }
}
