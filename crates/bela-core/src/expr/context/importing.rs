use super::*;
use crate::error::Result;
use crate::hash::MixBuildHasher;
use std::collections::HashMap;

impl Context {
    /// Copy `e` from another context into this one, retaining its storage and state.
    pub fn import(&self, e: &Expr) -> Result<Expr> {
        if self.owns(e) {
            return Ok(e.clone());
        }
        let mut memo: HashMap<usize, Expr, MixBuildHasher> = HashMap::default();
        let mut stack = vec![(e.clone(), false)];
        while let Some((old, expanded)) = stack.pop() {
            if memo.contains_key(&old.id()) {
                continue;
            }
            if self.owns(&old) {
                memo.insert(old.id(), old);
                continue;
            }
            if !expanded {
                stack.push((old.clone(), true));
                for child in old.node().storage_args().iter().rev() {
                    if !memo.contains_key(&child.id()) {
                        stack.push((child.clone(), false));
                    }
                }
                continue;
            }
            let args: Vec<Expr> = old
                .node()
                .storage_args()
                .iter()
                .map(|child| memo[&child.id()].clone())
                .collect();
            let node = match old.node() {
                Node::Add(_) => Node::Add(args.into()),
                Node::Mul(_) => Node::Mul(args.into()),
                Node::Pow(_) => Node::Pow([args[0].clone(), args[1].clone()]),
                Node::Func(f, _) => Node::Func(*f, args.into()),
                Node::Apply(f, _) => Node::Apply(f.clone(), args.into()),
                Node::Compound(k, _) => Node::Compound(*k, args.into()),
                Node::Opaque(c, _) => Node::Opaque(c.clone(), args.into()),
                Node::Symbol(s) if s.declared_domain().is_some() => {
                    Node::Symbol(s.with_imported_declaration(args))
                }
                other => other.clone(),
            };
            let imported = self.intern_with(node, old.is_ordered(), old.assoc_state());
            let imported = if let Node::Symbol(s) = imported.node()
                && let Some(scripted) = s.scripted_name()
            {
                self.register_scripted_symbol(&scripted.source(None), imported.clone())?
            } else if let Some(name) = imported.native_symbol_name() {
                self.register_native_symbol(name, imported.clone())?
            } else {
                imported
            };
            memo.insert(old.id(), imported);
        }
        Ok(memo.remove(&e.id()).unwrap())
    }
}

#[cfg(test)]
mod tests;
