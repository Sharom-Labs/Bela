use super::*;

impl Context {
    /// `Mul._eval_derivative_n_times(s, n)` of a symbolic order `n`: the
    /// general Leibniz rule as a `Sum` over dummies `k1, ..., k(m-1)`.
    fn mul_derivative_symbolic_n(&self, e: &Expr, s: &Expr, n: &Expr) -> Result<Expr> {
        let args = crate::order::sympy_args(e);
        let m = args.len();
        let kvals = (1..m)
            .map(|i| self.dummy(Some(&format!("k{i}")), &[], None))
            .collect::<Result<Vec<_>>>()?;
        let klast = self.sub(n, &self.add(kvals.iter().cloned())?)?;
        let factorial = |x: &Expr| self.func(Func::Factorial, std::slice::from_ref(x));
        // nfact/prod(map(factorial, kvals))/factorial(klast)
        let mut prod = self.one();
        for k in &kvals {
            prod = self.mul([prod, factorial(k)?])?;
        }
        let mut term = self.div(&factorial(n)?, &prod)?;
        term = self.div(&term, &factorial(&klast)?)?;
        let mut diffs = Vec::with_capacity(m - 1);
        for (a, k) in args.iter().zip(&kvals) {
            diffs.push(self.diff_n(a, s, k)?);
        }
        term = self.mul([term, self.mul(diffs)?])?;
        let last = self.func(Func::Max, &[self.zero(), klast])?;
        term = self.mul([term, self.diff_n(&args[m - 1], s, &last)?])?;
        let limits: Vec<(Expr, Expr, Expr)> = kvals
            .into_iter()
            .map(|k| (k, self.zero(), n.clone()))
            .collect();
        self.limits_from(Compound::Sum, &term, &limits)
    }

    /// `expr._eval_derivative_n_times(s, n)`.
    pub(super) fn eval_derivative_n_times(
        &self,
        e: &Expr,
        s: &Expr,
        n: &Expr,
    ) -> Result<Option<Expr>> {
        let Some(Number::Integer(k)) = n.as_number() else {
            if crate::opaque::assoc_is_mul(e) == Some(true) && (is_symbol(s) || is_applied_undef(s))
            {
                return self.mul_derivative_symbolic_n(e, s, n).map(Some);
            }
            // AtomicExpr._eval_derivative_n_times: of a symbolic order, a
            // Piecewise over the order (for an integer order it agrees
            // with the loop below).
            let atomic = match e.node() {
                Node::Number(_) | Node::Symbol(_) => true,
                Node::Special(sp) => !sp.is_boolean(),
                _ => false,
            };
            if !atomic || matches!(s.node(), Node::Compound(Compound::Tuple, _)) {
                return Ok(None);
            }
            let eq = |k: i64| self.relational(Compound::Equality, n, &self.int(k));
            let mut pairs = vec![(e.clone(), eq(0)?)];
            if e == s {
                pairs.push((self.one(), eq(1)?));
            }
            pairs.push((self.zero(), self.boolean(true)));
            return Ok(Some(self.piecewise(pairs, true)));
        };
        // Past `usize`, only the loop below runs: it stops once the
        // derivative is constant (`diff(x, x, 5*10**19)` is 0), as SymPy's.
        let order = k.to_i64().and_then(|k| usize::try_from(k).ok());
        let huge = order.is_none() && !k.is_negative();
        let k = match order {
            Some(k) => k,
            None if huge => usize::MAX,
            None => return Err(Error::Unsupported("a derivative of very high order".into())),
        };
        if crate::opaque::assoc_is_mul(e) == Some(true) {
            if is_symbol(s) || is_applied_undef(s) {
                if huge {
                    return Err(Error::Unsupported("a derivative of very high order".into()));
                }
                // The general Leibniz rule.
                let args = crate::order::sympy_args(e);
                let mut terms = Vec::new();
                for (kvals, c) in multinomial_coefficients(args.len(), k) {
                    let mut factors = Vec::with_capacity(args.len());
                    for (kv, a) in kvals.iter().zip(&args) {
                        factors.push(self.diff_n(a, s, &self.int(*kv as i64))?);
                    }
                    let p = self.mul_(factors);
                    terms.push(self.py_mul(&self.number(Number::Integer(c)), &p)?);
                }
                return Ok(Some(self.add_(terms)));
            }
        }
        // Basic._eval_derivative_n_times: a loop over _eval_derivative.
        let mut obj = e.clone();
        for _ in 0..k {
            let prev = obj.clone();
            match self.eval_derivative(&obj, s)? {
                None => return Ok(None),
                Some(o) => obj = o,
            }
            if obj == prev {
                break;
            }
        }
        Ok(Some(obj))
    }

    /// Shared constructor shortcut, also used by shaped derivative frontends.
    pub fn derivative_is_independent(&self, expr: &Expr, vc: &[(Expr, Expr)]) -> Result<bool> {
        let free = self.free_symbols(expr);
        for (v, c) in vc {
            let vfree = self.free_symbols(v);
            if facts(c).positive() == Some(true) && !vfree.is_empty() {
                if is_applied_undef(v) {
                    let d = self.dummy(None, &[], None)?;
                    let map: ExprMap<Expr> = [(v.clone(), d.clone())].into_iter().collect();
                    if !has(&self.xreplace_one(expr, &map), &d) {
                        return Ok(true);
                    }
                } else if crate::matrix_node::is_matrix(v) {
                    // Immutable explicit matrices also inherit MatrixExpr:
                    // the constructor must retain their derivative axes.
                    return Ok(false);
                } else if is_symbol(v) && !free.contains(v)
                    || !is_symbol(v) && free.is_disjoint(&vfree)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
