//! `DiophantineSolutionSet`: solutions as tuples, made canonical with
//! respect to sign on insertion.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};

/// A `DiophantineSolutionSet`: the symbols, the parameters and the
/// distinct solutions in insertion order.
#[derive(Clone, Debug)]
pub struct SolutionSet {
    pub symbols: Vec<Expr>,
    pub parameters: Vec<Expr>,
    pub sols: Vec<Vec<Expr>>,
    seen: HashSet<Vec<Expr>>,
}

/// Distinct tuples in insertion order (a Python set's contents).
#[derive(Clone, Debug, Default)]
pub struct Uniq {
    pub items: Vec<Vec<Expr>>,
    seen: HashSet<Vec<Expr>>,
}

impl Uniq {
    pub fn push(&mut self, s: Vec<Expr>) {
        if self.seen.insert(s.clone()) {
            self.items.push(s);
        }
    }

    pub fn contains(&self, s: &[Expr]) -> bool {
        self.seen.contains(s)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl SolutionSet {
    pub fn new(symbols: &[Expr], parameters: &[Expr]) -> SolutionSet {
        SolutionSet {
            symbols: symbols.to_vec(),
            parameters: parameters.to_vec(),
            sols: vec![],
            seen: HashSet::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.sols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sols.is_empty()
    }

    /// `add(solution)`.
    pub fn add(&mut self, c: &Context, solution: Vec<Expr>) -> Result<()> {
        if solution.len() != self.symbols.len() {
            return Err(Error::InvalidArgument(format!(
                "Solution should have a length of {}, not {}",
                self.symbols.len(),
                solution.len()
            )));
        }
        let s = c.diop_canonical(solution)?;
        if self.seen.insert(s.clone()) {
            self.sols.push(s);
        }
        Ok(())
    }

    /// `subs(rep)`: a new set with `rep` substituted in each solution.
    pub fn subs(&self, c: &Context, rep: &[(Expr, Expr)]) -> Result<SolutionSet> {
        let mut out = SolutionSet::new(&self.symbols, &self.parameters);
        for s in &self.sols {
            let t = s
                .iter()
                .map(|e| c.subs_dict(e, rep))
                .collect::<Result<Vec<_>>>()?;
            out.add(c, t)?;
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineSolutionsContext {
    /// The canonical form `DiophantineSolutionSet.add` stores: no `-x`
    /// unless `x` is also an argument.
    fn diop_canonical(&self, solution: Vec<Expr>) -> Result<Vec<Expr>>;
}

impl DiophantineSolutionsContext for crate::Context {
    fn diop_canonical(&self, solution: Vec<Expr>) -> Result<Vec<Expr>> {
        let args = solution.clone();
        let mut solution = solution;
        for i in 0..solution.len() {
            let x = solution[i].clone();
            let nx = self.neg_(&x);
            if matches!(nx.node(), Node::Symbol(_)) && !args.contains(&nx) {
                solution = solution
                    .iter()
                    .map(|e| self.subs(e, &nx, &x))
                    .collect::<Result<_>>()?;
            }
        }
        Ok(solution)
    }
}
