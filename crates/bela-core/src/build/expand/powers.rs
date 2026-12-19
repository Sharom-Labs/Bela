use super::*;

impl Context {
    /// `Pow._eval_expand_power_exp`.
    pub(super) fn expand_power_exp(&self, e: &Expr, b: &Expr, x: &Expr, force: bool) -> Expr {
        if let Node::Add(_) = x.node() {
            if force || facts(b).zero() == Some(false) || all_nonneg_or_nonpos(x) {
                if crate::assume::commutes(x) {
                    let fs = sympy_args(x)
                        .into_iter()
                        .map(|t| self.pow_(b, &t))
                        .collect();
                    return self.mul_(fs);
                }
                // A noncommutative exponent: only its commutative terms
                // split off, from a commutative base.
                if crate::assume::commutes(b) {
                    let (c, nc): (Vec<Expr>, Vec<Expr>) =
                        sympy_args(x).into_iter().partition(crate::assume::commutes);
                    if !c.is_empty() {
                        let mut fs: Vec<Expr> = c.iter().map(|t| self.pow_(b, t)).collect();
                        fs.push(self.pow_(b, &self.raw_add(nc)));
                        let head = self.mul_(fs[..fs.len() - 1].to_vec());
                        return self.mul_(vec![head, fs.pop().unwrap()]);
                    }
                }
            }
        }
        e.clone()
    }
}
