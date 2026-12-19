//! `separatevars(expr, force=False)` from `sympy/simplify/simplify.py`:
//! an expression rewritten as a product of factors that each depend on
//! one symbol, where that is possible.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::{Expr, Func, Node, Special};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SeparatevarsContext {
    /// `separatevars(expr, force=force)`.
    fn separatevars(&self, e: &Expr, force: bool) -> Result<Expr>;
    /// `_separatevars_dict(expr, symbols)` for a nonempty `symbols` (an
    /// empty one means the free symbols of `expr`): the factor of each
    /// symbol and the coefficient, or `None` when a factor has two of the
    /// symbols (or `expr` has no symbols).
    #[allow(clippy::type_complexity)]
    fn separatevars_split(
        &self,
        expr: &Expr,
        symbols: &[Expr],
    ) -> Result<Option<(Vec<(Expr, Expr)>, Expr)>>;
}

impl SeparatevarsContext for crate::Context {
    fn separatevars(&self, e: &Expr, force: bool) -> Result<Expr> {
        if let Node::Func(Func::Abs, a) = e.node() {
            let arg = &a[0];
            if matches!(arg.node(), Node::Mul(_)) && !crate::assume::is_number(arg) {
                return match self.separatevars_dict(arg, force)? {
                    Some(parts) => {
                        let mut f = vec![];
                        for v in parts {
                            f.push(self.func(Func::Abs, &[v])?);
                        }
                        self.mul(f)
                    }
                    None => Ok(e.clone()),
                };
            }
        }
        if self.free_symbols(e).len() < 2 {
            return Ok(e.clone());
        }
        if let Node::Mul(_) = e.node() {
            let args = crate::order::sympy_args(e);
            let mut changed = false;
            let mut new = vec![];
            for a in &args {
                let s = self.separatevars(a, force)?;
                changed |= s != *a;
                new.push(s);
            }
            return if changed {
                self.mul(new)
            } else {
                Ok(e.clone())
            };
        }
        let mut expr = e.clone();
        if let Node::Pow([b, x]) = e.node()
            && !matches!(b.node(), Node::Special(Special::E))
        {
            expr = self.pow(&self.separatevars(b, force)?, x)?;
        }
        let hints = crate::build::expand::Hints {
            mul: false,
            multinomial: false,
            force,
            ..Default::default()
        };
        expr = self.expand_with(&expr, &hints);
        let (fe, reps) = if force {
            self.posify(&expr)?
        } else {
            (expr.clone(), vec![])
        };
        let back: Vec<(Expr, Expr)> = reps.to_vec();
        expr = self.subs_dict(&self.factor(&fe, &[])?, &back)?;
        if !matches!(expr.node(), Node::Add(_)) {
            return Ok(expr);
        }
        let args = crate::order::sympy_args(&expr);
        let cset = |t: &Expr| -> Vec<Expr> {
            let (c, _) = self.args_cnc_split(t);
            let mut out: Vec<Expr> = vec![];
            for x in c {
                if !out.contains(&x) {
                    out.push(x);
                }
            }
            out
        };
        let mut common = cset(&args[0]);
        for a in &args[1..] {
            let s = cset(a);
            common.retain(|x| s.contains(x));
        }
        let commonc = self.mul(common)?;
        let commonc = self.as_coeff_mul_expr(&commonc).1;
        let common_set = cset(&commonc);
        let mut new = vec![];
        for a in &args {
            let (c, nc) = self.args_cnc_split(a);
            let c: Vec<Expr> = c.into_iter().filter(|x| !common_set.contains(x)).collect();
            new.push(self.mul([self.mul(c)?, self.mul(nc)?])?);
        }
        let mut nonsepar = self.add(new)?;
        if self.free_symbols(&nonsepar).len() > 1 {
            let (fe, reps) = if force {
                self.posify(&nonsepar)?
            } else {
                (nonsepar.clone(), vec![])
            };
            let back: Vec<(Expr, Expr)> = reps.to_vec();
            let f = self.subs_dict(&self.factor(&fe, &[])?, &back)?;
            if !matches!(f.node(), Node::Add(_)) {
                nonsepar = f;
            }
        }
        self.mul([commonc, nonsepar])
    }
    #[allow(clippy::type_complexity)]
    fn separatevars_split(
        &self,
        expr: &Expr,
        symbols: &[Expr],
    ) -> Result<Option<(Vec<(Expr, Expr)>, Expr)>> {
        let symbols: Vec<Expr> = if symbols.is_empty() {
            let s = self.free_symbols_sorted(expr);
            if s.is_empty() {
                return Ok(None);
            }
            s
        } else {
            if symbols.iter().any(|t| !t.args().is_empty()) {
                return Err(crate::Error::InvalidArgument(
                    "symbols must be Atoms.".into(),
                ));
            }
            symbols.to_vec()
        };
        let mut parts: Vec<Vec<Expr>> = vec![vec![]; symbols.len() + 1];
        for i in self.make_mul_args(expr) {
            let fs = self.free_symbols(&i);
            let hits: Vec<usize> = symbols
                .iter()
                .enumerate()
                .filter(|(_, s)| fs.contains(s))
                .map(|(k, _)| k)
                .collect();
            match hits.len() {
                0 => parts[symbols.len()].push(i),
                1 => parts[hits[0]].push(i),
                _ => return Ok(None),
            }
        }
        let mut out = vec![];
        for p in parts {
            out.push(self.mul(p)?);
        }
        let coeff = out.pop().expect("coeff");
        Ok(Some((symbols.into_iter().zip(out).collect(), coeff)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SeparatevarsContextInternal {
    /// `separatevars(expr, dict=True, force=force)` with the symbols of
    /// `expr`: the factors per symbol and the coefficient (`None` when a
    /// factor has two symbols).
    fn separatevars_dict(&self, e: &Expr, force: bool) -> Result<Option<Vec<Expr>>>;
}

impl SeparatevarsContextInternal for crate::Context {
    fn separatevars_dict(&self, e: &Expr, force: bool) -> Result<Option<Vec<Expr>>> {
        let expr = self.separatevars(e, force)?;
        Ok(self
            .separatevars_split(&expr, &[])?
            .map(|(parts, coeff)| parts.into_iter().map(|(_, p)| p).chain([coeff]).collect()))
    }
}
