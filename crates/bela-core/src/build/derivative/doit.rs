//! Evaluation of unevaluated objects, with class-specific traversal.

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::ExprMap;

impl Context {
    /// `e.doit()`: evaluate the unevaluated objects in `e`, innermost first.
    pub fn doit(&self, e: &Expr) -> Result<Expr> {
        crate::recursion::nested(|| self.doit_guarded(e))?
    }

    fn doit_guarded(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        let mut memo: ExprMap<Expr> = ExprMap::default();
        let mut pending = vec![(e.clone(), false)];
        while let Some((n, expanded)) = pending.pop() {
            if memo.contains_key(&n) {
                continue;
            }
            // Subs must control which derivatives are evaluated and when.
            // Walking its children first can repeatedly differentiate the
            // placeholder before substituting its point, making fresh Subs
            // nodes forever instead of reaching Subs.doit's fixed point.
            if matches!(n.node(), Node::Compound(Compound::Subs, _)) {
                let r = self.subs_doit(&n)?;
                memo.insert(n, r);
                continue;
            }
            // `Derivative.doit` evaluates its expression itself and compares
            // the result with the derivative as it was: comparing with one
            // rebuilt from evaluated arguments never reaches the fixed point
            // when evaluation alternates two forms (`-8*(13*x + 1)`).
            if matches!(n.node(), Node::Compound(Compound::Derivative, _)) {
                let r = self.derivative_doit(&n)?;
                memo.insert(n, r);
                continue;
            }
            // `Inverse.doit(inv_expand=False)` is the inverse as it is.
            if crate::ext::operations::of(&n).is_some_and(|f| f.doit_skip_children(&n)) {
                memo.insert(n.clone(), n);
                continue;
            }
            if !expanded {
                pending.push((n.clone(), true));
                pending.extend(n.args().iter().rev().map(|a| (a.clone(), false)));
                continue;
            }
            let args: Vec<Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
            let r = match n.node() {
                Node::Compound(Compound::Ext(h), _)
                    if h.has(crate::ext::flags::DOIT)
                        && let Some(r) =
                            crate::ext::family(h.family).doit(self, &n, args.clone()) =>
                {
                    r?
                }
                Node::Compound(Compound::Limit, _) => {
                    let rebuilt = self.rebuild_raw(n.node(), args);
                    self.limit_doit(&rebuilt, true)?
                }
                Node::Compound(Compound::RootSum, _) => {
                    crate::ext::polys::polys().rootsum_doit(self, &n)?
                }
                // ImageSet.doit: the image computed, when it can be.
                Node::Compound(Compound::ImageSet, _) => {
                    let rebuilt = self.rebuild(n.node(), args)?;
                    if crate::set_node::is_imageset(&rebuilt) {
                        self.imageset_doit(&rebuilt)?
                    } else {
                        rebuilt
                    }
                }
                // UnevaluatedExpr.doit: its argument, done.
                Node::Compound(Compound::UnevaluatedExpr, _) => args[0].clone(),
                // A matrix class's own doit, its arguments done.
                // Sum.doit and Product.doit evaluate their function
                // themselves (and leave the limits alone).
                Node::Compound(k, _) if k.has_limits() => self.limits_doit(&n, true)?,
                // Piecewise.doit: an expression whose doit is this very
                // Piecewise is kept as it is.
                Node::Func(Func::Piecewise, pairs) => {
                    let mut new = Vec::with_capacity(pairs.len());
                    for pair in pairs.iter() {
                        let (e, c) = (&pair.args()[0], &pair.args()[1]);
                        let ne = memo[e].clone();
                        let e2 = if ne == n { e.clone() } else { ne };
                        new.push(self.rebuild(pair.node(), vec![e2, memo[c].clone()])?);
                    }
                    self.rebuild(n.node(), new)?
                }
                // The functions with a doit of their own: beta.doit,
                // LeviCivita.doit and sign.doit.
                Node::Func(Func::Beta, _) => {
                    let rebuilt = self.rebuild(n.node(), args.clone())?;
                    if matches!(rebuilt.node(), Node::Func(Func::Beta, _)) {
                        match self.special_fn_doit(Func::Beta, &n, &args) {
                            Some(r) => r?,
                            None => rebuilt,
                        }
                    } else {
                        rebuilt
                    }
                }
                Node::Func(Func::LeviCivita, _) => {
                    let rebuilt = self.rebuild(n.node(), args)?;
                    if matches!(rebuilt.node(), Node::Func(Func::LeviCivita, _)) {
                        match self.special_fn_doit(Func::LeviCivita, &rebuilt, &[]) {
                            Some(r) => r?,
                            None => rebuilt,
                        }
                    } else {
                        rebuilt
                    }
                }
                Node::Func(Func::Sign, _) => {
                    let s = self.rebuild(n.node(), args)?;
                    let x = &n.args()[0];
                    if s == n && facts(x).zero() == Some(false) {
                        self.div_(x, &self.func_(Func::Abs, vec![x.clone()]))
                    } else {
                        s
                    }
                }
                Node::Apply(head, _)
                    if let Some(result) = head.def().and_then(|f| f.doit(self, &args)) =>
                {
                    result?
                }
                Node::Number(_) | Node::Symbol(_) | Node::Special(_) => n.clone(),
                // `Atom.doit()` is the atom (a `Permutation` keeps its
                // array form as an argument).
                Node::Opaque(c, _) if c.is_atom() => n.clone(),
                Node::Opaque(c, _) if let Some(ext) = c.ext() => ext.doit(self, &n, args)?,
                Node::Compound(k, _) if k.is_vector() => {
                    crate::ext::native_vector::doit_node(self, &n, *k, args)?
                }
                _ => self.rebuild(n.node(), args)?,
            };
            memo.insert(n, r);
        }
        Ok(memo.remove(e).expect("root visited"))
    }
}
