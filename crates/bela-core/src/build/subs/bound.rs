//! Canonical renaming of bound variables (`Basic.as_dummy`).
use super::binder::{Binder, fresh, rename_own, replace};
use crate::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::{ExprMap, ExprSet};

/// A subtree without any binding may be shared arbitrarily deeply. Keep it
/// interned instead of expanding every DAG occurrence during freshening.
fn binding_ancestors(nodes: &[Expr]) -> ExprSet {
    let mut result = ExprSet::default();
    for n in nodes {
        if super::freeargs::has_bound_symbols(n) || n.args().iter().any(|a| result.contains(a)) {
            result.insert(n.clone());
        }
    }
    result
}

impl Context {
    /// `e.as_dummy()`: rename bound symbols without capturing free ones.
    pub fn as_dummy(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        if let Node::Symbol(s) = e.node() {
            let given = if crate::assume::commutes(e) {
                vec![]
            } else {
                vec![(crate::assume::Fact::Commutative, false)]
            };
            return self.dummy(Some(s.name()), &given, None);
        }
        self.basic_as_dummy(e)
    }

    /// The base Basic method, without Symbol's standalone-Dummy override.
    pub fn basic_as_dummy(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        let (fresh, restore) = self.bound_dummies(e)?;
        if restore.is_empty() {
            return Ok(fresh);
        }
        let mut canonical = ExprMap::default();
        let ancestors =
            binding_ancestors(&crate::traverse::post_order(std::slice::from_ref(&fresh)));
        self.assign_bound_names(&fresh, &restore, &mut canonical, &[], &ancestors)?;
        replace(&fresh, &canonical)
    }

    /// Give each binding occurrence a unique identity before renaming it.
    /// Do not memoize by Expr: an interned subtree can occur at different
    /// lexical depths and must not share a temporary binding across them.
    fn bound_dummies(&self, e: &Expr) -> Result<(Expr, ExprMap<Expr>)> {
        let mut restore = ExprMap::default();
        let nodes = crate::traverse::post_order(std::slice::from_ref(e));
        if !nodes.iter().any(|n| matches!(n.node(), Node::Symbol(_))) {
            return Ok((e.clone(), restore));
        }
        let ancestors = binding_ancestors(&nodes);
        let fresh = self.freshen_bound(e, &mut restore, &ancestors)?;
        Ok((fresh, restore))
    }

    fn freshen_bound(
        &self,
        e: &Expr,
        restore: &mut ExprMap<Expr>,
        ancestors: &ExprSet,
    ) -> Result<Expr> {
        if !ancestors.contains(e) {
            return Ok(e.clone());
        }
        crate::recursion::nested(|| {
            let args = e
                .args()
                .iter()
                .map(|a| self.freshen_bound(a, restore, ancestors))
                .collect::<Result<Vec<_>>>()?;
            let rebuilt = if args.as_slice() == e.args() {
                e.clone()
            } else {
                self.rebuild(e.node(), args)?
            };
            self.freshen_binding(&rebuilt, restore)
        })?
    }

    fn assign_bound_names(
        &self,
        e: &Expr,
        temporary: &ExprMap<Expr>,
        canonical: &mut ExprMap<Expr>,
        inherited: &[String],
        ancestors: &ExprSet,
    ) -> Result<()> {
        if !ancestors.contains(e) {
            return Ok(());
        }
        crate::recursion::nested(|| {
            let mut used = inherited.to_vec();
            let names: Vec<_> = self
                .free_symbols(e)
                .into_iter()
                .filter_map(|s| {
                    if let Node::Symbol(symbol) = s.node() {
                        Some(symbol.name().to_owned())
                    } else {
                        None
                    }
                })
                .collect();
            for b in self.bound_variables(e)? {
                if !temporary.contains_key(&b) || canonical.contains_key(&b) {
                    continue;
                }
                let mut i = 0;
                let name = loop {
                    let name = format!("_{i}");
                    if !used.contains(&name) && !names.contains(&name) {
                        break name;
                    }
                    i += 1;
                };
                canonical.insert(b, self.symbol(&name));
                used.push(name);
            }
            for a in e.args() {
                self.assign_bound_names(a, temporary, canonical, &used, ancestors)?;
            }
            Ok(())
        })?
    }

    /// The variables `e` itself binds (not those of nested binders).
    pub(crate) fn bound_variables(&self, e: &Expr) -> Result<Vec<Expr>> {
        Ok(match e.node() {
            Node::Compound(Compound::ConditionSet, a) => {
                crate::build::set_support::flat_symbols(&a[0])
            }
            Node::Compound(Compound::Lambda | Compound::IdentityFunction, _) => {
                self.lambda_variables(e)?
            }
            Node::Compound(Compound::Subs, a) => a[1].args().to_vec(),
            Node::Opaque(class, _) if class.has(crate::opaque::hooks::BOUND_SYMBOLS) => {
                class.def().bound_symbols(e).unwrap_or_default()
            }
            Node::Compound(kind, a) if kind.has_limits() => a[1..]
                .iter()
                .filter(|l| l.args().len() != 1)
                .map(|l| l.args()[0].clone())
                .collect(),
            _ => vec![],
        })
    }

    fn freshen_binding(&self, e: &Expr, restore: &mut ExprMap<Expr>) -> Result<Expr> {
        let bound = self.bound_variables(e)?;
        let Some(binder) = Binder::of(e)?.filter(|_| !bound.is_empty()) else {
            return Ok(e.clone());
        };
        let mut dummies = ExprMap::default();
        for b in &bound {
            if !dummies.contains_key(b) {
                dummies.insert(b.clone(), fresh(b)?);
            }
        }
        if let Node::Compound(Compound::Subs, a) = e.node() {
            let free = self.free_symbols(e);
            // SymPy's `replace` keeps a node its renaming leaves equal. A
            // `Subs` compares by its canonical form (`_hashable_content`: the
            // expression with the variables replaced by symbols named after
            // the points, and the variables absent from the expression), so
            // one whose points hold no variable and whose variables all occur
            // in its expression is kept as it is.
            if !bound.iter().any(|b| free.contains(b))
                && bound.iter().all(|v| crate::traverse::has(&a[0], v))
            {
                return Ok(e.clone());
            }
            // `Subs._eval_subs` takes a new symbol for a neutral one, and
            // renames a point that holds the variable too.
            let renamed = replace(e, &dummies)?;
            remember(restore, dummies);
            return Ok(renamed);
        }
        let to: Vec<_> = (binder.names.iter().enumerate())
            .filter(|(_, n)| !n.is_point())
            .filter_map(|(i, n)| Some((i, dummies.get(&n.symbol)?.clone())))
            .collect();
        let renamed = rename_own(e, &binder, &to)?;
        remember(restore, dummies);
        Ok(renamed)
    }
}

/// Record which variable each dummy stands for.
fn remember(restore: &mut ExprMap<Expr>, dummies: ExprMap<Expr>) {
    restore.extend(dummies.into_iter().map(|(b, dummy)| (dummy, b)));
}

#[cfg(test)]
#[path = "bound/tests.rs"]
mod tests;
