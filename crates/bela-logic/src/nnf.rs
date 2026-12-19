//! `to_nnf` of `sympy/logic/boolalg.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::order::sympy_args;

/// `is_literal(expr)`.
fn is_literal(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(Compound::Not, a) => is_literal(&a[0]),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) => true,
        Node::Compound(Compound::AppliedPredicate | Compound::Predicate(_), _) => true,
        Node::Compound(
            Compound::And
            | Compound::Or
            | Compound::Xor
            | Compound::Implies
            | Compound::Equivalent
            | Compound::Nand
            | Compound::Nor
            | Compound::Xnor
            | Compound::ITE,
            _,
        ) => false,
        _ => sympy_args(e).iter().all(|a| {
            matches!(
                a.node(),
                Node::Number(_) | Node::Symbol(_) | Node::Special(_)
            )
        }),
    }
}

/// `itertools.combinations(range(n), k)`, in its order.
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut idx: Vec<usize> = (0..k).collect();
    if k > n {
        return out;
    }
    loop {
        out.push(idx.clone());
        let mut i = k;
        loop {
            if i == 0 {
                return out;
            }
            i -= 1;
            if idx[i] != i + n - k {
                break;
            }
            if i == 0 {
                return out;
            }
        }
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::combinations;

    #[test]
    fn combos() {
        crate::test_support::install_subsystems();
        assert_eq!(combinations(3, 0), vec![Vec::<usize>::new()]);
        assert_eq!(combinations(3, 2), vec![vec![0, 1], vec![0, 2], vec![1, 2]]);
        assert_eq!(combinations(2, 3), Vec::<Vec<usize>>::new());
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NnfContext {
    /// `to_nnf(e)` (with `simplify=True`).
    fn logic_to_nnf(&self, e: &Expr) -> Result<Expr>;
    /// `to_nnf(e, simplify)`.
    fn logic_to_nnf_opt(&self, e: &Expr, simplify: bool) -> Result<Expr>;
}

impl NnfContext for crate::Context {
    fn logic_to_nnf(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        self.to_nnf_(e, true)
    }
    fn logic_to_nnf_opt(&self, e: &Expr, simplify: bool) -> Result<Expr> {
        self.check(e)?;
        self.to_nnf_(e, simplify)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NnfContextInternal {
    fn to_nnf_(&self, e: &Expr, simp: bool) -> Result<Expr>;
    /// The clauses of `Xor.to_nnf` (`start` 0) or of `Not(Xor).to_nnf`
    /// (`start` 1): `Or`s of the arguments with an even (odd) number of
    /// them negated.
    fn xor_clauses(&self, args: &[Expr], start: usize) -> Result<Vec<Expr>>;
    /// `And._to_nnf(*args)` or `Or._to_nnf(*args)`.
    fn nnf_lattice(&self, is_and: bool, args: Vec<Expr>, simp: bool) -> Result<Expr>;
}

impl NnfContextInternal for crate::Context {
    fn to_nnf_(&self, e: &Expr, simp: bool) -> Result<Expr> {
        let Node::Compound(k, args) = e.node() else {
            return Ok(e.clone());
        };
        match k {
            Compound::And | Compound::Or => {
                self.nnf_lattice(*k == Compound::And, args.to_vec(), simp)
            }
            Compound::Not => {
                if is_literal(e) {
                    return Ok(e.clone());
                }
                let inner = &args[0];
                let Node::Compound(ik, ia) = inner.node() else {
                    return Err(Error::InvalidArgument(format!(
                        "Illegal operator {} in expression",
                        crate::order::class_name(inner)
                    )));
                };
                let nots =
                    |xs: &[Expr]| -> Result<Vec<Expr>> { xs.iter().map(|a| self.not(a)).collect() };
                match ik {
                    Compound::And => self.nnf_lattice(false, nots(ia)?, simp),
                    Compound::Or => self.nnf_lattice(true, nots(ia)?, simp),
                    Compound::Implies => {
                        self.nnf_lattice(true, vec![ia[0].clone(), self.not(&ia[1])?], simp)
                    }
                    Compound::Equivalent => {
                        let a = self.and_or(false, ia.to_vec())?;
                        let b = self.and_or(false, nots(ia)?)?;
                        self.nnf_lattice(true, vec![a, b], simp)
                    }
                    Compound::Xor => {
                        let clauses = self.xor_clauses(ia, 1)?;
                        self.nnf_lattice(true, clauses, simp)
                    }
                    Compound::ITE => {
                        let o1 = self.and_or(false, vec![ia[0].clone(), self.not(&ia[2])?])?;
                        let o2 = self.and_or(false, vec![self.not(&ia[0])?, self.not(&ia[1])?])?;
                        self.nnf_lattice(true, vec![o1, o2], simp)
                    }
                    _ => Err(Error::InvalidArgument(format!(
                        "Illegal operator {} in expression",
                        ik.name()
                    ))),
                }
            }
            Compound::Xor => {
                let clauses = self.xor_clauses(args, 0)?;
                self.nnf_lattice(true, clauses, simp)
            }
            Compound::Nand | Compound::Nor | Compound::Xnor => {
                // BooleanFunction._to_nnf: the class of the NNF arguments.
                let mut nargs = Vec::with_capacity(args.len());
                for a in args.iter() {
                    nargs.push(if is_literal(a) {
                        a.clone()
                    } else {
                        self.to_nnf_(a, simp)?
                    });
                }
                self.logic_rebuild(*k, nargs)
            }
            Compound::Implies => {
                self.nnf_lattice(false, vec![self.not(&args[0])?, args[1].clone()], simp)
            }
            Compound::ITE => {
                let o1 = self.and_or(false, vec![self.not(&args[0])?, args[1].clone()])?;
                let o2 = self.and_or(false, vec![args[0].clone(), args[2].clone()])?;
                self.nnf_lattice(true, vec![o1, o2], simp)
            }
            Compound::Equivalent => {
                let mut clauses = Vec::new();
                for w in args.windows(2) {
                    clauses.push(self.and_or(false, vec![self.not(&w[0])?, w[1].clone()])?);
                }
                let last = args.last().expect("args");
                clauses.push(self.and_or(false, vec![self.not(last)?, args[0].clone()])?);
                self.nnf_lattice(true, clauses, simp)
            }
            _ => Ok(e.clone()),
        }
    }
    fn xor_clauses(&self, args: &[Expr], start: usize) -> Result<Vec<Expr>> {
        let n = args.len();
        let mut out = Vec::new();
        let mut k = start;
        while k <= n {
            for neg in combinations(n, k) {
                let clause = args
                    .iter()
                    .enumerate()
                    .map(|(j, s)| {
                        // `s in neg` compares by value.
                        if neg.iter().any(|&m| args[m] == *s) || neg.contains(&j) {
                            self.not(s)
                        } else {
                            Ok(s.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                out.push(self.and_or(false, clause)?);
            }
            k += 2;
        }
        Ok(out)
    }
    fn nnf_lattice(&self, is_and: bool, args: Vec<Expr>, simp: bool) -> Result<Expr> {
        let kind = if is_and { Compound::And } else { Compound::Or };
        let mut argset: Vec<Expr> = Vec::new();
        for arg in args {
            let arg = if is_literal(&arg) {
                arg
            } else {
                self.to_nnf_(&arg, simp)?
            };
            if !simp {
                if !argset.contains(&arg) {
                    argset.push(arg);
                }
                continue;
            }
            let parts = match arg.node() {
                Node::Compound(k, a) if *k == kind => a.to_vec(),
                _ => vec![arg],
            };
            for a in parts {
                if argset.contains(&self.not(&a)?) {
                    return Ok(self.boolean(!is_and));
                }
                if !argset.contains(&a) {
                    argset.push(a);
                }
            }
        }
        self.and_or(is_and, argset)
    }
}
