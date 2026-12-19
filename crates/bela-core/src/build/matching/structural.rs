use super::*;

impl Context {
    /// `Basic.matches`.
    pub(super) fn basic_matches(
        &self,
        pat: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Option<Repl> {
        let same_class = match (pat.node(), expr.node()) {
            (Node::Pow(_), Node::Pow(_)) => true,
            (Node::Func(f, _), Node::Func(g, _)) => f == g,
            (Node::Apply(f, _), Node::Apply(g, _)) => f == g,
            (Node::Compound(f, _), Node::Compound(g, _)) => f == g,
            (Node::Opaque(f, _), Node::Opaque(g, _)) => f == g,
            _ => false,
        };
        if !same_class {
            return None;
        }
        if pat == expr {
            return Some(repl.clone());
        }
        // A codegen `String` (or literal) is an `Atom`: it matches only
        // itself.
        if matches!(pat.node(), Node::Compound(crate::Compound::Ext(h), _) if crate::ext::family(h.family).hides_sympy_args(*h))
        {
            return None;
        }
        let (pa, ea) = (sympy_args(pat), sympy_args(expr));
        if pa.len() != ea.len() {
            return None;
        }
        let mut d = repl.clone();
        for (arg, other) in pa.iter().zip(&ea) {
            if arg == other {
                continue;
            }
            // A relational that can't be rebuilt doesn't match (SymPy
            // catches the TypeError).
            let a = xrep(arg, &d)?;
            d = self.matches(&a, other, &d, old)?;
        }
        Some(d)
    }

    /// `Pow.matches`.
    pub(super) fn pow_matches(
        &self,
        pat: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Option<Repl> {
        let Node::Pow([base, exp]) = pat.node() else {
            unreachable!("a Pow");
        };
        // special case, pattern = 1 and expr.exp can match to 0
        if expr.is_one() {
            if let Some(d) = self.matches(exp, &self.zero(), repl, false) {
                return Some(d);
            }
        }
        if !is_expr(expr) {
            return None;
        }
        let (b, e) = self.as_base_exp(expr);
        let (sb, se) = self.as_base_exp(pat);
        let truthy = !expr.as_number().is_some_and(Number::is_zero);
        if is_symbol(&sb) && matches!(se.as_number(), Some(Number::Integer(_))) && truthy {
            if ask(&e, Fact::Rational) == Some(true) {
                let t = self.pow_(&b, &self.div_(&e, &se));
                return self.matches(&sb, &t, repl, false);
            }
            let t = self.pow_(expr, &self.div_(&self.one(), &se));
            return self.matches(&sb, &t, repl, false);
        }
        let d = self.matches(base, &b, repl, false)?;
        let x = xrep(exp, &d)?;
        match self.matches(&x, &e, &d, false) {
            Some(d) => Some(d),
            None => self.basic_matches(pat, expr, repl, old),
        }
    }
}
