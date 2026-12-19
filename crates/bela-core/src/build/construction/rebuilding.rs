use super::*;

impl Context {
    /// Construct a node like `node` but with new arguments, evaluating it.
    pub fn rebuild(&self, node: &Node, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        let args = keep_unchanged(node, args);
        if matches!(node, Node::Func(Func::Meijerg, _)) {
            hyper_node::validate_meijerg_sequences(&args)?;
        }
        Ok(match node {
            Node::Add(_) => self.add_(args),
            Node::Mul(_) => self.mul_(args),
            Node::Pow(_) => self.pow_(&args[0], &args[1]),
            // `hyper(*args)` and `meijerg(*args)` go through `__new__`: their
            // parameters unpolarified and ordered.
            Node::Func(Func::Hyper, _)
                if args.len() == 3 && args[..2].iter().all(hyper_node::is_tuple_arg) =>
            {
                let (ap, bq) = (
                    hyper_node::tuple_items(&args[0]),
                    hyper_node::tuple_items(&args[1]),
                );
                return self.hyper_new(ap, bq, &args[2], true);
            }
            Node::Func(Func::Meijerg, _)
                if args.len() == 3 && args[..2].iter().all(hyper_node::is_tuple_arg) =>
            {
                let [an, ap, bm, bq] = hyper_node::meijerg_parts(&args);
                return self.meijerg_new(an, ap, bm, bq, &args[2], true);
            }
            Node::Func(f, original)
                if original.iter().any(Expr::has_units) || args.iter().any(Expr::has_units) =>
            {
                return self.func(*f, &args);
            }
            Node::Func(f, _) => self.func_(*f, args),
            Node::Apply(h, _) if h.native_declaration().is_some() => return self.apply(h, &args),
            Node::Apply(h, _) => self.apply_(h, args),
            Node::Opaque(c, old) => self.opaque_rebuild_from(c, old, args),
            // `cls(*args)` of an extension class: its family's constructor.
            Node::Compound(crate::Compound::Ext(h), old) => {
                let mut args = args;
                if h.has(crate::ext::flags::NATIVE_SYMBOL) && args.len() == 3 {
                    args.push(old[3].clone());
                }
                return crate::ext::family(h.family).rebuild(self, *h, args);
            }
            Node::Compound(k, _) if k.is_vector() => {
                return crate::ext::native_vector::rebuild(self, node, *k, args);
            }
            Node::Compound(k, _) if k.is_set() || *k == crate::expr::Compound::Contains => {
                return self.set_rebuild(*k, args);
            }
            Node::Compound(k, _) if k.is_boolean() => return self.logic_rebuild(*k, args),
            Node::Compound(crate::expr::Compound::Order, _) => return self.order_from_args(&args),
            Node::Compound(
                k @ (crate::expr::Compound::CRootOf
                | crate::expr::Compound::Poly
                | crate::expr::Compound::PurePoly
                | crate::expr::Compound::RootSum),
                _,
            ) => {
                return crate::ext::polys::polys().rebuild(self, *k, &args);
            }
            // `AccumBounds(min, max)` checks and evaluates its bounds.
            Node::Compound(crate::expr::Compound::AccumBounds, _) => {
                return self.accum_new(&args[0], &args[1]);
            }
            Node::Compound(crate::expr::Compound::Lambda, _) => {
                return self.lambda_new(&args[0], &args[1]);
            }
            Node::Compound(crate::expr::Compound::Subs, _) if args.len() == 3 => {
                self.subs_rebuild(args)
            }
            // Reconstruct through Derivative.__new__: denest, drop zero
            // counts, merge adjacent equal variables, and validate any
            // replacement of a differentiation variable.
            Node::Compound(crate::expr::Compound::Derivative, _) => {
                let vc = args[1..]
                    .iter()
                    .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                    .collect();
                return self.derivative_(&args[0], vc, false);
            }
            // ExprCondPair(e, c) folds a Piecewise out of the condition.
            Node::Compound(crate::expr::Compound::ExprCondPair, _) => {
                let c = self.expr_cond(&args[1])?;
                self.expr_cond_pair(&args[0], &c)
            }
            // `Sum(*args)` and `Product(*args)` go through `__new__`.
            Node::Compound(k, _) if k.has_limits() => {
                return self.limits_new_(*k, &args[0], args[1..].to_vec(), 1);
            }
            _ => self.rebuild_raw(node, args),
        })
    }

    /// `rebuild` for code that can't return an error: an error raised while
    /// evaluating the node (an invalid comparison, say) is deferred, to be
    /// raised when the result reaches the caller, and the node is built
    /// unevaluated.
    pub fn rebuild_or_defer(&self, node: &Node, args: Vec<Expr>) -> Expr {
        match self.rebuild(node, args.clone()) {
            Ok(e) => e,
            Err(err) => {
                defer_error(err);
                self.rebuild_raw(node, args)
            }
        }
    }
}
