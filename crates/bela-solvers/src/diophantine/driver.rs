//! `diophantine(eq, param, syms, permute)`: the equation is cleared of
//! denominators and constant factors, factored, each factor solved by
//! `diop_solve`, the solutions merged into the variables of the whole
//! equation and, with `permute`, extended by sign changes and
//! permutations.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_traits::{Signed as _, Zero as _};

use super::DiopSolution;
use super::classify::{DiopType, as_z};
use super::numbers::Z;
use super::solutions::Uniq;
use crate::assume::is_number;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

fn not_polynomial() -> Error {
    Error::Type("\nEquation should be a polynomial with Rational coefficients.".into())
}

/// `permute_signs(t)`.
fn permute_signs(t: &[Z]) -> Vec<Vec<Z>> {
    let nz: Vec<usize> = (0..t.len()).filter(|&i| !t[i].is_zero()).collect();
    let mut out = vec![];
    for mask in 0..(1u64 << nz.len()) {
        let mut v = t.to_vec();
        for (j, &i) in nz.iter().enumerate() {
            if mask >> j & 1 == 1 {
                v[i] = -&v[i];
            }
        }
        out.push(v);
    }
    out
}

/// The distinct permutations of `t`.
fn multiset_permutations(t: &[Z]) -> Vec<Vec<Z>> {
    let mut v = t.to_vec();
    v.sort();
    let mut out = vec![v.clone()];
    // next lexicographic permutation
    loop {
        let n = v.len();
        if n < 2 {
            return out;
        }
        let mut i = n - 1;
        while i > 0 && v[i - 1] >= v[i] {
            i -= 1;
        }
        if i == 0 {
            return out;
        }
        let mut j = n - 1;
        while v[j] <= v[i - 1] {
            j -= 1;
        }
        v.swap(i - 1, j);
        v[i..].reverse();
        out.push(v.clone());
    }
}

/// `signed_permutations(t)`.
fn signed_permutations(t: &[Z]) -> Vec<Vec<Z>> {
    multiset_permutations(t)
        .iter()
        .flat_map(|p| permute_signs(p))
        .collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineDriverContext {
    /// `merge_solution(var, var_t, solution)`: `None` for `()`.
    fn diop_merge_solution(
        &self,
        var: &[Expr],
        var_t: &[Expr],
        solution: &[Option<Expr>],
    ) -> Result<Option<Vec<Expr>>>;
    /// `diophantine(eq, param, syms, permute)`: the solutions as tuples in
    /// the sorted free symbols of `eq`.
    fn diophantine(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<Vec<Vec<Expr>>>;
}

impl DiophantineDriverContext for crate::Context {
    fn diop_merge_solution(
        &self,
        var: &[Expr],
        var_t: &[Expr],
        solution: &[Option<Expr>],
    ) -> Result<Option<Vec<Expr>>> {
        if solution.iter().any(Option::is_none) {
            return Ok(None);
        }
        let mut it = solution.iter().flatten();
        let mut k = 0;
        let mut sol = vec![];
        for v in var {
            if var_t.contains(v) {
                sol.push(
                    it.next()
                        .cloned()
                        .ok_or_else(|| Error::InvalidArgument("StopIteration".into()))?,
                );
            } else {
                k += 1;
                sol.push(self.int_symbol(&format!("n{k}"))?);
            }
        }
        for (val, symb) in sol.iter().zip(var) {
            if self.check_assumptions_of(val, symb) == Some(false) {
                return Ok(None);
            }
        }
        Ok(Some(sol))
    }
    fn diophantine(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<Vec<Vec<Expr>>> {
        self.check_all([eq])?;
        let eq = match eq.node() {
            Node::Compound(Compound::Equality, a) => self.sub_(&a[0], &a[1]),
            _ => eq.clone(),
        };
        let var = self.free_symbols_sorted(&self.expand_force(&eq));
        let mut syms_kept: Option<Vec<Expr>> = None;
        if let Some(syms) = syms.filter(|s| !s.is_empty()) {
            let syms: Vec<Expr> = syms.iter().filter(|i| var.contains(i)).cloned().collect();
            if syms != var {
                if let Some(i) = var.iter().find(|i| !syms.contains(i)) {
                    return Err(Error::Key(format!("{i:?}")));
                }
                let mut out = Uniq::default();
                for t in self.diophantine(&eq, param, None, permute)? {
                    let mut row = vec![];
                    for s in &syms {
                        let k = var.iter().position(|i| i == s);
                        let k = k.ok_or_else(|| Error::Key(format!("{s:?}")))?;
                        row.push(t[k].clone());
                    }
                    out.push(row);
                }
                return Ok(out.items);
            }
            syms_kept = Some(syms);
        }
        let (n, d) = self.as_numer_denom(&eq);
        if is_number(&n) {
            return Ok(vec![]);
        }
        let t_default = self.int_symbol("t")?;
        if !is_number(&d) {
            let mut dsol = Uniq::default();
            for s in self.diophantine(&d, Some(&t_default), None, false)? {
                dsol.push(s);
            }
            let good: Vec<Vec<Expr>> = self
                .diophantine(&n, Some(&t_default), None, false)?
                .into_iter()
                .filter(|s| !dsol.contains(s))
                .collect();
            let mut out = Uniq::default();
            for s in good {
                let reps: Vec<(Expr, Expr)> = var.iter().cloned().zip(s.iter().cloned()).collect();
                let v = self.mexpand_(&self.subs_dict(&d, &reps)?);
                let falsy = v.as_number().is_some_and(|x| x.is_zero());
                if !falsy {
                    out.push(s);
                }
            }
            return Ok(out.items);
        }
        let eq = self.factor_terms(&n, false, false, true);
        if is_number(&eq) {
            return Err(not_polynomial());
        }
        let eq = self.indep_mul_many(&eq, &var).1;
        let p = match self.poly_from_expr(&eq, &[])? {
            Ok(p) => p,
            Err(_) => return Err(not_polynomial()),
        };
        if p.gens.iter().any(is_number) {
            return Err(not_polynomial());
        }
        let eq = self.poly_as_expr(&p);
        if !self.diop_is_polynomial(&eq) {
            return Err(not_polynomial());
        }
        if let Ok((DiopType::HomogeneousTernaryQuadratic, data)) = self.classify_diop(&eq)
            && let [x, y, z] = data.free_symbols.as_slice()
            && data.coeff.0.len() == 3
        {
            let coefficient =
                |a: &Expr, b: &Expr| data.coeff.get(&self.mul_(vec![a.clone(), b.clone()]));
            let a = coefficient(x, y);
            if !a.is_zero() && a == coefficient(x, z) && a == coefficient(y, z) {
                // Set u=x+y and v=y+z. Then u*v=y^2. Nonzero u,v
                // have the same signed square-free part d; u=d*p^2,
                // v=d*q^2 and y=d*p*q, with the sign absorbed in p*q.
                // For a zero coordinate take p=0 or q=0 and let d
                // carry the other coordinate (including a negative one).
                let [d, p, q] = ["d", "p", "q"].map(|name| {
                    let mut name = name.to_string();
                    while var.iter().any(|v| crate::display::to_str(v) == name) {
                        name.push('_');
                    }
                    self.int_symbol(&name)
                });
                let (d, p, q) = (d?, p?, q?);
                let y = self.mul_(vec![d.clone(), p.clone(), q.clone()]);
                let x = self.sub_(&self.mul_(vec![d.clone(), self.pow_(&p, &self.int(2))]), &y);
                let z = self.sub_(&self.mul_(vec![d, self.pow_(&q, &self.int(2))]), &y);
                let solution = [Some(x), Some(y), Some(z)];
                return Ok(self
                    .diop_merge_solution(&var, &data.free_symbols, &solution)?
                    .into_iter()
                    .collect());
            }
        }
        let mut do_permute_signs = false;
        let mut do_permute_signs_var = false;
        let mut permute_few_signs = false;
        let terms: Vec<Expr> = match self.classify_diop(&eq) {
            Ok((t, dd)) => {
                if permute {
                    use DiopType as T;
                    let v = &dd.free_symbols;
                    let c = &dd.coeff;
                    if matches!(t, T::GeneralSumOfSquares | T::GeneralSumOfEvenPowers) {
                        do_permute_signs_var = true;
                    } else if matches!(
                        t,
                        T::HomogeneousTernaryQuadratic
                            | T::HomogeneousTernaryQuadraticNormal
                            | T::BinaryQuadratic
                    ) && (v.len() == 3 || v.len() == 2)
                    {
                        let mut xy_coeff = true;
                        for i in 0..v.len() {
                            for j in i + 1..v.len() {
                                let k = self.mul_(vec![v[i].clone(), v[j].clone()]);
                                xy_coeff = xy_coeff && !c.get(&k).is_zero();
                            }
                        }
                        let x_coeff = v.iter().all(|x| !c.get(x).is_zero());
                        if !(xy_coeff || x_coeff) {
                            do_permute_signs = true;
                        } else if !x_coeff {
                            permute_few_signs = true;
                        }
                    }
                }
                if t == DiopType::GeneralSumOfSquares {
                    vec![eq.clone()]
                } else {
                    match self.diop_factor_terms(&eq, param, syms_kept.as_deref(), permute)? {
                        Ok(ts) => ts,
                        Err(r) => return Ok(r),
                    }
                }
            }
            Err(Error::Type(_) | Error::RelationalTruth(_) | Error::NotImplemented(_)) => {
                match self.diop_factor_terms(&eq, param, syms_kept.as_deref(), permute)? {
                    Ok(ts) => ts,
                    Err(r) => return Ok(r),
                }
            }
            Err(e) => return Err(e),
        };
        let mut sols = Uniq::default();
        for base in terms {
            let (var_t, eq_type) = {
                let (t, dd) = self.classify_diop(&base)?;
                (dd.free_symbols, t)
            };
            let base = self.as_coeff_mul(&self.signsimp(&base, false)).1;
            let solution = self.diop_solve(&base, param)?;
            use DiopType as T;
            match (eq_type, solution) {
                (
                    T::Linear
                    | T::HomogeneousTernaryQuadratic
                    | T::HomogeneousTernaryQuadraticNormal
                    | T::GeneralPythagorean,
                    DiopSolution::Tuple(s),
                ) => {
                    if let Some(m) = self.diop_merge_solution(&var, &var_t, &s)? {
                        sols.push(m);
                    }
                }
                (
                    T::BinaryQuadratic
                    | T::GeneralSumOfSquares
                    | T::GeneralSumOfEvenPowers
                    | T::Univariate,
                    DiopSolution::Set(ss),
                ) => {
                    for s in ss {
                        let s: Vec<Option<Expr>> = s.into_iter().map(Some).collect();
                        if let Some(m) = self.diop_merge_solution(&var, &var_t, &s)? {
                            sols.push(m);
                        }
                    }
                }
                (t, _) => {
                    return Err(Error::NotImplemented(format!(
                        "unhandled type: {}",
                        t.name()
                    )));
                }
            }
        }
        if sols.is_empty() {
            let null: Vec<(Expr, Expr)> = var.iter().map(|v| (v.clone(), self.zero())).collect();
            if self.subs_dict(&eq, &null)?.is_zero()
                && var
                    .iter()
                    .all(|s| self.check_assumptions_of(&self.zero(), s) != Some(false))
            {
                sols.push(vec![self.zero(); var.len()]);
            }
        }
        let mut final_soln = Uniq::default();
        for sol in sols.items {
            let ints: Option<Vec<Z>> = sol.iter().map(as_z).collect();
            let Some(ints) = ints else {
                final_soln.push(sol);
                continue;
            };
            let to_e =
                |v: Vec<Z>| -> Vec<Expr> { v.into_iter().map(|i| self.integer(i)).collect() };
            // A linear or a mixed term changes with the sign of its variables.
            let solves = |values: &[Expr]| -> Result<bool> {
                let at: Vec<(Expr, Expr)> =
                    var.iter().cloned().zip(values.iter().cloned()).collect();
                Ok(self.subs_dict(&eq, &at)?.is_zero())
            };
            if do_permute_signs {
                for p in permute_signs(&ints) {
                    let p = to_e(p);
                    if solves(&p)? {
                        final_soln.push(p);
                    }
                }
            } else if permute_few_signs {
                let target = &ints[1] * &ints[0];
                for p in permute_signs(&ints) {
                    if &p[0] * &p[1] == target {
                        let p = to_e(p);
                        if solves(&p)? {
                            final_soln.push(p);
                        }
                    }
                }
            } else if do_permute_signs_var {
                for p in signed_permutations(&ints) {
                    final_soln.push(to_e(p));
                }
            } else {
                final_soln.push(sol);
            }
        }
        Ok(final_soln.items)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineDriverContextInternal {
    /// `expr.is_polynomial()` (in its free symbols).
    fn diop_is_polynomial(&self, e: &Expr) -> bool;
    fn diop_poly_in(&self, e: &Expr, syms: &[Expr]) -> bool;
    /// The `factor_list` step: `Ok(factors)`, or `Err(solutions)` of the
    /// equation divided by its rational constant.
    #[allow(clippy::type_complexity)]
    fn diop_factor_terms(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<std::result::Result<Vec<Expr>, Vec<Vec<Expr>>>>;
}

impl DiophantineDriverContextInternal for crate::Context {
    fn diop_is_polynomial(&self, e: &Expr) -> bool {
        let syms: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        if syms.is_empty() {
            return true;
        }
        self.diop_poly_in(e, &syms)
    }
    fn diop_poly_in(&self, e: &Expr, syms: &[Expr]) -> bool {
        let has = |x: &Expr| syms.iter().any(|s| crate::util::has(x, s));
        match e.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => true,
            Node::Add(xs) | Node::Mul(xs) => xs.iter().all(|x| self.diop_poly_in(x, syms)),
            Node::Pow([b, x]) => {
                if has(x) {
                    return false;
                }
                if has(b) {
                    return self.diop_poly_in(b, syms) && as_z(x).is_some_and(|k| !k.is_negative());
                }
                true
            }
            _ => syms.contains(e) || !has(e),
        }
    }
    #[allow(clippy::type_complexity)]
    fn diop_factor_terms(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<std::result::Result<Vec<Expr>, Vec<Vec<Expr>>>> {
        let (c, fl) = self.factor_list(eq, &[])?;
        let rational = matches!(
            c.as_number(),
            Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
        );
        if rational && !c.is_one() {
            let e2 = self.div_(eq, &c);
            return Ok(Err(self.diophantine(&e2, param, syms, permute)?));
        }
        Ok(Ok(fl.into_iter().map(|(b, _)| b).collect()))
    }
}
