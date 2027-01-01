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
        if plain.is_one() {
            return self.add_(terms);
        }
        bela_par::work::charge(TERM / 2 * terms.len());
        let mut args = Vec::with_capacity(terms.len());
        for t in &terms {
            if bela_par::work::stop() {
                return self.mul_(vec![plain, self.add_(terms)]);
            }
            args.push(self.mul_(vec![plain.clone(), t.clone()]));
        }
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
        bela_par::work::charge_with(|| product_work(&left, &right));
        let unexpanded = |left, right| vec![self.mul_(vec![self.add_(left), self.add_(right)])];
        if bela_par::work::stop() {
            return unexpanded(left, right);
        }
        let mut terms = Vec::new();
        if terms
            .try_reserve_exact(left.len().saturating_mul(right.len()))
            .is_err()
        {
            crate::build::defer_error(crate::Error::Memory);
            return unexpanded(left, right);
        }
        for a in &left {
            for b in &right {
                if bela_par::work::stop() {
                    // Not a part of the sum, which is another value.
                    return unexpanded(left, right);
                }
                terms.push(self.mul_(vec![a.clone(), b.clone()]));
            }
        }
        let added = self.add_(terms);
        self.make_add_args(&added)
    }
}

/// The work for one term of a product of sums: to make it and to collect it,
/// about 40,000 instructions.
pub(super) const TERM: usize = 4;

/// The work for one factor of such a term, about 10,000 instructions.
pub(super) const FACTOR: usize = 1;

/// The most terms of one product where the work is limited. A term takes 600 to
/// 850 bytes, so these are most of a gigabyte.
pub(super) const MOST_TERMS: usize = 1_000_000;

/// The work to multiply out two sums, known before any term is made. More than
/// any limit if the terms would fill the memory.
pub(super) fn product_work(left: &[Expr], right: &[Expr]) -> usize {
    let count = left.len().saturating_mul(right.len());
    if count > MOST_TERMS {
        return usize::MAX;
    }
    let factors = |terms: &[Expr]| -> usize {
        let number = |t: &Expr| match t.node() {
            Node::Mul(factors) => factors.len(),
            _ => 1,
        };
        terms.iter().map(number).sum()
    };
    let factors = factors(left) * right.len() + factors(right) * left.len();
    TERM * count + FACTOR * factors
}

#[cfg(test)]
#[path = "products/tests.rs"]
mod tests;
