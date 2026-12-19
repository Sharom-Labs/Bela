//! `denoms(eq, *symbols)` (`sympy.solvers.solvers`): the denominators of
//! an expression, which `Expr.equals`, the sets and the solvers use.

use crate::expr::{Context, Expr};

impl Context {
    /// Polynomial bases of strict negative integer powers in a univariate
    /// rational expression. Do not hoist a denominator from a conditional
    /// branch or other non-rational expression. Record the base, not its
    /// exponent: all positive powers have the same zero set.
    pub fn strict_rational_poles(&self, sides: &[Expr], symbol: &Expr) -> Vec<Expr> {
        use crate::expr::Node;
        use crate::number::Number;
        let mut todo: Vec<&Expr> = sides.iter().collect();
        let mut bases = Vec::new();
        while let Some(e) = todo.pop() {
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
                Node::Symbol(_) if e == symbol => {}
                Node::Add(args) | Node::Mul(args) => todo.extend(args.iter()),
                Node::Pow([base, ex]) => {
                    let Some(Number::Integer(n)) = ex.as_number() else {
                        return vec![];
                    };
                    if n.is_negative()
                        && self.free_symbols(base).contains(symbol)
                        && self.is_polynomial_in(base, symbol)
                        && !bases.contains(base)
                    {
                        bases.push(base.clone());
                    }
                    todo.push(base);
                }
                _ => return vec![],
            }
        }
        bases
    }

    /// `denoms(eq, *symbols)`: the denominators of the subexpressions of
    /// `eq` that have one of `symbols` (any, when empty), in a first-seen
    /// order.
    pub fn denoms_of(&self, eq: &Expr, symbols: &[Expr]) -> Vec<Expr> {
        let mut out: Vec<Expr> = vec![];
        let mut stack = vec![eq.clone()];
        while let Some(p) = stack.pop() {
            for a in crate::order::sympy_args(&p).into_iter().rev() {
                stack.push(a);
            }
            if !crate::build::logic::is_expr(&p) {
                continue;
            }
            let den = self.fraction(&p, false).1;
            if den.is_one() {
                continue;
            }
            for d in self.make_mul_args(&den) {
                let keep = symbols.is_empty() || {
                    let fs = self.free_symbols(&d);
                    symbols.iter().any(|s| fs.contains(s))
                };
                if keep && !out.contains(&d) {
                    out.push(d);
                }
            }
        }
        out
    }
}
