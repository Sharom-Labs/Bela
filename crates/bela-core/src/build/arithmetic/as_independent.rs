//! `Expr.as_independent(*symbols)` and `Expr.as_two_terms()` for the
//! kernel's callers (`expand_trig`, `polar_lift`, `RootSum`) and the
//! summation code. They moved here from `summations`.

use crate::expr::{Context, Expr, Node};
use crate::order::sympy_args;

impl Context {
    /// `e.as_independent(x)` with the default `as_Add` (true for a sum),
    /// with `x` a symbol: the part without `x` free, and the rest.
    pub fn as_independent_sym(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        self.as_independent_syms(e, std::slice::from_ref(x))
    }

    /// `e.as_independent(*xs)` for symbols `xs`.
    pub fn as_independent_syms(&self, e: &Expr, xs: &[Expr]) -> (Expr, Expr) {
        if e.is_zero() {
            return (e.clone(), e.clone());
        }
        let has_x = |t: &Expr| {
            let fs = self.free_symbols(t);
            xs.iter().any(|x| fs.contains(x))
        };
        match e.node() {
            Node::Add(_) => {
                let (dep, indep): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(e).into_iter().partition(|t| has_x(t));
                (self.add_(indep), self.unevaluated_add(dep))
            }
            Node::Mul(_) => {
                let (c, nc): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(e).into_iter().partition(crate::assume::commutes);
                let (mut dep, mut indep): (Vec<Expr>, Vec<Expr>) =
                    c.into_iter().partition(|t| has_x(t));
                if nc.is_empty() {
                    return (self.mul_(indep), self.unevaluated_mul(dep));
                }
                // noncommutative factors: stop at the first dependent one
                for (k, n) in nc.iter().enumerate() {
                    if has_x(n) {
                        dep.extend(nc[k..].iter().cloned());
                        break;
                    }
                    indep.push(n.clone());
                }
                // Mul(*depend, evaluate=False)
                let dep = match dep.len() {
                    0 => self.one(),
                    1 => dep.pop().unwrap(),
                    _ => self.mul_unevaluated(dep).unwrap_or_else(|_| e.clone()),
                };
                (self.mul_(indep), dep)
            }
            _ => {
                if has_x(e) {
                    (self.one(), e.clone())
                } else {
                    (e.clone(), self.one())
                }
            }
        }
    }

    /// `e.as_two_terms()` of a sum or product.
    pub fn as_two_terms(&self, e: &Expr) -> (Expr, Expr) {
        let args = sympy_args(e);
        let add = matches!(e.node(), Node::Add(_));
        if args.len() == 1 {
            return (if add { self.zero() } else { self.one() }, e.clone());
        }
        let rest = args[1..].to_vec();
        let r = if add {
            self.raw_add(rest)
        } else {
            self.raw_mul(rest)
        };
        (args[0].clone(), r)
    }
}
