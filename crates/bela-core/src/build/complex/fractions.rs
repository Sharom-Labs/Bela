use super::*;

impl Context {
    /// `radsimp.fraction(e, exact)`: numerator and denominator of a product.
    pub fn fraction(&self, e: &Expr, exact: bool) -> (Expr, Expr) {
        let mut numer = Vec::new();
        let mut denom = Vec::new();
        for term in self.make_mul_args(e) {
            match term.node() {
                // A noncommutative power stays in the numerator.
                Node::Pow(_) | Node::Func(Func::Exp, _) if crate::assume::commutes(&term) => {
                    let (b, ex) = self.as_base_exp(&term);
                    let fe = facts(&ex);
                    if fe.negative() == Some(true) {
                        if ex.as_number().is_some_and(Number::is_minus_one) {
                            denom.push(b);
                        } else if exact {
                            if ex.is_constant() {
                                // exact=True preserves the denominator's Pow
                                // construction, including numeric held powers.
                                let power = self.pow_unevaluated(&b, &self.neg_(&ex));
                                denom.push(power.unwrap_or_else(|error| {
                                    super::super::defer_error(error);
                                    self.nan()
                                }));
                            } else {
                                numer.push(term.clone());
                            }
                        } else {
                            denom.push(self.pow_(&b, &self.neg_(&ex)));
                        }
                    } else if fe.positive() == Some(true) {
                        numer.push(term.clone());
                    } else if !exact && matches!(ex.node(), Node::Mul(_)) {
                        let (n, d) = self.as_numer_denom(&term);
                        if !n.is_one() {
                            numer.push(n);
                        }
                        denom.push(d);
                    } else {
                        numer.push(term.clone());
                    }
                }
                Node::Number(Number::Rational(r)) => {
                    if !r.numer().is_one() {
                        numer.push(self.number(Number::Integer(r.numer().clone())));
                    }
                    denom.push(self.number(Number::Integer(r.denom().clone())));
                }
                _ => numer.push(term.clone()),
            }
        }
        if exact {
            // Mul(*numer, evaluate=False): the factors in the order found
            let uneval = |v: Vec<Expr>| self.ordered_assoc(v, Node::Mul, 1);
            (uneval(numer), uneval(denom))
        } else {
            (self.mul_(numer), self.mul_(denom))
        }
    }
}
