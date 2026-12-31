//! `tree_cse`: find the repeated subexpressions, then rebuild the
//! expressions with symbols for them.

use std::collections::{HashMap, HashSet};

use super::Replacements;
use bela_core::Error;
use bela_core::assume::{Fact, ask};
use bela_core::order::{ordered, sympy_args};
use bela_core::recursion::nested;
use bela_core::{Context, Expr, Node, Result};
use bela_matrices::MatClass;
use bela_matrices::expressions::class;
use bela_matrices::is_matrix;

use super::opt::{Opt, Val, is_add, is_mul, is_rootof, mul_args_cnc};
use super::{is_atom, is_order, iterable_items};

struct Tree<'a> {
    ctx: &'a Context,
    opt: &'a Opt,
    ignore: &'a [Expr],
    canonical: bool,
    to_eliminate: HashSet<Val>,
    seen: HashSet<Val>,
    /// Seen again, but kept for an ignored symbol: a third time adds nothing.
    seen_again: HashSet<Val>,
    excluded: HashSet<String>,
    subs: HashMap<Val, Expr>,
    replacements: Vec<(Expr, Expr)>,
    /// The rebuilt form of what is repeated and kept for an ignored symbol.
    kept: HashMap<Val, Expr>,
}

impl Tree<'_> {
    fn free_symbols_hit(&self, v: &Val) -> bool {
        if self.ignore.is_empty() {
            return false;
        }
        let mut stack = vec![v.clone()];
        while let Some(v) = stack.pop() {
            match v {
                Val::E(e) => {
                    let fs = self.ctx.free_symbols(&e);
                    if self.ignore.iter().any(|i| fs.contains(i)) {
                        return true;
                    }
                }
                Val::U(u) => stack.extend(self.opt.unevals[u].args.iter().cloned()),
            }
        }
        false
    }

    /// `_find_repeated`.
    fn find(&mut self, v: &Val) -> Result<()> {
        if let Val::E(e) = v {
            if is_rootof(e) {
                return Ok(());
            }
            if is_atom(e)
                || is_order(e)
                || matches!(
                    class(e),
                    Some(MatClass::MatrixSymbol | MatClass::MatrixElement)
                )
            {
                if let Node::Symbol(s) = e.node() {
                    self.excluded.insert(s.name().to_string());
                }
                return Ok(());
            }
            if let Some(items) = iterable_items(e) {
                for i in items {
                    nested(|| self.find(&Val::E(i)))??;
                }
                return Ok(());
            }
        }
        if self.seen.contains(v) && !self.free_symbols_hit(v) {
            self.to_eliminate.insert(v.clone());
            return Ok(());
        }
        if !self.seen.insert(v.clone()) && !self.seen_again.insert(v.clone()) {
            return Ok(());
        }
        let target = match v {
            Val::E(e) => self.opt.subs.get(e).cloned().unwrap_or_else(|| v.clone()),
            Val::U(_) => v.clone(),
        };
        for a in self.opt.args(&target) {
            nested(|| self.find(&a))??;
        }
        Ok(())
    }

    /// The arguments of `target` in the order `_rebuild` visits them.
    fn rebuild_args(&self, target: &Val) -> Result<Vec<Val>> {
        let Val::E(e) = target else {
            return Ok(self.opt.args(target));
        };
        if !self.canonical {
            return Ok(self.opt.args(target));
        }
        let args = if is_mul(e) {
            let (mut c, nc) = mul_args_cnc(self.ctx, e)?;
            if c.len() == 1 && c[0].is_one() {
                nc
            } else {
                ordered(&mut c);
                c.extend(nc);
                c
            }
        } else if is_add(e) {
            let mut a = if matches!(e.node(), Node::Add(_)) {
                sympy_args(e)
            } else {
                e.args().to_vec()
            };
            ordered(&mut a);
            a
        } else {
            return Ok(self.opt.args(target));
        };
        Ok(args.into_iter().map(Val::E).collect())
    }

    /// Whether a part can change places with the other factors of a product. Its
    /// symbol must be able to do the same.
    fn commutes(&self, part: &Val) -> bool {
        match part {
            Val::E(e) => ask(e, Fact::Commutative) != Some(false),
            Val::U(u) => self.opt.unevals[*u].args.iter().all(|a| self.commutes(a)),
        }
    }

    /// `_rebuild`.
    fn rebuild(
        &mut self,
        v: &Val,
        symbols: &mut dyn FnMut() -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        if let Val::E(e) = v {
            if e.args().is_empty() {
                return Ok(e.clone());
            }
            if iterable_items(e).is_some() {
                let mut new_args = Vec::with_capacity(e.args().len());
                for a in e.args() {
                    new_args.push(nested(|| self.rebuild(&Val::E(a.clone()), symbols))??);
                }
                return self.ctx.rebuild(e.node(), new_args);
            }
        }
        if let Some(s) = self.subs.get(v).or_else(|| self.kept.get(v)) {
            return Ok(s.clone());
        }
        let target = match v {
            Val::E(e) => self.opt.subs.get(e).cloned().unwrap_or_else(|| v.clone()),
            Val::U(_) => v.clone(),
        };
        let args = self.rebuild_args(&target)?;
        let mut new_args = Vec::with_capacity(args.len());
        for a in &args {
            new_args.push(nested(|| self.rebuild(a, symbols))??);
        }
        let new_expr = match &target {
            Val::E(t)
                if args
                    .iter()
                    .zip(&new_args)
                    .all(|(a, n)| *a == Val::E(n.clone())) =>
            {
                t.clone()
            }
            _ => self.opt.build(self.ctx, &target, new_args)?,
        };
        if !self.to_eliminate.contains(v) {
            if self.seen_again.contains(v) {
                self.kept.insert(v.clone(), new_expr.clone());
            }
            return Ok(new_expr);
        }
        let sym = loop {
            match symbols()? {
                None => {
                    return Err(Error::InvalidArgument(
                        "Symbols iterator ran out of symbols.".into(),
                    ));
                }
                Some(s) => {
                    if let Node::Symbol(n) = s.node() {
                        if self.excluded.contains(n.name()) {
                            continue;
                        }
                    }
                    break s;
                }
            }
        };
        let sym = match v {
            Val::E(e) if is_matrix(e) => {
                let (rows, cols) = bela_matrices::shape(e)?;
                let name = match sym.node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => return Err(Error::Type("cse symbols must be Symbols".into())),
                };
                bela_matrices::expressions::matexpr::symbol(
                    self.ctx,
                    &self.ctx.str_atom(&name),
                    &rows,
                    &cols,
                )?
            }
            _ if !self.commutes(v) => {
                let Node::Symbol(s) = sym.node() else {
                    return Err(Error::Type("cse symbols must be Symbols".into()));
                };
                let given = [(Fact::Commutative, false)];
                if s.dummy_index().is_some() {
                    self.ctx.dummy(Some(s.name()), &given, None)?
                } else {
                    self.ctx.symbol_with(s.name(), &given)?
                }
            }
            _ => sym,
        };
        self.subs.insert(v.clone(), sym.clone());
        self.replacements.push((sym.clone(), new_expr));
        Ok(sym)
    }
}

/// SymPy's `tree_cse(exprs, symbols, opt_subs, order, ignore)`: the
/// replacements `(symbol, expr)`, in order, and the reduced expressions.
pub fn tree_cse(
    exprs: &[Expr],
    symbols: &mut dyn FnMut() -> Result<Option<Expr>>,
    opt: &Opt,
    canonical: bool,
    ignore: &[Expr],
) -> Result<(Replacements, Vec<Expr>)> {
    let Some(first) = exprs.first() else {
        return Ok((Vec::new(), Vec::new()));
    };
    let ctx = first.context();
    let mut t = Tree {
        ctx: &ctx,
        opt,
        ignore,
        canonical,
        to_eliminate: HashSet::new(),
        seen: HashSet::new(),
        seen_again: HashSet::new(),
        kept: HashMap::new(),
        excluded: HashSet::new(),
        subs: HashMap::new(),
        replacements: Vec::new(),
    };
    for e in exprs {
        t.find(&Val::E(e.clone()))?;
    }
    let reduced = exprs
        .iter()
        .map(|e| t.rebuild(&Val::E(e.clone()), symbols))
        .collect::<Result<Vec<_>>>()?;
    Ok((t.replacements, reduced))
}
