use super::*;
use crate::expr::{Node, Special};
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiTransformsContext {
    /// `Poly.compose(g)`.
    fn poly_compose(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    /// `Poly.diff(gen)` (one derivative in generator `i`).
    fn poly_diff(&self, f: &Poly, i: usize, n: usize) -> Result<Poly>;
    /// `Poly.eval(gen, a)`: substitute `a` for generator `i` (converting the
    /// domain when `a` isn't in it, as `auto=True` does).
    fn poly_eval(&self, f: &Poly, i: usize, a: &Expr) -> Result<std::result::Result<Poly, Expr>>;
}

impl PolyApiTransformsContext for crate::Context {
    fn poly_compose(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        Ok(self.poly_per(&f, dt::dmp_compose(&f.rep, &g.rep, Self::lev(&f), &f.dom)))
    }
    fn poly_diff(&self, f: &Poly, i: usize, n: usize) -> Result<Poly> {
        let h = dt::dmp_diff_in(&f.rep, n, i, Self::lev(f), &f.dom).map_err(poly_err)?;
        Ok(self.poly_per(f, h))
    }
    fn poly_eval(&self, f: &Poly, i: usize, a: &Expr) -> Result<std::result::Result<Poly, Expr>> {
        // Nonfinite domain inference deliberately uses EX, not ZZ[oo].
        // But EX's zero-absorbing Horner arithmetic must not turn a literal
        // polynomial substitution into an asymptotic leading-term answer.
        // Explicit expression domains retain their own arithmetic protocol.
        let literal_nonfinite = !f.dom.is_ex()
            && !f.dom.is_exraw()
            && matches!(
                a.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            );
        let (f, c) = match self.sympy_to_coef(a, &f.dom) {
            Ok(c) => (f.clone(), c),
            Err(_) => {
                // `a_domain, [a] = construct_domain([a])`, then
                // `new_domain.convert(a, a_domain)`: the constructed
                // element converts, not the expression (log(3/4) is
                // -2*log(2) + log(3) in ZZ[log(2),log(3)]).
                let (ad, ac) = self.construct_domain(std::slice::from_ref(a))?;
                let syms: Vec<_> = f.gens.iter().map(expr_gen).collect();
                let dom = self
                    .domain_unify(&f.dom, &ad, Some(&syms))
                    .map_err(poly_err)?;
                let f = self.poly_set_domain(f, &dom)?;
                let c = dom.convert_from(&ac[0], &ad).map_err(poly_err)?;
                (f, c)
            }
        };
        let u = Self::lev(&f);
        if u == 0 {
            if literal_nonfinite {
                // Convert/unify first, preserving domain-conversion errors.
                // Canonical as_expr() retains all powers before specializing
                // the point, just as the old formal coefficient extension did.
                let expression = self.poly_as_expr(&f);
                return Ok(Err(self.subs(&expression, &f.gens[0], a)?));
            }
            return Ok(Err(super::super::poly::dom_coef_to_expr(
                self,
                &dt::dup_eval(f.rep.leaf(), &c, &f.dom),
                &f.dom,
            )));
        }
        let r = dt::dmp_eval_in(&f.rep, &c, i, u, &f.dom).map_err(poly_err)?;
        let mut gens = f.gens.clone();
        gens.remove(i);
        Ok(Ok(self.poly_with(r, gens, f.dom.clone())))
    }
}
