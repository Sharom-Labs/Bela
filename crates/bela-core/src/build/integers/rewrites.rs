use super::*;

impl Context {
    // -- rewrites -----------------------------------------------------------

    /// `e.rewrite(*sources, target)` for `target` one of `floor`, `ceiling`
    /// and `frac`, as `Basic.rewrite` does it: every node is rebuilt (with
    /// `deep`, after its arguments), and those of a class in `sources` (any
    /// class when empty) with a rule for the target are rewritten.
    pub fn rewrite_round(&self, e: &Expr, target: Func, deep: bool, sources: &[Func]) -> Expr {
        let one =
            |n: &Expr, args: Vec<Expr>| match self.rewrite_round_node(n, &args, target, sources) {
                Some(r) => r,
                None if args.is_empty() => n.clone(),
                None => self.rebuild(n.node(), args).unwrap_or_else(|_| n.clone()),
            };
        if !deep {
            return one(e, e.args().to_vec());
        }
        let mut memo: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        for n in crate::traverse::post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
            let r = one(&n, args);
            memo.insert(n, r);
        }
        memo[e].clone()
    }

    /// The `_eval_rewrite_as_<target>` of a node for `target` one of
    /// `floor`, `ceiling` and `frac`, given its (rewritten) arguments.
    pub(crate) fn rewrite_round_node_pub(
        &self,
        n: &Expr,
        args: &[Expr],
        target: Func,
    ) -> Option<Expr> {
        self.rewrite_round_node(n, args, target, &[])
    }

    /// The `_eval_rewrite_as_<target>` of a node, given its (rewritten)
    /// arguments.
    fn rewrite_round_node(
        &self,
        n: &Expr,
        args: &[Expr],
        target: Func,
        sources: &[Func],
    ) -> Option<Expr> {
        let Node::Func(f, _) = n.node() else {
            return None;
        };
        if !sources.is_empty() && !sources.contains(f) {
            return None;
        }
        let a = args.first()?;
        Some(match (f, target) {
            (Func::Floor, Func::Ceiling) => self.neg_(&self.round_(true, self.neg_(a))),
            (Func::Floor, Func::Frac) => self.sub_(a, &self.func_(Func::Frac, vec![a.clone()])),
            (Func::Ceiling, Func::Floor) => self.neg_(&self.round_(false, self.neg_(a))),
            (Func::Ceiling, Func::Frac) => {
                self.add_(vec![a.clone(), self.func_(Func::Frac, vec![self.neg_(a)])])
            }
            (Func::Frac, Func::Floor) => self.sub_(a, &self.round_(false, a.clone())),
            (Func::Frac, Func::Ceiling) => {
                self.add_(vec![a.clone(), self.round_(true, self.neg_(a))])
            }
            (Func::Mod, Func::Floor) => {
                let b = &args[1];
                let fl = self.round_(false, self.div_(a, b));
                self.sub_(a, &self.mul_(vec![b.clone(), fl]))
            }
            _ => return None,
        })
    }
}
