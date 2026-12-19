//! `_solveset_multi(eqs, syms, domains)`: a system solved one symbol at a
//! time, for `ImageSet._contains`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::FancysetsImagesetContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetMultiContext {
    /// `_solveset_multi(eqs, syms, domains)`; `None` when some equation
    /// can't be solved to a finite set.
    fn solveset_multi(&self, eqs: &[Expr], syms: &[Expr], domains: &[Expr])
    -> Result<Option<Expr>>;
}

impl SolvesetMultiContext for crate::Context {
    fn solveset_multi(
        &self,
        eqs: &[Expr],
        syms: &[Expr],
        domains: &[Expr],
    ) -> Result<Option<Expr>> {
        let mut rep: Vec<(Expr, Expr)> = vec![];
        for (sym, dom) in syms.iter().zip(domains) {
            if set_kind(dom) == Some(Compound::Reals) {
                let Node::Symbol(s) = sym.node() else {
                    continue;
                };
                let r = self.symbol_with(s.name(), &[(Fact::Real, true)])?;
                rep.push((sym.clone(), r));
            }
        }
        let eqs: Vec<Expr> = eqs
            .iter()
            .map(|e| self.subs_dict(e, &rep))
            .collect::<Result<_>>()?;
        let syms: Vec<Expr> = syms
            .iter()
            .map(|s| self.subs_dict(s, &rep))
            .collect::<Result<_>>()?;
        if eqs.is_empty() {
            return self.product_set(domains.to_vec()).map(Some);
        }
        if syms.len() == 1 {
            let (sym, domain) = (&syms[0], &domains[0]);
            let mut solsets = vec![];
            for eq in &eqs {
                solsets.push(self.solveset(eq, sym, domain)?);
            }
            let solset = self.set_intersection(solsets, true)?;
            let t = self.tuple_(vec![sym.clone()]);
            let lam = self.lambda_new(&t, &t)?;
            let img = self.imageset_new(&lam, vec![solset])?;
            return self.set_doit(&img).map(Some);
        }
        let mut eqs = eqs;
        let count = |e: &Expr| {
            let fs = self.free_symbols(e);
            syms.iter().filter(|s| fs.contains(s)).count()
        };
        eqs.sort_by_key(count);
        for (n, eq) in eqs.iter().enumerate() {
            let mut sols = vec![];
            let mut all_handled = true;
            let fs = self.free_symbols(eq);
            for (i, sym) in syms.iter().enumerate() {
                if !fs.contains(sym) {
                    continue;
                }
                let sol = self.solveset(eq, sym, &domains[i])?;
                if is_finiteset(&sol) {
                    let mut symsp = syms.to_vec();
                    symsp.remove(i);
                    let mut domainsp = domains.to_vec();
                    domainsp.remove(i);
                    let mut eqsp = eqs.clone();
                    eqsp.remove(n);
                    for s in self.elements(&sol).to_vec() {
                        let sub: Vec<Expr> = eqsp
                            .iter()
                            .map(|e| self.subs(e, sym, &s))
                            .collect::<Result<_>>()?;
                        let Some(others) = self.solveset_multi(&sub, &symsp, &domainsp)? else {
                            return Err(Error::Unsupported(
                                "_solveset_multi with an unsolved subsystem".into(),
                            ));
                        };
                        let mut body = symsp[..i].to_vec();
                        body.push(s.clone());
                        body.extend(symsp[i..].iter().cloned());
                        let sig = self.tuple_(vec![self.tuple_(symsp.clone())]);
                        let fun = self.lambda_new(&sig, &self.tuple_(body))?;
                        let img = self.imageset_new(&fun, vec![others])?;
                        sols.push(self.set_doit(&img)?);
                    }
                } else {
                    all_handled = false;
                }
            }
            if all_handled {
                return self.set_union(sols, true).map(Some);
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetMultiContextInternal {
    /// `s.doit()` for a set (an `ImageSet` evaluates; others stay).
    fn set_doit(&self, s: &Expr) -> Result<Expr>;
}

impl SolvesetMultiContextInternal for crate::Context {
    fn set_doit(&self, s: &Expr) -> Result<Expr> {
        if crate::set_node::is_imageset(s) {
            return self.imageset_doit(s);
        }
        Ok(s.clone())
    }
}
