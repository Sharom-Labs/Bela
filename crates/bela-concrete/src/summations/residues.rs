use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsResiduesContext {
    /// `eval_sum_residue(f, (i, a, b))`: an infinite sum of a rational
    /// function (alternating or not) by residues, or None.
    fn eval_sum_residue(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl SummationsResiduesContext for crate::Context {
    fn eval_sum_residue(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        use crate::build::compare::is_comparable;
        let one = self.one();
        if is_comparable(a) && is_comparable(b) && self.is_gt(a, b) == Some(true) {
            return self.eval_sum_residue(
                f,
                i,
                &self.add_(vec![b.clone(), one.clone()]),
                &self.sub_(a, &one),
            );
        }
        let mut free = self.free_symbols(f);
        free.remove(i);
        if !free.is_empty() {
            return Ok(None);
        }
        let int_or_inf = |e: &Expr| {
            matches!(e.as_number(), Some(Number::Integer(_)))
                || is_special(e, Special::Infinity)
                || is_special(e, Special::NegativeInfinity)
        };
        if !int_or_inf(a) || !int_or_inf(b) {
            return Ok(None);
        }
        let ninf_a = is_special(a, Special::NegativeInfinity);
        let inf_b = is_special(b, Special::Infinity);
        if !ninf_a && !inf_b {
            return Ok(None);
        }
        // match_rational
        let match_rational = |g: &Expr| -> Result<
            Option<(bela_polytools::poly::Poly, bela_polytools::poly::Poly)>,
        > {
            let (n, d) = self.as_numer_denom(g);
            match self.parallel_poly_from_expr(&[n, d], std::slice::from_ref(i)) {
                Ok(Ok(ps)) => Ok(Some((ps[0].clone(), ps[1].clone()))),
                Ok(Err(_)) => Ok(None),
                Err(e) if is_polynomial_error(&e) => Ok(None),
                Err(e) => Err(e),
            }
        };
        let (numer, denom, alternating) = match match_rational(f)? {
            Some((n, d)) => (n, d, false),
            None => {
                let alt = self.pow_(&self.int(-1), i);
                match match_rational(&self.div_(f, &alt))? {
                    Some((n, d)) => (n, d, true),
                    None => return Ok(None),
                }
            }
        };
        let deg = |p: &bela_polytools::poly::Poly| self.poly_degree(p, 0).unwrap_or(i64::MIN);
        // The zero numerator's degree is -oo: the difference is oo, and
        // the sum goes on (to 0), as in SymPy.
        if !self.poly_is_zero(&numer) && deg(&denom).saturating_sub(deg(&numer)) < 2 {
            return Ok(None);
        }
        // get_poles: `all_roots` of the square-free part sifted by
        // `is_integer`; `None` when a root's `is_integer` is unknown.
        let get_poles =
            |d: &bela_polytools::poly::Poly| -> Result<Option<(Vec<Expr>, Vec<Expr>)>> {
                let sqf = self.poly_sqf_part(d)?;
                let (mut ints, mut others) = (vec![], vec![]);
                for r in self.rootof_all_roots(&sqf, true)? {
                    match facts(&r).integer() {
                        Some(true) => ints.push(r),
                        Some(false) => others.push(r),
                        None => return Ok(None),
                    }
                }
                Ok(Some((ints, others)))
            };
        // Need a dummy symbol with no assumptions set for get_residue_factor
        let z = self.dummy(Some("z"), &[], None)?;
        let residue_sum = |roots: Vec<Expr>| -> Result<Expr> {
            let q = self.div_(&self.poly_as_expr(&numer), &self.poly_as_expr(&denom));
            let pz = self.mul_(vec![self.special(Special::Pi), z.clone()]);
            let trig = self.func_(if alternating { Func::Csc } else { Func::Cot }, vec![pz]);
            let factor = self.mul_(vec![self.subs_(&q, i, &z)?, trig]);
            let residues = roots
                .iter()
                .map(|r| self.residue(&factor, &z, r))
                .collect::<Result<Vec<_>>>()?;
            Ok(self.mul_(vec![
                self.neg_(&self.special(Special::Pi)),
                self.add_(residues),
            ]))
        };
        if ninf_a && inf_b {
            let Some((ints, others)) = get_poles(&denom)? else {
                return Ok(None);
            };
            if !ints.is_empty() {
                return Ok(None);
            }
            return residue_sum(others).map(Some);
        }
        if !(facts(a).finite() == Some(true) && inf_b) {
            return Ok(None);
        }
        let is_even = |n: &bela_polytools::poly::Poly, d: &bela_polytools::poly::Poly| {
            let monoms = |p: &bela_polytools::poly::Poly| -> Vec<usize> {
                self.poly_terms(p).into_iter().map(|(m, _)| m[0]).collect()
            };
            let (nm, dm) = (monoms(n), monoms(d));
            (nm.iter().all(|k| k % 2 == 0) && dm.iter().all(|k| k % 2 == 0))
                || (nm.iter().all(|k| k % 2 == 1) && dm.iter().all(|k| k % 2 == 1))
        };
        if !is_even(&numer, &denom) {
            // get_shift
            let n = deg(&denom);
            let cs = self.poly_all_coeffs(&denom)?;
            let (lead, next) = (&cs[0], cs.get(1).cloned().unwrap_or_else(|| self.zero()));
            let shift = self.neg_(&self.div_(&self.div_(&next, lead), &self.int(n)));
            if !matches!(shift.as_number(), Some(Number::Integer(_))) || shift.is_zero() {
                return Ok(None);
            }
            let ns = self.poly_shift(&numer, &shift)?;
            let ds = self.poly_shift(&denom, &shift)?;
            if !is_even(&ns, &ds) {
                return Ok(None);
            }
            let q = self.div_(&self.poly_as_expr(&ns), &self.poly_as_expr(&ds));
            let g = if alternating {
                let m1 = self.int(-1);
                let inner = self.mul_(vec![self.pow_(&m1, &shift), q]);
                self.mul_(vec![self.pow_(&m1, i), inner])
            } else {
                q
            };
            return self.eval_sum_residue(&g, i, &self.sub_(a, &shift), &self.sub_(b, &shift));
        }
        let Some((int_roots, others)) = get_poles(&denom)? else {
            return Ok(None);
        };
        let ints = int_roots
            .iter()
            .map(|r| {
                r.as_number()
                    .and_then(|n| n.as_integer()?.to_i64())
                    .ok_or_else(|| unsupported("a huge pole"))
            })
            .collect::<Result<Vec<i64>>>()?;
        if !ints.is_empty() {
            let (mx, mn) = (*ints.iter().max().unwrap(), *ints.iter().min().unwrap());
            // Integer valued poles must be next to each other and also
            // symmetric from origin (Because the function is even)
            if ints.len() as i64 != mx - mn + 1 {
                return Ok(None);
            }
            // Check whether the summation indices contain poles
            if self.is_le(a, &self.int(mx)) == Some(true) {
                return Ok(None);
            }
        }
        let mut roots = int_roots.clone();
        roots.extend(others);
        let full_sum = residue_sum(roots)?;
        let a_int = a
            .as_number()
            .and_then(|n| n.as_integer()?.to_i64())
            .ok_or_else(|| unsupported("a huge lower limit"))?;
        let at = |k: i64| self.xreplace1(f, i, &self.int(k));
        if ints.is_empty() {
            // Compute Sum(f, (i, 0, oo)) by adding a extraneous evaluation
            // at the origin.
            let half_sum = self.div_(&self.add_(vec![full_sum, at(0)]), &self.int(2));
            // Add and subtract extraneous evaluations
            let neg: Vec<Expr> = (a_int..0).map(at).collect();
            let pos: Vec<Expr> = (0..a_int).map(at).collect();
            let r = self.sub_(&self.add_(vec![half_sum, self.add_(neg)]), &self.add_(pos));
            return Ok(Some(r));
        }
        // Compute Sum(f, (i, min(poles) + 1, oo))
        let half_sum = self.div_(&full_sum, &self.int(2));
        // Subtract extraneous evaluations
        let mx = *ints.iter().max().unwrap();
        let extraneous: Vec<Expr> = (mx + 1..a_int).map(at).collect();
        Ok(Some(self.sub_(&half_sum, &self.add_(extraneous))))
    }
}
