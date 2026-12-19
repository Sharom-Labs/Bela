//! Kernel coefficient and linear-recurrence helpers, shared with series.
use crate::expr::{Context, Expr, Node};

impl Context {
    /// `p.coeff(x, n)`.
    pub fn coeff_n(&self, p: &Expr, x: &Expr, n: i64) -> Expr {
        if n == 0 {
            if x == p {
                return self.zero();
            }
            if matches!(x.node(), Node::Add(_)) && matches!(p.node(), Node::Add(_)) {
                // `self - Add(*[a*x for a in Add.make_args(self.coeff(x))])`.
                let c = self.coeff_n(p, x, 1);
                if c.is_zero() {
                    return self.zero();
                }
                let terms = match c.node() {
                    Node::Add(_) => c.args().to_vec(),
                    _ => vec![c.clone()],
                };
                let taken = self.add_(terms.iter().map(|a| self.m2(a, x)).collect());
                return self.sub_(p, &taken);
            }
            return self
                .as_independent(p, std::slice::from_ref(x), Some(true))
                .0;
        }
        if x == p {
            return if n == 1 { self.one() } else { self.zero() };
        }
        self.expr_coeff(p, &self.pow_(x, &self.int(n)))
    }

    /// `e.as_coeff_Add()`: the numeric term and the rest.
    pub fn as_coeff_add_number(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Number(_) => (e.clone(), self.zero()),
            Node::Add(_) => {
                let args = crate::order::sympy_args(e);
                if args[0].as_number().is_some() {
                    (args[0].clone(), self.add_(args[1..].to_vec()))
                } else {
                    (self.zero(), e.clone())
                }
            }
            _ => (self.zero(), e.clone()),
        }
    }

    /// `linrec_coeffs(c, n)`: the coefficients of the n-th term in terms
    /// of the initial values.
    pub fn linrec_coeffs(&self, c: &[Expr], n: usize) -> Vec<Expr> {
        let k = c.len();
        if n < k {
            let mut v = vec![self.zero(); k];
            v[n] = self.one();
            return v;
        }
        let u = self.linrec_coeffs(c, n / 2);
        let offset = n % 2;
        let mut w = vec![self.zero(); 2 * u.len() - 1 + offset];
        for (i, p) in u.iter().enumerate() {
            for (j, q) in u.iter().enumerate() {
                let t = self.mul_(vec![p.clone(), q.clone()]);
                w[offset + i + j] = self.add_(vec![w[offset + i + j].clone(), t]);
            }
        }
        for j in (k..w.len()).rev() {
            for (i, ci) in c.iter().enumerate() {
                let t = self.mul_(vec![w[j].clone(), ci.clone()]);
                w[j - i - 1] = self.add_(vec![w[j - i - 1].clone(), t]);
            }
        }
        w.truncate(k);
        w
    }
}
