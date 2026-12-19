use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesPolynomialContext {
    /// `solve_poly_inequality(poly, rel)`.
    fn solve_poly_inequality(&self, poly: &Poly, rel: &str) -> Result<Vec<Expr>>;
    /// `solve_poly_inequalities(polys)`.
    fn solve_poly_inequalities(&self, polys: &[(Poly, String)]) -> Result<Expr>;
}

impl InequalitiesPolynomialContext for crate::Context {
    fn solve_poly_inequality(&self, poly: &Poly, rel: &str) -> Result<Vec<Expr>> {
        let pe = self.poly_as_expr(poly);
        if crate::assume::is_number(&pe) {
            let t = self.relational_op(&pe, &self.zero(), rel)?;
            if is_true(&t) {
                return Ok(vec![self.reals()]);
            }
            if is_false(&t) {
                return Ok(vec![self.empty_set()]);
            }
            return Err(Error::NotImplemented(format!(
                "could not determine truth value of {t}"
            )));
        }
        let reals = self.poly_real_roots(poly)?;
        let mut intervals: Vec<Expr> = vec![];
        let (ninf, inf) = (self.neg_oo(), self.oo());
        match rel {
            "==" => {
                for (root, _) in &reals {
                    intervals.push(self.interval(root, root, false, false)?);
                }
            }
            "!=" => {
                let mut left = ninf.clone();
                let mut all: Vec<Expr> = reals.iter().map(|(r, _)| r.clone()).collect();
                all.push(inf.clone());
                for right in all {
                    intervals.push(self.interval(&left, &right, true, true)?);
                    left = right;
                }
            }
            _ => {
                let lc = self.poly_lc(poly);
                let gt = self.relational(Compound::StrictGreaterThan, &lc, &self.zero())?;
                let mut sign: i32 = if is_true(&gt) {
                    1
                } else if is_false(&gt) {
                    -1
                } else {
                    return Err(Error::Type(
                        "cannot determine truth value of Relational".into(),
                    ));
                };
                let (eq_sign, equal) = match rel {
                    ">" => (1, false),
                    "<" => (-1, false),
                    ">=" => (1, true),
                    "<=" => (-1, true),
                    _ => {
                        return Err(Error::InvalidArgument(format!(
                            "'{rel}' is not a valid relation"
                        )));
                    }
                };
                let (mut right, mut right_open) = (inf.clone(), true);
                for (left, multiplicity) in reals.iter().rev() {
                    if multiplicity % 2 == 1 {
                        if sign == eq_sign {
                            intervals.insert(0, self.interval(left, &right, !equal, right_open)?);
                        }
                        sign = -sign;
                        right = left.clone();
                        right_open = !equal;
                    } else if sign == eq_sign && !equal {
                        intervals.insert(0, self.interval(left, &right, true, right_open)?);
                        right = left.clone();
                        right_open = true;
                    } else if sign != eq_sign && equal {
                        intervals.insert(0, self.interval(left, left, false, false)?);
                    }
                }
                if sign == eq_sign {
                    intervals.insert(0, self.interval(&ninf, &right, true, right_open)?);
                }
            }
        }
        Ok(intervals)
    }
    fn solve_poly_inequalities(&self, polys: &[(Poly, String)]) -> Result<Expr> {
        let mut all = vec![];
        for (p, r) in polys {
            all.extend(self.solve_poly_inequality(p, r)?);
        }
        self.set_union(all, true)
    }
}
