use super::*;

impl Context {
    /// `Mul._eval_expand_mul`.
    pub fn expand_mul_method(&self, e: &Expr) -> Expr {
        let (mut n, mut d) = self.fraction(e, false);
        if let Node::Mul(_) = d.node() {
            if let Node::Mul(_) = n.node() {
                n = self.expand_mul_method(&n);
            }
            d = self.expand_mul_method(&d);
        }
        let expr = self.op_div(&n, &d);
        if !matches!(expr.node(), Node::Mul(_)) {
            return expr;
        }
        let mut plain = Vec::new();
        // The terms of each sum; a noncommutative factor is a sum of one
        // term (SymPy wraps it in a `Basic`), so it keeps its place.
        let mut sums: Vec<Vec<Expr>> = Vec::new();
        let mut rewrite = false;
        for f in sympy_args(&expr) {
            if let Node::Add(_) = f.node() {
                sums.push(sympy_args(&f));
                rewrite = true;
            } else if crate::assume::commutes(&f) {
                plain.push(f);
            } else {
                sums.push(vec![f]);
            }
        }
        if !rewrite {
            return expr;
        }
        // Preserve the valuation of a whole factor at a shifted Order point.
        // Distributing (x-a)*O((x-a)^n) first creates two O(...^n) terms
        // and loses the cancellation which raises the error order to n+1.
        for (index, terms) in sums.iter().enumerate() {
            let shifted = terms.iter().any(|term| {
                super::super::series::is_order(term)
                    && super::super::series::order_point(term)
                        .iter()
                        .any(|point| !point.is_zero())
            });
            if !shifted {
                continue;
            }
            let (errors, regular): (Vec<_>, Vec<_>) = terms
                .iter()
                .cloned()
                .partition(super::super::series::is_order);
            let mut ordinary = plain.clone();
            let mut remainder = plain.clone();
            for (other, factors) in sums.iter().enumerate() {
                if other == index {
                    ordinary.push(self.add_(regular.clone()));
                    remainder.push(self.add_(errors.clone()));
                } else {
                    let factor = self.add_(factors.clone());
                    ordinary.push(factor.clone());
                    remainder.push(factor);
                }
            }
            let ordinary = self.expand_mul_method(&self.mul_(ordinary));
            return self.add_(vec![ordinary, self.mul_(remainder)]);
        }
        if let Some(r) = self.distribute_monomials(&plain, &sums) {
            return r;
        }
        let plain = self.mul_(plain);
        let terms = self.expand_sums(&sums);
        let args = terms
            .into_iter()
            .map(|t| self.mul_(vec![plain.clone(), t]))
            .collect();
        self.add_(args)
    }

    /// `Mul._expandsums`.
    fn expand_sums(&self, sums: &[Vec<Expr>]) -> Vec<Expr> {
        if sums.len() == 1 {
            return sums[0].clone();
        }
        let half = sums.len() / 2;
        let left = self.expand_sums(&sums[..half]);
        let right = self.expand_sums(&sums[half..]);
        let count = left.len() * right.len();
        bela_par::work::charge(count);
        if bela_par::work::stop() {
            return vec![self.mul_(vec![self.add_(left), self.add_(right)])];
        }
        let mut terms = Vec::with_capacity(count);
        for a in &left {
            if bela_par::work::stop() {
                break;
            }
            for b in &right {
                terms.push(self.mul_(vec![a.clone(), b.clone()]));
            }
        }
        let added = self.add_(terms);
        self.make_add_args(&added)
    }
}
