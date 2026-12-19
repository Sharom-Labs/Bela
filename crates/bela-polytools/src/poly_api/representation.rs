use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiRepresentationContext {
    /// `Poly.terms()`: `(monomial, coefficient)` by decreasing `lex` order;
    /// the zero polynomial has the single term `(0, ..., 0): 0`.
    fn poly_terms(&self, p: &Poly) -> Vec<(Vec<usize>, Expr)>;
    /// `Poly.as_dict()`, in `dmp_to_dict` order.
    fn poly_as_dict(&self, p: &Poly) -> Vec<(Vec<usize>, Expr)>;
    /// `Poly.all_coeffs()` for a univariate polynomial.
    fn poly_all_coeffs(&self, p: &Poly) -> Result<Vec<Expr>>;
    /// `str(Poly)`: `StrPrinter._print_Poly`.
    fn poly_str(&self, p: &Poly) -> String;
    /// `Poly.degree(gen)` (`None` for SymPy's `-oo`).
    fn poly_degree(&self, p: &Poly, i: usize) -> Option<i64>;
    /// `Poly.LC()` and `Poly.TC()`.
    fn poly_lc(&self, p: &Poly) -> Expr;
    fn poly_tc(&self, p: &Poly) -> Expr;
    /// Whether the poly is the zero polynomial.
    fn poly_is_zero(&self, f: &Poly) -> bool;
}

impl PolyApiRepresentationContext for crate::Context {
    fn poly_terms(&self, p: &Poly) -> Vec<(Vec<usize>, Expr)> {
        let u = p.gens.len() - 1;
        let mut t = db::dmp_to_dict(&p.rep, u);
        t.sort_by(|a, b| b.0.cmp(&a.0));
        if t.is_empty() {
            return vec![(
                vec![0; u + 1],
                super::super::poly::dom_coef_to_expr(self, &p.dom.zero(), &p.dom),
            )];
        }
        t.into_iter()
            .map(|(m, c)| (m, super::super::poly::dom_coef_to_expr(self, &c, &p.dom)))
            .collect()
    }
    fn poly_as_dict(&self, p: &Poly) -> Vec<(Vec<usize>, Expr)> {
        let u = p.gens.len() - 1;
        db::dmp_to_dict(&p.rep, u)
            .into_iter()
            .map(|(m, c)| (m, super::super::poly::dom_coef_to_expr(self, &c, &p.dom)))
            .collect()
    }
    fn poly_all_coeffs(&self, p: &Poly) -> Result<Vec<Expr>> {
        if p.gens.len() != 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: all_coeffs".into(),
            ));
        }
        let cs = p.rep.leaf();
        if cs.is_empty() {
            return Ok(vec![super::super::poly::dom_coef_to_expr(
                self,
                &p.dom.zero(),
                &p.dom,
            )]);
        }
        Ok(cs
            .iter()
            .map(|c| super::super::poly::dom_coef_to_expr(self, c, &p.dom))
            .collect())
    }
    fn poly_str(&self, p: &Poly) -> String {
        let gens: Vec<String> = p.gens.iter().map(to_str_atom_paren).collect();
        let mut terms: Vec<String> = vec![];
        for (monom, coeff) in self.poly_terms(p) {
            let mut s_monom = vec![];
            for (i, &e) in monom.iter().enumerate() {
                if e > 0 {
                    s_monom.push(if e == 1 {
                        gens[i].clone()
                    } else {
                        format!("{}**{e}", gens[i])
                    });
                }
            }
            let s_monom = s_monom.join("*");
            let s_coeff = if let Node::Add(_) = coeff.node() {
                let c = to_str_with(&coeff, 1, None);
                if s_monom.is_empty() {
                    c
                } else {
                    format!("({c})")
                }
            } else {
                if !s_monom.is_empty() {
                    if coeff.is_one() {
                        terms.extend(["+".into(), s_monom]);
                        continue;
                    }
                    if coeff.as_number().is_some_and(Number::is_minus_one) {
                        terms.extend(["-".into(), s_monom]);
                        continue;
                    }
                }
                to_str_with(&coeff, 1, None)
            };
            let s_term = if s_monom.is_empty() {
                s_coeff
            } else {
                format!("{s_coeff}*{s_monom}")
            };
            match s_term.strip_prefix('-') {
                Some(rest) => terms.extend(["-".into(), rest.to_string()]),
                None => terms.extend(["+".into(), s_term]),
            }
        }
        if terms[0] == "-" || terms[0] == "+" {
            let modifier = terms.remove(0);
            if modifier == "-" {
                terms[0] = format!("-{}", terms[0]);
            }
        }
        let gens: Vec<String> = gens
            .into_iter()
            .map(|g| {
                if g.len() > 2 && g.starts_with('(') && g.ends_with(')') {
                    g[1..g.len() - 1].to_string()
                } else {
                    g
                }
            })
            .collect();
        let dom = match &p.dom {
            Dom::FF(f) => format!("modulus={}", f.p),
            d => format!("domain='{}'", d.name()),
        };
        format!("Poly({}, {}, {dom})", terms.join(" "), gens.join(", "))
    }
    fn poly_degree(&self, p: &Poly, i: usize) -> Option<i64> {
        let d = db::dmp_degree_in(&p.rep, i, p.gens.len() - 1);
        (d >= 0).then_some(d)
    }
    fn poly_lc(&self, p: &Poly) -> Expr {
        super::super::poly::dom_coef_to_expr(
            self,
            &db::dmp_ground_lc(&p.rep, p.gens.len() - 1, &p.dom),
            &p.dom,
        )
    }
    fn poly_tc(&self, p: &Poly) -> Expr {
        super::super::poly::dom_coef_to_expr(
            self,
            &db::dmp_ground_tc(&p.rep, p.gens.len() - 1, &p.dom),
            &p.dom,
        )
    }
    fn poly_is_zero(&self, f: &Poly) -> bool {
        db::dmp_zero_p(&f.rep, Self::lev(f))
    }
}
