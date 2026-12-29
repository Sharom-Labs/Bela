//! `ImageSet._contains(other)`: whether some point of the base sets maps
//! to `other`, by solving `lamda.expr = other`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::hash::ExprMap;

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsImageContainsContextInternal {
    /// `ImageSet._contains(other)`.
    fn imageset_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
}

impl FancysetsImageContainsContextInternal for crate::Context {
    fn imageset_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let lam = &s.args()[0];
        let base_sets = s.args()[1..].to_vec();
        let (sig, expr) = self.lambda_parts(lam)?;
        let variables = self.lambda_variables(lam)?;
        let mut rep = ExprMap::default();
        for v in &variables {
            let name = match v.node() {
                Node::Symbol(sym) => sym.name().to_string(),
                _ => "x".into(),
            };
            rep.insert(v.clone(), self.dummy(Some(&name), &[], None)?);
        }
        let pairs: Vec<(Expr, Expr)> = rep.iter().map(|(a, b)| (a.clone(), b.clone())).collect();
        let variables: Vec<Expr> = variables.iter().map(|v| rep[v].clone()).collect();
        let sig = self.subs_dict(&sig, &pairs)?;
        let expr = self.subs_dict(&expr, &pairs)?;
        // get_equations(expr, other)
        let mut equations = vec![];
        let mut queue = vec![(expr, other.clone())];
        let mut i = 0;
        while i < queue.len() {
            let (e, c) = queue[i].clone();
            i += 1;
            if !is_tuple(&e) {
                equations.push(self.relational(Compound::Equality, &e, &c)?);
            } else if !is_tuple(&c) || e.args().len() != c.args().len() {
                return Ok(Some(self.boolean(false)));
            } else {
                for (a, b) in e.args().iter().zip(c.args()) {
                    queue.push((a.clone(), b.clone()));
                }
            }
        }
        // get_symsetmap(signature, base_sets)
        let mut symsetmap: Vec<(Expr, Expr)> = vec![];
        let mut q: Vec<(Expr, Expr)> = sig.args().iter().cloned().zip(base_sets).collect();
        let mut j = 0;
        while j < q.len() {
            let (g, b) = q[j].clone();
            j += 1;
            if matches!(g.node(), Node::Symbol(_)) {
                symsetmap.push((g, b));
            } else if matches!(b.node(), Node::Compound(Compound::ProductSet, _)) {
                if g.args().len() != b.args().len() {
                    return Err(crate::Error::InvalidArgument(
                        "Incompatible signature".into(),
                    ));
                }
                for (a, c) in g.args().iter().zip(b.args()) {
                    q.push((a.clone(), c.clone()));
                }
            } else {
                return Ok(None);
            }
        }
        let mut free = crate::hash::ExprSet::default();
        for eq in &equations {
            free.extend(self.free_symbols(eq));
        }
        let vars: Vec<Expr> = variables.into_iter().filter(|v| free.contains(v)).collect();
        let domains: Vec<Expr> = vars
            .iter()
            .map(|v| {
                symsetmap
                    .iter()
                    .find(|(k, _)| k == v)
                    .map(|(_, s)| s.clone())
                    .expect("mapped")
            })
            .collect();
        let solnset = crate::ext::solve::solveset_multi(self, &equations, &vars, &domains)?;
        let Some(solnset) = solnset else {
            return Ok(None);
        };
        let mut empty = self.set_is_empty(&solnset)?;
        if empty == Some(true)
            && let ([equation], [v], [domain]) = (&equations[..], &vars[..], &domains[..])
            && self.base_is_real(domain)?
        {
            // Over a real domain, `solveset` finds only solutions for which
            // both sides are real, but sqrt(-12) belongs to the image of the
            // integers under sqrt.
            let real = self.dummy(None, &[(Fact::Real, true)], None)?;
            let side = self.subs(&equation.args()[0], v, &real)?;
            if facts(&side).real() != Some(true) {
                let all = match crate::ext::solve::solveset(self, equation, v, &self.complexes()) {
                    Ok(all) => all,
                    Err(Error::NotImplemented(_) | Error::InvalidArgument(_)) => return Ok(None),
                    Err(e) => return Err(e),
                };
                empty = self.set_is_empty(&self.intersect2(&all, domain)?)?;
            }
        }
        Ok(empty.map(|e| self.boolean(!e)))
    }
}
