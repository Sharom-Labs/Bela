//! `solve_undetermined_coeffs(equ, coeffs, *syms)` and
//! `_solve_undetermined(g, symbols, flags)`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Sol, SolveFlags, SolveOutput};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::util::{has, is_symbol};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveUndeterminedContext {
    /// `solve_undetermined_coeffs(equ, coeffs, *syms, **flags)`: `None`
    /// when a generator has a coefficient.
    fn solve_undetermined_coeffs(
        &self,
        equ: &Expr,
        coeffs: &[Expr],
        syms: &[Expr],
        flags: &SolveFlags,
    ) -> Result<Option<SolveOutput>>;
}

impl SolveUndeterminedContext for crate::Context {
    fn solve_undetermined_coeffs(
        &self,
        equ: &Expr,
        coeffs: &[Expr],
        syms: &[Expr],
        flags: &SolveFlags,
    ) -> Result<Option<SolveOutput>> {
        if coeffs.is_empty() || !coeffs.iter().all(is_symbol) {
            return Err(Error::InvalidArgument(
                "must provide symbols for coeffs".into(),
            ));
        }
        let eq = match equ.node() {
            Node::Compound(Compound::Equality, a) => self.sub(&a[0], &a[1])?,
            _ => equ.clone(),
        };
        let ceq = self.cancel(&eq, &[])?;
        let xeq = self.mexpand_rec(&self.as_numer_denom(&ceq).0);
        let free = self.free_symbols(&xeq);
        let mut coeffs: Vec<Expr> = coeffs
            .iter()
            .filter(|c| free.contains(c))
            .cloned()
            .collect();
        crate::order::ordered(&mut coeffs);
        if coeffs.is_empty() {
            return Ok(Some(if flags.set {
                SolveOutput::Set(vec![], vec![])
            } else {
                SolveOutput::Exprs(vec![])
            }));
        }
        let (xeq, syms): (Expr, Vec<Expr>) = if syms.is_empty() {
            let (ind, dep) = self.indep_add_many(&xeq, &coeffs);
            let dfree = self.free_symbols(&dep);
            let ifree = self.free_symbols(&ind);
            let mut s: Vec<Expr> = dfree
                .iter()
                .filter(|x| ifree.contains(x))
                .cloned()
                .collect();
            if s.is_empty() {
                s = dfree
                    .iter()
                    .filter(|x| !coeffs.contains(x))
                    .cloned()
                    .collect();
            }
            if s.is_empty() {
                s = vec![self.dummy(None, &[], None)?];
            }
            (xeq, s)
        } else {
            let mut x = xeq;
            let mut out = vec![];
            for (k, s) in syms.iter().enumerate() {
                if is_symbol(s) {
                    out.push(s.clone());
                } else {
                    let d = self.dummy(Some(&format!("X{k}")), &[], None)?;
                    x = self.subs(&x, s, &d)?;
                    out.push(d);
                }
            }
            (x, out)
        };
        // the functional forms in which the symbols appear
        let (_, dep) = self.indep_add_many(&xeq, &syms);
        let mut gens: Vec<Expr> = vec![];
        for i in self.make_add_args(&dep) {
            let g = if let Node::Mul(_) = i.node() {
                self.indep_mul_many(&i, &syms).1
            } else {
                i.clone()
            };
            if !g.is_one() && !gens.contains(&g) {
                gens.push(g);
            }
        }
        if gens.iter().any(|g| coeffs.iter().any(|c| has(g, c))) {
            return Ok(None);
        }
        // recast the generators as symbols
        let mut ordered_gens = gens.clone();
        crate::order::ordered(&mut ordered_gens);
        let mut swap = vec![];
        for (k, g) in ordered_gens.iter().enumerate() {
            if !is_symbol(g) {
                swap.push((g.clone(), self.dummy(Some(&format!("X{k}")), &[], None)?));
            }
        }
        let xeq = self.subs_dict(&xeq, &swap)?;
        let gens: Vec<Expr> = gens
            .iter()
            .map(|g| {
                swap.iter()
                    .find(|(a, _)| a == g)
                    .map_or_else(|| g.clone(), |(_, d)| d.clone())
            })
            .collect();
        let system: Vec<Expr> = match self.collect(&xeq, &gens, false, Some(false))? {
            Err(pairs) => pairs.into_iter().map(|(_, v)| v).collect(),
            Ok(e) => vec![e],
        };
        let soln = self.solve(system, false, coeffs, false, flags.clone())?;
        if flags.dict || flags.set {
            return Ok(Some(soln));
        }
        Ok(Some(match soln {
            SolveOutput::Dicts(mut v) if v.len() == 1 => SolveOutput::Dict(v.pop().unwrap()),
            o => o,
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveUndeterminedContextInternal {
    /// `_solve_undetermined(g, symbols, flags)`: the one solution of the
    /// coefficient equations, or `None`.
    fn solve_undetermined(
        &self,
        g: &Expr,
        symbols: &[Expr],
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Sol>>>;
}

impl SolveUndeterminedContextInternal for crate::Context {
    fn solve_undetermined(
        &self,
        g: &Expr,
        symbols: &[Expr],
        flags: &SolveFlags,
    ) -> Result<Option<Vec<Sol>>> {
        let fs = self.free_symbols(g);
        if !fs.iter().any(|s| !symbols.contains(s)) {
            return Ok(None);
        }
        let f2 = SolveFlags {
            dict: true,
            set: false,
            ..flags.clone()
        };
        match self.solve_undetermined_coeffs(g, symbols, &[], &f2)? {
            Some(SolveOutput::Dicts(sol)) if sol.len() == 1 => Ok(Some(sol)),
            _ => Ok(None),
        }
    }
}
