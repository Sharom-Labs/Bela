//! `polytools_decompogen(f, symbol)` and `compogen(g_s, symbol)` from
//! `sympy/solvers/decompogen.py`: `f` as a composition of functions of
//! `symbol`, outermost first. In the kernel: the period of a function
//! (`calculus::util`) decomposes it.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DecompogenContext {
    /// `polytools_decompogen(f, symbol)`.
    fn polytools_decompogen(&self, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>>;
}

impl DecompogenContext for crate::Context {
    fn polytools_decompogen(&self, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>> {
        crate::recursion::nested(|| self.decompogen_level(f, symbol))?
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DecompogenContextInternal {
    fn decompogen_level(&self, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>>;
}

impl DecompogenContextInternal for crate::Context {
    fn decompogen_level(&self, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>> {
        self.check_all([f, symbol])?;
        let is_rel = matches!(f.node(), Node::Compound(k, _) if k.is_relational());
        if !crate::build::logic::is_expr(f) || is_rel {
            return Err(Error::Type(format!(
                "expecting Expr but got: `{}`",
                crate::order::class_name(f)
            )));
        }
        if !self.free_symbols(f).contains(symbol) {
            return Ok(vec![f.clone()]);
        }
        let simple = match f.node() {
            Node::Func(Func::Min | Func::Max, _) => None,
            Node::Func(_, a) | Node::Apply(_, a) => Some(a[0].clone()),
            Node::Pow([b, e]) => Some(if is_special(b, Special::E) {
                e.clone()
            } else {
                b.clone()
            }),
            _ => None,
        };
        if let Some(arg) = simple {
            if arg == *symbol {
                return Ok(vec![f.clone()]);
            }
            let mut out = vec![self.subs(f, &arg, symbol)?];
            out.extend(self.polytools_decompogen(&arg, symbol)?);
            return Ok(out);
        }
        if let Node::Func(func @ (Func::Min | Func::Max), a) = f.node() {
            let mut args = a.to_vec();
            let mut d0: Option<Vec<Expr>> = None;
            let mut d: Vec<Expr> = vec![];
            for arg in args.iter_mut() {
                if !self.free_symbols(arg).contains(symbol) {
                    continue;
                }
                d = self.polytools_decompogen(arg, symbol)?;
                if d.len() == 1 {
                    d.insert(0, symbol.clone());
                }
                match &d0 {
                    None => d0 = Some(d[1..].to_vec()),
                    Some(prev) if d[1..] != prev[..] => {
                        d = vec![symbol.clone()];
                        break;
                    }
                    _ => {}
                }
                *arg = d[0].clone();
            }
            if d.first() == Some(symbol) {
                return Ok(vec![f.clone()]);
            }
            let mut out = vec![self.func(*func, &args)?];
            out.extend(d0.unwrap_or_default());
            return Ok(out);
        }
        let fp = self.poly_new(f, &[], None)?;
        let gens: Vec<Expr> = fp
            .gens
            .iter()
            .filter(|g| self.free_symbols(g).contains(symbol))
            .cloned()
            .collect();
        if gens.len() == 1 && gens[0] != *symbol {
            let f1 = self.subs(f, &gens[0], symbol)?;
            let mut out = vec![f1];
            out.extend(self.polytools_decompogen(&gens[0], symbol)?);
            return Ok(out);
        }
        if fp.gens.len() != 1 {
            return Ok(vec![f.clone()]);
        }
        match self.poly_decompose(&fp) {
            Ok(ps) => Ok(ps.iter().map(|p| self.poly_as_expr(p)).collect()),
            Err(Error::InvalidArgument(_)) => Ok(vec![f.clone()]),
            Err(e) => Err(e),
        }
    }
}
