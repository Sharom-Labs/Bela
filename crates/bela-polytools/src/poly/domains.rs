use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyDomainsContext {
    /// `construct_domain(coeffs)`: `ZZ` or `QQ`, else a polynomial ring
    /// over one of them (`_construct_composite`). Floats, `I`, fraction
    /// fields and `EX` are not supported yet.
    fn construct_domain(&self, coeffs: &[Expr]) -> Result<(Dom, Vec<Coef>)>;
    /// `construct_domain(coeffs, field=field, composite=composite)`.
    fn construct_domain_opt(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> Result<(Dom, Vec<Coef>)>;
    /// `construct_domain(coeffs, field=field, composite=composite,
    /// extension=extension)`.
    fn construct_domain_ext(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
        extension: bool,
    ) -> Result<(Dom, Vec<Coef>)>;
    /// Infer the entries' domain without converting their monomials into
    /// machine-word storage. Used when an algorithm can discard some entries
    /// after domain inference (e.g. charpoly's off-SCC couplings).
    fn construct_domain_only(&self, coeffs: &[Expr]) -> Result<Dom>;
}

impl PolyDomainsContext for crate::Context {
    fn construct_domain(&self, coeffs: &[Expr]) -> Result<(Dom, Vec<Coef>)> {
        self.construct_domain_opt(coeffs, false, None)
    }
    fn construct_domain_opt(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> Result<(Dom, Vec<Coef>)> {
        self.construct_domain_ext(coeffs, field, composite, false)
    }
    fn construct_domain_ext(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
        extension: bool,
    ) -> Result<(Dom, Vec<Coef>)> {
        let comp = match self.construct_simple_ext(coeffs, field, extension)? {
            Simple::Domain(d, cs) => return Ok((d, cs)),
            Simple::Expression => None,
            Simple::Composite if composite == Some(false) => None,
            Simple::Composite => self.construct_composite_opt(coeffs, field, composite, true)?,
        };
        match comp {
            Some(r) => Ok(r),
            // `_construct_expression`
            None => {
                let dom = self.ex_domain();
                let out = coeffs
                    .iter()
                    .map(|c| expr_to_coef(c, &dom))
                    .collect::<Result<Vec<_>>>()?;
                Ok((dom, out))
            }
        }
    }
    fn construct_domain_only(&self, coeffs: &[Expr]) -> Result<Dom> {
        match self.construct_simple_ext(coeffs, false, false)? {
            Simple::Domain(dom, _) => Ok(dom),
            Simple::Expression => Ok(self.ex_domain()),
            Simple::Composite => Ok(with_sparse_exponents(|| {
                self.construct_composite_opt(coeffs, false, None, false)
            })?
            .map_or_else(|| self.ex_domain(), |(dom, _)| dom)),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyDomainsContextInternal {
    /// `_construct_simple`: `None` when a coefficient isn't a number.
    fn construct_simple(&self, coeffs: &[Expr]) -> Result<Option<(Dom, Vec<Coef>)>>;
    /// `_construct_simple(coeffs, opt)`.
    fn construct_simple_ext(&self, coeffs: &[Expr], field: bool, extension: bool)
    -> Result<Simple>;
    /// `_construct_composite`: a polynomial ring over `ZZ` or `QQ` in the
    /// generators of the coefficients, or `None` (for `EX`).
    fn construct_composite_opt(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
        convert: bool,
    ) -> Result<Option<(Dom, Vec<Coef>)>>;
}

impl PolyDomainsContextInternal for crate::Context {
    fn construct_simple(&self, coeffs: &[Expr]) -> Result<Option<(Dom, Vec<Coef>)>> {
        Ok(match self.construct_simple_ext(coeffs, false, false)? {
            Simple::Domain(d, cs) => Some((d, cs)),
            _ => None,
        })
    }
    fn construct_simple_ext(
        &self,
        coeffs: &[Expr],
        field: bool,
        extension: bool,
    ) -> Result<Simple> {
        let (mut rationals, mut floats, mut complexes, mut algebraics) =
            (false, false, false, false);
        let mut max_prec: Option<i64> = None;
        let mut float_prec = |p: i64| max_prec = Some(max_prec.map_or(p, |m| m.max(p)));
        let is_algebraic = |c: &Expr| {
            extension
                && crate::assume::is_number(c)
                && crate::assume::ask(c, crate::assume::Fact::Algebraic) == Some(true)
        };
        for c in coeffs {
            match c.node() {
                Node::Number(Number::Integer(_)) => {}
                Node::Number(Number::Rational(_)) => rationals = true,
                Node::Number(Number::Float(f)) => {
                    if algebraics {
                        return Ok(Simple::Expression);
                    }
                    floats = true;
                    float_prec(f.prec());
                }
                _ if self.pure_complex(c).is_some() => {
                    complexes = true;
                    let (x, y) = self.pure_complex(c).unwrap();
                    let (x, y) = (x.expr(self), y.expr(self));
                    // #30765: an infinite component cannot be converted to
                    // CC. Keep it symbolic in EX instead of choosing a
                    // numeric field and failing during mpf conversion.
                    if nonfinite_coefficient(&x) || nonfinite_coefficient(&y) {
                        return Ok(Simple::Expression);
                    }
                    let rational = |e: &Expr| {
                        matches!(
                            e.as_number(),
                            Some(Number::Integer(_) | Number::Rational(_))
                        )
                    };
                    if rational(&x) && rational(&y) {
                        let int = |e: &Expr| matches!(e.as_number(), Some(Number::Integer(_)));
                        if !(int(&x) && int(&y)) {
                            rationals = true;
                        }
                        continue;
                    }
                    floats = true;
                    for part in [x, y] {
                        if let Some(Number::Float(f)) = part.as_number() {
                            float_prec(f.prec());
                        }
                    }
                }
                _ if is_algebraic(c) => {
                    if floats {
                        return Ok(Simple::Expression);
                    }
                    algebraics = true;
                }
                _ => return Ok(Simple::Composite),
            }
        }
        if algebraics {
            let (d, cs) = self.construct_algebraic(coeffs)?;
            return Ok(Simple::Domain(d, cs));
        }
        let max_prec = max_prec.unwrap_or(53);
        let dom = match (floats, complexes, rationals || field) {
            (true, true, _) => Dom::CC(max_prec),
            (true, false, _) => Dom::RR(max_prec),
            (false, true, true) => Dom::QQ_I,
            (false, true, false) => Dom::ZZ_I,
            (false, false, true) => Dom::QQ,
            (false, false, false) => Dom::ZZ,
        };
        let out = coeffs
            .iter()
            .map(|c| expr_to_coef(c, &dom))
            .collect::<Result<Vec<_>>>()?;
        Ok(Simple::Domain(dom, out))
    }
    fn construct_composite_opt(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
        convert: bool,
    ) -> Result<Option<(Dom, Vec<Coef>)>> {
        let mut parts = vec![];
        for c in coeffs {
            parts.push(self.as_numer_denom(c).0);
        }
        for c in coeffs {
            parts.push(self.as_numer_denom(c).1);
        }
        let parts: Vec<Expr> = parts.iter().map(|e| self.expand_(e)).collect();
        self.poly_nc_exprs(&parts)?;
        // These generators describe coefficient arithmetic, not the outer
        // polynomial's degrees. Independent powers may remain whole here:
        // their sparse-ring gcd/cancellation is unchanged by that renaming.
        // Requested polynomial generators still use the normal degree checks.
        // An algorithm that only collects terms ([`KeptPowers::Any`]) keeps
        // any power whole.
        let mode = match KEPT_POWERS.get() {
            KeptPowers::Any => KeptPowers::Any,
            _ => KeptPowers::Independent,
        };
        let (polys, gens) =
            with_sparse_exponents(|| with_kept_powers(mode, || self.parallel_dict_no_gens(&parts)));
        if gens.is_empty() || gens.iter().any(nonfinite_coefficient) {
            // #30015/#30765: infinities and NaN are not indeterminates,
            // even when composite=True explicitly requests a ring.
            return Ok(None);
        }
        use crate::assume::{Fact, ask};
        if composite.is_none() {
            // An error the assumption query raises (an `_eval_evalf` that
            // fails) escapes `construct_domain` in SymPy.
            let pending = crate::build::deferred_error_pending();
            let algebraic = gens
                .iter()
                .any(|g| crate::assume::is_number(g) && ask(g, Fact::Algebraic) == Some(true));
            if !pending && let Some(e) = crate::build::take_deferred_error() {
                return Err(e);
            }
            if algebraic {
                return Ok(None);
            }
            let mut all_symbols = crate::hash::ExprSet::default();
            for g in &gens {
                let syms = self.free_symbols(g);
                if syms.iter().any(|x| all_symbols.contains(x)) {
                    return Ok(None);
                }
                all_symbols.extend(syms);
            }
        }
        let k = polys.len() / 2;
        let (numers, denoms) = polys.split_at(k);
        let zeros = vec![Integer::ZERO; gens.len()];
        if field
            || denoms
                .iter()
                .any(|d| d.len() > 1 || !d.iter().any(|(m, _)| *m == zeros))
        {
            // A fraction field over the ground of all the coefficients.
            let all: Vec<Expr> = numers
                .iter()
                .chain(denoms)
                .flat_map(|p| p.iter().map(|(_, c)| c.clone()))
                .collect();
            let ground = match self.construct_simple(&all)? {
                Some((g, _)) => g,
                None => return Ok(None),
            };
            let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), ground.clone());
            if !convert {
                return Ok(Some((Dom::Frac(ring), vec![])));
            }
            let to_poly = |p: &Vec<(Vec<Integer>, Expr)>| -> Result<Coef> {
                let terms = p
                    .iter()
                    .map(|(m, c)| Ok((m.clone(), expr_to_coef(c, &ground)?)))
                    .collect::<Result<Vec<_>>>()?;
                polynomial_from_terms(&ring, terms)
            };
            let mut result = vec![];
            for (n, d) in numers.iter().zip(denoms) {
                result.push(
                    bela_polys::domain::wide::fraction_from_polynomials(to_poly(n)?, to_poly(d)?)
                        .map_err(poly_err)?,
                );
            }
            return Ok(Some((Dom::Frac(ring), result)));
        }
        let mut numers: Vec<Vec<(Vec<Integer>, Expr)>> = numers.to_vec();
        let mut all = vec![];
        for (numer, denom) in numers.iter_mut().zip(denoms) {
            let d = denom.iter().find(|(m, _)| *m == zeros).unwrap().1.clone();
            for (_, c) in numer.iter_mut() {
                *c = self.div_(c, &d);
                all.push(c.clone());
            }
        }
        let ground = match self.construct_simple(&all)? {
            Some((g, _)) => g,
            None => return Ok(None),
        };
        let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), ground.clone());
        if !convert {
            return Ok(Some((Dom::Poly(ring), vec![])));
        }
        let result = numers
            .into_iter()
            .map(|numer| {
                let terms = numer
                    .iter()
                    .map(|(m, c)| Ok((m.clone(), expr_to_coef(c, &ground)?)))
                    .collect::<Result<Vec<_>>>()?;
                polynomial_from_terms(&ring, terms)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some((Dom::Poly(ring), result)))
    }
}
