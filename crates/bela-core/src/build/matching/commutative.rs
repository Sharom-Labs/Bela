use super::*;

impl Context {
    /// `AssocOp._matches_commutative`, for an `Add` or `Mul` pattern.
    pub(super) fn matches_commutative(
        &self,
        pat: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Option<Repl> {
        let is_add = matches!(pat.node(), Node::Add(_));
        if !is_expr(expr) {
            return None;
        }
        if pat == expr {
            return Some(repl.clone());
        }
        if let Some(d) = self.matches_simple(pat, expr, repl, is_add) {
            return Some(d);
        }
        // eliminate exact part from pattern: (2+a+w1+w2).matches(expr) ->
        // (w1+w2).matches(expr-a-2)
        let (mut wild_part, mut exact_part) = (vec![], vec![]);
        for p in sympy_args(pat) {
            if has_wild(&p) && !has_subexpr(expr, &p) {
                wild_part.push(p);
            } else {
                exact_part.push(p);
            }
        }
        if exact_part.is_empty() {
            ordered(&mut wild_part);
            if is_add {
                self.sort_by_coeff(&mut wild_part);
            }
        } else {
            let exact = self.new_rawargs(is_add, exact_part);
            let free = self.free_symbols(expr);
            if !free.is_empty() && self.free_symbols(&exact).iter().any(|s| !free.contains(s)) {
                // there are symbols in the exact part that are not in the
                // expr; but if there are no free symbols, let the matching
                // continue
                return None;
            }
            let newexpr = if is_add {
                self.add_combine_inverse(expr, &exact)
            } else {
                self.mul_combine_inverse(expr, &exact)
            };
            if !old && matches!(expr.node(), Node::Add(_) | Node::Mul(_)) {
                let mut check = newexpr.clone();
                if self.coeff_isneg(&check) {
                    check = self.neg_(&check);
                }
                if self.count_ops(&check) > self.count_ops(expr) {
                    return None;
                }
            }
            let newpattern = self.new_rawargs(is_add, wild_part);
            return self.matches(&newpattern, &newexpr, repl, false);
        }

        // now to real work ;)
        let identity = if is_add { self.zero() } else { self.one() };
        let mut expr = expr.clone();
        let mut i = 0;
        let mut saw: Vec<Expr> = vec![];
        while !saw.contains(&expr) {
            saw.push(expr.clone());
            let mut args = if is_add {
                self.make_add_args(&expr)
            } else {
                self.make_mul_args(&expr)
            };
            ordered(&mut args);
            if is_add && matches!(expr.node(), Node::Add(_)) {
                self.sort_by_coeff(&mut args);
            }
            let expr_list: Vec<Expr> = std::iter::once(identity.clone()).chain(args).collect();
            for last_op in expr_list.iter().rev() {
                for w in wild_part.iter().rev() {
                    if let Some(d1) = self.matches(w, last_op, repl, false) {
                        let Some(p) = xrep(pat, &d1) else {
                            continue;
                        };
                        if let Some(d2) = self.matches(&p, &expr, &d1, false) {
                            return Some(d2);
                        }
                    }
                }
            }
            if i == 0 {
                if !is_add {
                    // make e**i look like Mul
                    if let Node::Pow([b, x]) = expr.node() {
                        if matches!(x.as_number(), Some(Number::Integer(_))) {
                            let parts = if x.as_number().unwrap().is_positive() {
                                vec![b.clone(), self.pow_(b, &self.sub_(x, &self.one()))]
                            } else {
                                vec![
                                    self.div_(&self.one(), b),
                                    self.pow_(b, &self.add_(vec![x.clone(), self.one()])),
                                ]
                            };
                            expr = self.ordered_assoc(parts, Node::Mul, 1);
                            i += 1;
                            continue;
                        }
                    }
                } else {
                    // make i*e look like Add
                    let (c, e) = self.as_coeff_mul(&expr);
                    let c = c.expr(self);
                    let one = self.one();
                    let abs_c = self.func_(Func::Abs, vec![c.clone()]);
                    if self.is_gt(&abs_c, &one) == Some(true) {
                        let parts = if self.is_gt(&c, &self.zero()) == Some(true) {
                            vec![e.clone(), self.mul_(vec![self.sub_(&c, &one), e.clone()])]
                        } else {
                            vec![
                                self.neg_(&e),
                                self.mul_(vec![self.add_(vec![c.clone(), one]), e.clone()]),
                            ]
                        };
                        expr = self.ordered_assoc(parts, Node::Add, 0);
                        i += 1;
                        continue;
                    }
                    // try collection on non-Wild symbols
                    let was = expr.clone();
                    let mut did: Vec<Expr> = vec![];
                    for w in wild_part.iter().rev() {
                        // `c, w = w.as_coeff_mul(Wild)`
                        let c: Vec<Expr> = match w.node() {
                            Node::Mul(_) => {
                                sympy_args(w).into_iter().filter(|a| !has_wild(a)).collect()
                            }
                            _ if has_wild(w) => vec![],
                            _ => vec![w.clone()],
                        };
                        let mut free: Vec<Expr> = vec![];
                        for a in &c {
                            for s in self.free_symbols(a) {
                                if !did.contains(&s) && !free.contains(&s) {
                                    free.push(s);
                                }
                            }
                        }
                        if !free.is_empty() {
                            ordered(&mut free);
                            did.extend(free.iter().cloned());
                            if let Ok(Ok(x)) = self.collect(&expr, &free, true, Some(false)) {
                                expr = x;
                            }
                        }
                    }
                    if expr != was {
                        continue;
                    }
                }
            }
            break;
        }
        None
    }

    /// `Add._matches_simple` and `Mul._matches_simple`.
    fn matches_simple(&self, pat: &Expr, expr: &Expr, repl: &Repl, is_add: bool) -> Option<Repl> {
        let args = sympy_args(pat);
        let (coeff, terms): (Option<Expr>, Vec<Expr>) = match args.first() {
            // `as_coeff_add` splits off a Rational; `as_coeff_Mul` any
            // Number.
            Some(a)
                if (is_add
                    && matches!(
                        a.as_number(),
                        Some(Number::Integer(_) | Number::Rational(_))
                    ))
                    || (!is_add && is_number(a)) =>
            {
                (Some(a.clone()), args[1..].to_vec())
            }
            _ => (None, args),
        };
        if terms.len() != 1 {
            return None;
        }
        if is_add {
            // handle (w+3).matches('x+5') -> {w: x+2}
            let e = match &coeff {
                Some(c) => self.sub_(expr, c),
                None => expr.clone(),
            };
            self.matches(&terms[0], &e, repl, false)
        } else {
            // handle (w*3).matches('x*5') -> {w: x*5/3}
            let c = coeff.unwrap_or_else(|| self.one());
            let e = self.mul_combine_inverse(expr, &c);
            self.matches(&terms[0], &e, repl, false)
        }
    }

    /// `self._new_rawargs(*args)` for an `Add` or `Mul`.
    fn new_rawargs(&self, is_add: bool, args: Vec<Expr>) -> Expr {
        if is_add {
            self.raw_add(args)
        } else {
            self.raw_mul(args)
        }
    }

    /// The stable sort of `_matches_commutative` that puts the terms with
    /// a leading number in order of it (other terms count as 0).
    fn sort_by_coeff(&self, v: &mut [Expr]) {
        let key = |x: &Expr| match x.node() {
            Node::Mul(_) => {
                let a = sympy_args(x).swap_remove(0);
                if is_number(&a) { a } else { self.zero() }
            }
            _ => self.zero(),
        };
        let mut keyed: Vec<(Expr, Expr)> = v.iter().map(|x| (key(x), x.clone())).collect();
        keyed.sort_by(|(a, _), (b, _)| {
            if self.is_lt(a, b) == Some(true) {
                std::cmp::Ordering::Less
            } else if self.is_lt(b, a) == Some(true) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        for (slot, (_, x)) in v.iter_mut().zip(keyed) {
            *slot = x;
        }
    }
}
