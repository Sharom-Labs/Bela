//! Structural ordinal layout and registry-free string formatting.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::expr::{Compound, Context, Expr, Node};

impl Context {
    /// `ord0`.
    pub fn ord0(&self) -> Expr {
        self.intern(Node::Compound(Compound::OrdinalZero, Box::new([])))
    }

    /// `omega`.
    pub fn omega(&self) -> Expr {
        self.intern(Node::Compound(Compound::OrdinalOmega, Box::new([])))
    }

    /// `o.terms`.
    pub fn ordinal_terms(&self, o: &Expr) -> Vec<Expr> {
        match o.node() {
            Node::Compound(Compound::OrdinalOmega, _) => {
                let one = self.ordinal_one();
                vec![self.intern(Node::Compound(
                    Compound::OmegaPower,
                    vec![one, self.one()].into(),
                ))]
            }
            _ => o.args().to_vec(),
        }
    }

    /// The ordinal `1`, `Ordinal(OmegaPower(ord0, 1))`.
    pub fn ordinal_one(&self) -> Expr {
        let t = self.intern(Node::Compound(
            Compound::OmegaPower,
            vec![self.ord0(), self.one()].into(),
        ));
        self.intern(Node::Compound(Compound::Ordinal, vec![t].into()))
    }

    /// `a == b` for two ordinals: the same terms.
    pub fn ordinal_eq(&self, a: &Expr, b: &Expr) -> bool {
        let (ta, tb) = (self.ordinal_terms(a), self.ordinal_terms(b));
        ta.len() == tb.len() && ta.iter().zip(&tb).all(|(x, y)| self.omega_power_eq(x, y))
    }

    /// `a == b` for two `OmegaPower`s: their arguments are equal.
    pub fn omega_power_eq(&self, a: &Expr, b: &Expr) -> bool {
        self.ordinal_eq(&a.args()[0], &b.args()[0]) && a.args()[1] == b.args()[1]
    }

    /// `is_limit_ordinal`: the last term is infinite.
    pub fn ordinal_is_limit(&self, o: &Expr) -> bool {
        self.ordinal_terms(o)
            .last()
            .is_some_and(|t| !self.ordinal_eq(&t.args()[0], &self.ord0()))
    }

    /// `str(o)` (`Ordinal.__str__`): `w**5*3 + w**3*2`, `ord0` for zero.
    pub fn ordinal_str(&self, o: &Expr) -> String {
        if self.ordinal_eq(o, &self.ord0()) {
            return "ord0".into();
        }
        let zero = self.ord0();
        let one = self.ordinal_one();
        let mut out = String::new();
        for (i, t) in self.ordinal_terms(o).iter().enumerate() {
            if i > 0 {
                out.push_str(" + ");
            }
            let (exp, mult) = (&t.args()[0], &t.args()[1]);
            let mult_s = crate::display::to_str(mult);
            if self.ordinal_eq(exp, &zero) {
                out.push_str(&mult_s);
            } else if self.ordinal_eq(exp, &one) {
                out.push('w');
            } else if self.ordinal_terms(exp).len() > 1 || self.ordinal_is_limit(exp) {
                out.push_str(&format!("w**({})", self.ordinal_str(exp)));
            } else {
                out.push_str(&format!("w**{}", self.ordinal_str(exp)));
            }
            if !mult.is_one() && !self.ordinal_eq(exp, &zero) {
                out.push_str(&format!("*{mult_s}"));
            }
        }
        out
    }
}
