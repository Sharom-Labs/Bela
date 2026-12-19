//! Differentiation through common subexpression elimination
//! (`sympy/simplify/_cse_diff.py`): the Jacobian of a vector of
//! expressions by forward accumulation over the CSE replacements.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::order::sympy_args;

/// The replacements and the reduced expressions' elements.
type CseParts = (Vec<(Expr, Expr)>, Vec<Vec<Expr>>);

/// The result of [`Context::forward_jacobian_cse`]: the replacements
/// (without replacement symbols inside `Derivative`s), the Jacobian's
/// rows, and the replacement symbols in each replaced subexpression.
pub struct ForwardJacobian {
    pub replacements: Vec<(Expr, Expr)>,
    pub jacobian: Vec<Vec<Expr>>,
    pub precomputed_fs: Vec<Vec<Expr>>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CseDiffContext {
    /// `_remove_cse_from_derivative(replacements, reduced_expressions)`,
    /// each reduced expression given as its elements.
    fn remove_cse_from_derivative(
        &self,
        replacements: &[(Expr, Expr)],
        reduced: &[Vec<Expr>],
    ) -> Result<CseParts>;
    /// `_forward_jacobian_cse(replacements, reduced_expr, wrt)` for the
    /// elements `reduced` of the (vector) reduced expression and the
    /// variables `wrt`, after its argument checks.
    fn forward_jacobian_cse(
        &self,
        replacements: &[(Expr, Expr)],
        reduced: &[Expr],
        wrt: &[Expr],
    ) -> Result<ForwardJacobian>;
    /// The end of `_forward_jacobian(expr, wrt)`: the Jacobian's rows with
    /// the replacement symbols replaced by their subexpressions.
    fn forward_jacobian_substitute(&self, f: &ForwardJacobian) -> Result<Vec<Vec<Expr>>>;
}

impl CseDiffContext for crate::Context {
    fn remove_cse_from_derivative(
        &self,
        replacements: &[(Expr, Expr)],
        reduced: &[Vec<Expr>],
    ) -> Result<CseParts> {
        let mut repl: ExprMap<Expr> = ExprMap::default();
        for (s, e) in replacements {
            repl.insert(s.clone(), e.clone());
        }
        let reps = replacements
            .iter()
            .map(|(s, e)| Ok((s.clone(), self.cse_diff_traverse(e, &repl)?)))
            .collect::<Result<_>>()?;
        let red = reduced
            .iter()
            .map(|r| {
                r.iter()
                    .map(|e| self.cse_diff_traverse(e, &repl))
                    .collect::<Result<_>>()
            })
            .collect::<Result<_>>()?;
        Ok((reps, red))
    }
    fn forward_jacobian_cse(
        &self,
        replacements: &[(Expr, Expr)],
        reduced: &[Expr],
        wrt: &[Expr],
    ) -> Result<ForwardJacobian> {
        let (replacements, reduced) =
            self.remove_cse_from_derivative(replacements, &[reduced.to_vec()])?;
        let reduced = &reduced[0];
        let rep_sym: Vec<Expr> = replacements.iter().map(|(s, _)| s.clone()).collect();
        let sub_expr: Vec<Expr> = replacements.iter().map(|(_, e)| e.clone()).collect();
        let zero = self.zero();
        let entry = |d: Option<Expr>| d.unwrap_or_else(|| zero.clone());
        let mut f1 = Vec::with_capacity(reduced.len());
        for r in reduced {
            let mut row = Vec::with_capacity(wrt.len());
            for w in wrt {
                row.push(Self::nonzero(self.diff1(r, w)?));
            }
            f1.push(row);
        }
        if replacements.is_empty() {
            let jacobian = f1
                .into_iter()
                .map(|row| row.into_iter().map(entry).collect())
                .collect();
            return Ok(ForwardJacobian {
                replacements,
                jacobian,
                precomputed_fs: vec![],
            });
        }
        let mut f2 = Vec::with_capacity(reduced.len());
        for r in reduced {
            let fs = self.free_symbols(r);
            let mut row = Vec::with_capacity(rep_sym.len());
            for s in &rep_sym {
                row.push(if fs.contains(s) {
                    Self::nonzero(self.diff1(r, s)?)
                } else {
                    None
                });
            }
            f2.push(row);
        }
        let rep_set: ExprSet = rep_sym.iter().cloned().collect();
        let precomputed: Vec<ExprSet> = sub_expr
            .iter()
            .map(|s| {
                self.free_symbols(s)
                    .into_iter()
                    .filter(|x| rep_set.contains(x))
                    .collect()
            })
            .collect();
        // The rows of `c_matrix`: the derivatives of each replaced
        // subexpression with respect to `wrt`, through the earlier ones.
        let mut c: Vec<Vec<Option<Expr>>> = vec![];
        let mut first = Vec::with_capacity(wrt.len());
        for w in wrt {
            first.push(Self::nonzero(self.diff1(&sub_expr[0], w)?));
        }
        c.push(first);
        for i in 1..sub_expr.len() {
            let mut bi: Vec<Option<Expr>> = Vec::with_capacity(i);
            for s in &rep_sym[..i] {
                bi.push(if precomputed[i].contains(s) {
                    Self::nonzero(self.diff1(&sub_expr[i], s)?)
                } else {
                    None
                });
            }
            let mut ai = Vec::with_capacity(wrt.len());
            for w in wrt {
                ai.push(Self::nonzero(self.diff1(&sub_expr[i], w)?));
            }
            if bi.iter().any(Option::is_some) {
                let ci = (0..wrt.len())
                    .map(|j| {
                        let terms = bi
                            .iter()
                            .enumerate()
                            .filter_map(|(k, b)| Some((b.clone()?, c[k][j].clone()?)))
                            .collect();
                        self.sparse_add(self.sparse_dot(terms), ai[j].clone())
                    })
                    .collect();
                c.push(ci);
            } else {
                c.push(ai);
            }
        }
        let jacobian = (0..reduced.len())
            .map(|i| {
                (0..wrt.len())
                    .map(|j| {
                        let terms = f2[i]
                            .iter()
                            .enumerate()
                            .filter_map(|(k, b)| Some((b.clone()?, c[k][j].clone()?)))
                            .collect();
                        entry(self.sparse_add(self.sparse_dot(terms), f1[i][j].clone()))
                    })
                    .collect()
            })
            .collect();
        let precomputed_fs = precomputed
            .into_iter()
            .map(|s| s.into_iter().collect())
            .collect();
        Ok(ForwardJacobian {
            replacements,
            jacobian,
            precomputed_fs,
        })
    }
    fn forward_jacobian_substitute(&self, f: &ForwardJacobian) -> Result<Vec<Vec<Expr>>> {
        if f.replacements.is_empty() {
            return Ok(f.jacobian.clone());
        }
        let mut sub_rep: ExprMap<Expr> = ExprMap::default();
        for (s, e) in &f.replacements {
            sub_rep.insert(s.clone(), e.clone());
        }
        for (i, ik) in f.precomputed_fs.iter().enumerate() {
            let mut map: ExprMap<Expr> = ExprMap::default();
            for j in ik {
                map.insert(j.clone(), sub_rep[j].clone());
            }
            let s = &f.replacements[i].0;
            let v = crate::subs::xreplace(std::slice::from_ref(&sub_rep[s]), &map)?
                .pop()
                .expect("one root");
            sub_rep.insert(s.clone(), v);
        }
        f.jacobian
            .iter()
            .map(|row| crate::subs::xreplace(row, &sub_rep))
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CseDiffContextInternal {
    /// `traverse(node, repl_dict)`: the replacement symbols in the
    /// `Derivative`s of `e` replaced until none is left.
    fn cse_diff_traverse(&self, e: &Expr, repl: &ExprMap<Expr>) -> Result<Expr>;
    /// `d` unless it is zero (a `from_dok` entry).
    fn nonzero(d: Expr) -> Option<Expr>;
    /// The sum of the products `a[k]*b[k]` (`DomainMatrix` multiplication
    /// over `EXRAW`), with `None` for a zero entry.
    fn sparse_dot(&self, terms: Vec<(Expr, Expr)>) -> Option<Expr>;
    /// `a + b` of two sparse entries.
    fn sparse_add(&self, a: Option<Expr>, b: Option<Expr>) -> Option<Expr>;
}

impl CseDiffContextInternal for crate::Context {
    fn cse_diff_traverse(&self, e: &Expr, repl: &ExprMap<Expr>) -> Result<Expr> {
        if matches!(e.node(), Node::Compound(Compound::Derivative, _)) {
            let mut result = e.clone();
            loop {
                let mut map: ExprMap<Expr> = ExprMap::default();
                for s in self.free_symbols(&result) {
                    if let Some(v) = repl.get(&s) {
                        map.insert(s, v.clone());
                    }
                }
                if map.is_empty() {
                    return Ok(result);
                }
                result = crate::subs::xreplace(std::slice::from_ref(&result), &map)?
                    .pop()
                    .expect("one root");
            }
        }
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        let args = if matches!(e.node(), Node::Add(_) | Node::Mul(_)) {
            sympy_args(e)
        } else {
            e.args().to_vec()
        };
        let new = args
            .iter()
            .map(|a| self.cse_diff_traverse(a, repl))
            .collect::<Result<Vec<_>>>()?;
        if new == args {
            return Ok(e.clone());
        }
        self.rebuild(e.node(), new)
    }
    fn nonzero(d: Expr) -> Option<Expr> {
        (!d.is_zero()).then_some(d)
    }
    fn sparse_dot(&self, terms: Vec<(Expr, Expr)>) -> Option<Expr> {
        let mut acc: Option<Expr> = None;
        for (a, b) in terms {
            let p = self.mul_(vec![a, b]);
            acc = Some(match acc {
                None => p,
                Some(s) => self.add_(vec![s, p]),
            });
        }
        acc.and_then(Self::nonzero)
    }
    fn sparse_add(&self, a: Option<Expr>, b: Option<Expr>) -> Option<Expr> {
        match (a, b) {
            (Some(a), Some(b)) => Self::nonzero(self.add_(vec![a, b])),
            (a, None) => a,
            (None, b) => b,
        }
    }
}
