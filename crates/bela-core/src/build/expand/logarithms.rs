use super::*;

impl Context {
    /// `log._eval_expand_log(force, factor)`.
    pub(super) fn expand_log_method(&self, arg: &Expr, hints: &Hints) -> Expr {
        let log = |e: &Expr| self.func_(Func::Log, vec![e.clone()]);
        let force = hints.force;
        match arg.node() {
            Node::Number(Number::Integer(i)) => {
                let mut n = i.clone();
                let mut coeff = self.one();
                let mut logarg = None;
                if let Some((b, k)) =
                    super::super::pow::perfect_power(&i.abs()).filter(|_| !i.is_negative())
                {
                    n = b.clone();
                    coeff = self.int(k as i64);
                    logarg = Some(log(&self.number(Number::Integer(b))));
                }
                if hints.factor && !n.is_negative() && !n.is_zero() {
                    let f = bela_ntheory::factorint(&n.to_big());
                    let is_prime = f.len() == 1 && f[0].1 == 1;
                    if !is_prime {
                        // sum(n*log(val) for val, n in p.items())
                        let mut acc = self.zero();
                        for (val, k) in f {
                            let v =
                                self.number(Number::Integer(crate::number::Integer::from_big(val)));
                            acc =
                                self.add_(vec![acc, self.mul_(vec![self.int(k as i64), log(&v)])]);
                        }
                        logarg = Some(acc);
                    }
                }
                match logarg {
                    Some(l) => self.mul_(vec![coeff, l]),
                    None => log(arg),
                }
            }
            Node::Number(Number::Rational(r)) => {
                let p = log(&self.number(Number::Integer(r.numer().clone())));
                let q = log(&self.number(Number::Integer(r.denom().clone())));
                self.sub_(&p, &q)
            }
            Node::Mul(_) => {
                let mut expr = Vec::new();
                let mut nonpos = Vec::new();
                for x in sympy_args(arg) {
                    let fx = facts(&x);
                    if force || fx.positive() == Some(true) || super::super::polar::is_polar(&x) {
                        let a = log(&x);
                        if let Node::Func(Func::Log, la) = a.node() {
                            expr.push(self.expand_log_method(&la[0], hints));
                        } else {
                            expr.push(a);
                        }
                    } else if fx.negative() == Some(true) {
                        expr.push(log(&self.neg_(&x)));
                        nonpos.push(self.int(-1));
                    } else {
                        nonpos.push(x);
                    }
                }
                let rest = log(&self.mul_(nonpos));
                let sum = self.add_(expr);
                self.add_(vec![sum, rest])
            }
            Node::Pow(_) | Node::Func(Func::Exp, _) => {
                let (b, x) = self.as_base_exp(arg);
                let fx = facts(&x);
                let ok = force
                    || (fx.extended_real() == Some(true)
                        && (facts(&b).positive() == Some(true)
                            || (facts(&self.add_(vec![x.clone(), self.one()])).positive()
                                == Some(true)
                                && facts(&self.sub_(&x, &self.one())).nonpositive()
                                    == Some(true))))
                    || super::super::polar::is_polar(&b);
                if ok {
                    let a = log(&b);
                    let x = self.unpolarify_(&x);
                    return if let Node::Func(Func::Log, la) = a.node() {
                        self.mul_(vec![x, self.expand_log_method(&la[0], hints)])
                    } else {
                        self.mul_(vec![x, a])
                    };
                }
                log(arg)
            }
            Node::Compound(crate::expr::Compound::Product, a)
                if force || facts(&a[0]).positive() == Some(true) =>
            {
                self.limits_new_(crate::expr::Compound::Sum, &log(&a[0]), a[1..].to_vec(), 1)
                    .unwrap_or_else(|_| log(arg))
            }
            _ => log(arg),
        }
    }
    /// `e.count(log)`: occurrences in the tree, repeats included.
    fn count_logs(e: &Expr) -> usize {
        usize::from(matches!(e.node(), Node::Func(Func::Log, _)))
            + e.args().iter().map(Self::count_logs).sum::<usize>()
    }

    pub(super) fn expand_log_handle_mul(
        &self,
        x: &Expr,
        deep: bool,
        force: bool,
    ) -> crate::Result<Expr> {
        let int_logs = |e: &Expr| -> Vec<Expr> {
            let mut out: Vec<Expr> = vec![];
            for n in crate::traverse::post_order(std::slice::from_ref(e)) {
                if matches!(n.node(), Node::Func(Func::Log, a) if matches!(a[0].as_number(), Some(Number::Integer(_))))
                    && !out.contains(&n)
                {
                    out.push(n);
                }
            }
            out
        };
        let (n, d) = self.fraction(x, false);
        let (nl, dl) = (int_logs(&n), int_logs(&d));
        let mut x = x.clone();
        if nl.len() == 1 && dl.len() == 1 {
            let (n, d) = (&nl[0], &dl[0]);
            let (Some(Number::Integer(na)), Some(Number::Integer(da))) =
                (n.args()[0].as_number(), d.args()[0].as_number())
            else {
                unreachable!("integer logs")
            };
            if let Ok(Some(m)) = bela_ntheory::multiplicity(&da.to_big(), &na.to_big()) {
                if m > 0 {
                    let power = usize::try_from(m).map_err(|_| {
                        crate::Error::Overflow("logarithm power does not fit usize".into())
                    })?;
                    let q = na.to_big() / num_traits::pow(da.to_big(), power);
                    let qe = self.number(Number::Integer(crate::number::Integer::from_big(q)));
                    let r = self.add_(vec![
                        self.int(m as i64),
                        self.div_(&self.func_(Func::Log, vec![qe]), d),
                    ]);
                    let new = self.mul_(vec![d.clone(), r]);
                    x = self.subs(&x, n, &new)?;
                }
            }
        }
        let inner = self.expand_log_full(&x, deep, force, true)?;
        let x1 = self.expand_mul_deep(&inner);
        Ok(if Self::count_logs(&x1) <= Self::count_logs(&x) {
            x1
        } else {
            x
        })
    }
}
