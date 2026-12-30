use super::*;
use crate::build::subs::Symbols;
use crate::per_node::PerNode;

/// Which results [`Context::replace_walk`] uses again for another occurrence
/// of the same node.
enum Reuse {
    /// None: `f` may keep state.
    Never,
    /// Those that depend on the node alone ([`PerNode::keep_pure`]).
    Pure(PerNode<Expr>),
    /// All of them.
    Always(PerNode<Expr>),
}

impl Context {
    /// `e.subs(d)` for a dict `d` (as `replace` applies a match): the
    /// pairs ordered as SymPy orders an unordered collection, with those
    /// giving `nan` or an infinity first.
    pub fn subs_dict(&self, e: &Expr, d: &[(Expr, Expr)]) -> Result<Expr> {
        self.subs_dict_meaning(e, d, |_, _| Ok(Symbols::Free))
    }

    /// [`Self::put_back`] of several placeholders, in the order of
    /// [`Self::subs_dict`].
    pub fn put_back_dict(&self, e: &Expr, d: &[(Expr, Expr)]) -> Result<Expr> {
        self.subs_dict_meaning(e, d, |_, _| Ok(Symbols::InPlace))
    }

    /// The template `value` filled in with what the pattern variables of
    /// `query` matched. What was matched inside a binder of `query` mentions
    /// its variable, and goes back into the template's binder of the same
    /// variable: `Integral(a_, (x, 0, 1))` with `a_ = f(x)` fills
    /// `Integral(a_**2, (x, 0, 1))` as `Integral(f(x)**2, (x, 0, 1))`.
    pub fn fill_template(
        &self,
        value: &Expr,
        query: &Expr,
        matched: &[(Expr, Expr)],
    ) -> Result<Expr> {
        // No pattern here has a binder, as a rule.
        let mut inside: Option<Vec<(Expr, Vec<Expr>)>> = None;
        self.subs_dict_meaning(value, matched, |old, new| {
            if inside.is_none() {
                let mut found = vec![];
                for n in crate::traverse::post_order(std::slice::from_ref(query)) {
                    if crate::build::binder::may_bind(&n) {
                        let names = crate::build::binder::bound_names(&n)?;
                        found.push((n, names));
                    }
                }
                inside = Some(found);
            }
            let here = inside.iter().flatten().any(|(binder, names)| {
                crate::traverse::has_node(binder, |n| n == old)
                    && names.iter().any(|v| self.free_symbols(new).contains(v))
            });
            Ok(if here {
                Symbols::InPlace
            } else {
                Symbols::Free
            })
        })
    }

    fn subs_dict_meaning(
        &self,
        e: &Expr,
        d: &[(Expr, Expr)],
        mut meaning: impl FnMut(&Expr, &Expr) -> Result<Symbols>,
    ) -> Result<Expr> {
        let mut seq: Vec<(Expr, Expr)> = d.iter().filter(|(o, n)| o != n).cloned().collect();
        seq.sort_by(|(a, _), (b, _)| {
            node_count(b)
                .partial_cmp(&node_count(a))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| sort_key(a).cmp(&sort_key(b)))
        });
        let illegal = |n: &Expr| {
            matches!(
                n.node(),
                Node::Special(
                    Special::NaN
                        | Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                )
            )
        };
        let (mut first, rest): (Vec<_>, Vec<_>) = seq.into_iter().partition(|(_, n)| illegal(n));
        first.extend(rest);
        let mut rv = e.clone();
        for (o, n) in &first {
            let symbols = meaning(o, n)?;
            rv = self.subs_meaning(&rv, o, n, symbols)?;
        }
        Ok(rv)
    }

    /// The traversal of `Basic.replace`: apply `f` to the arguments (in
    /// SymPy's order), rebuild, then apply `f` to the result. `f` returns
    /// the replacement, or `None` to keep the expression. With
    /// `simultaneous`, a node rebuilt into one of its own (changed)
    /// arguments isn't targeted again.
    ///
    /// The answer of `f` may depend only on its argument: each distinct node
    /// is walked once, so the cost is the size of the expression DAG rather
    /// than of its tree. For an `f` that keeps state (a caller's function),
    /// use [`Context::replace_walk_each`].
    pub fn replace_walk(
        &self,
        e: &Expr,
        simultaneous: bool,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        self.replace_walk_in(e, simultaneous, f, &mut Reuse::Pure(PerNode::default()))
    }

    /// [`Context::replace_walk`] visiting every occurrence of a shared
    /// subexpression, as SymPy's `walk` does.
    pub fn replace_walk_each(
        &self,
        e: &Expr,
        simultaneous: bool,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        self.replace_walk_in(e, simultaneous, f, &mut Reuse::Never)
    }

    /// [`Context::replace_walk`] for an `f` that answers the same each time
    /// also for the instances of user classes.
    pub fn replace_walk_shared(
        &self,
        e: &Expr,
        simultaneous: bool,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        self.replace_walk_in(e, simultaneous, f, &mut Reuse::Always(PerNode::default()))
    }

    fn replace_walk_in(
        &self,
        e: &Expr,
        simultaneous: bool,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
        reuse: &mut Reuse,
    ) -> Result<Expr> {
        if let Reuse::Pure(known) | Reuse::Always(known) = reuse
            && let Some(done) = known.get(e)
        {
            return Ok(done);
        }
        let dummies = crate::expr::dummy_count();
        let rv = crate::recursion::nested(|| self.replace_walk_node(e, simultaneous, f, reuse))??;
        match reuse {
            Reuse::Never => {}
            Reuse::Pure(known) => known.keep_pure(e, &rv, dummies),
            Reuse::Always(known) => known.keep(e, &rv),
        }
        Ok(rv)
    }

    fn replace_walk_node(
        &self,
        e: &Expr,
        simultaneous: bool,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
        reuse: &mut Reuse,
    ) -> Result<Expr> {
        let entries = crate::matrix_node::entries(e);
        let is_matrix = entries.is_some();
        let args = entries.unwrap_or_else(|| sympy_args(e));
        let mut rv = e.clone();
        if !args.is_empty() {
            let newargs = args
                .iter()
                .map(|a| self.replace_walk_in(a, simultaneous, f, reuse))
                .collect::<Result<Vec<_>>>()?;
            if args != newargs {
                rv = if is_matrix {
                    crate::matrix_node::with_entries(self, e, newargs.clone())?
                } else {
                    self.rebuild(e.node(), newargs.clone())?
                };
                if simultaneous {
                    // if rv is something that was already matched (that was
                    // changed) then skip applying f again
                    if args.iter().zip(&newargs).any(|(a, n)| rv == *a && a != n) {
                        return Ok(rv);
                    }
                }
            }
        }
        if let Some(v) = f(&rv)? {
            rv = v;
        }
        Ok(rv)
    }

    /// `e.replace(query, value, map=True, simultaneous, exact)` for a
    /// pattern `query` and an expression `value`: the result and the
    /// mapping `{old: new}` of the changes made.
    pub fn replace_pattern(
        &self,
        e: &Expr,
        query: &Expr,
        value: &Expr,
        exact: Option<bool>,
        simultaneous: bool,
    ) -> Result<(Expr, Vec<(Expr, Expr)>)> {
        self.check_all([e, query, value])?;
        let exact = exact.unwrap_or_else(|| self.replace_exact_default(query));
        let mut mapping: Vec<(Expr, Expr)> = vec![];
        take_match_error();
        let rv = self.replace_walk_shared(e, simultaneous, &mut |x: &Expr| {
            let result = self.matches(query, x, &Repl::default(), false);
            if let Some(err) = take_match_error() {
                return Err(err);
            }
            let Some(result) = result else {
                return Ok(None);
            };
            if exact && result.0.iter().any(|(_, v)| !truthy(v)) {
                return Ok(None);
            }
            let v = self.fill_template(value, query, &result.0)?;
            if v == *x {
                return Ok(None);
            }
            match mapping.iter_mut().find(|(k, _)| k == x) {
                Some(entry) => entry.1 = v.clone(),
                None => mapping.push((x.clone(), v.clone())),
            }
            Ok(Some(v))
        })?;
        Ok((rv, mapping))
    }

    /// `replace`'s default `exact`: whether the pattern has more than one
    /// `Wild`.
    pub fn replace_exact_default(&self, query: &Expr) -> bool {
        post_order(std::slice::from_ref(query))
            .iter()
            .filter(|n| matches!(n.node(), Node::Symbol(s) if s.is_wild()))
            .count()
            > 1
    }
}
