use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsPreprocessingContextInternal {
    /// `_integer_basis(poly)`.
    fn integer_basis(&self, poly: &Poly) -> Option<BigInt>;
    /// `preprocess_roots(poly)`: `(coeff, poly)`.
    fn preprocess_roots(&self, poly: &Poly) -> Result<(Expr, Poly)>;
}

impl RootsPreprocessingContextInternal for crate::Context {
    fn integer_basis(&self, poly: &Poly) -> Option<BigInt> {
        let terms = self.poly_terms(poly);
        let mut monoms: Vec<i64> = terms.iter().map(|(m, _)| m[0] as i64).collect();
        let mut coeffs: Vec<BigInt> = terms
            .iter()
            .map(|(_, c)| is_int(c).expect("ZZ").to_big().abs())
            .collect();
        if coeffs[0] < *coeffs.last().unwrap() {
            coeffs.reverse();
            let n = monoms[0];
            monoms = monoms.iter().rev().map(|i| n - i).collect();
        } else {
            return None;
        }
        monoms.pop();
        coeffs.pop();
        if monoms.len() == 1 {
            let (r, exact) = bela_ntheory::integer_nthroot(&coeffs[0], monoms[0] as u32);
            return exact.then_some(r);
        }
        let g = coeffs.iter().fold(BigInt::zero(), |a, b| a.gcd(b));
        let divs = bela_ntheory::divisors(&g, false);
        let mut divs = divs.into_iter().skip(1).rev();
        let mut div = divs.next()?;
        'outer: loop {
            for (m, c) in monoms.iter().zip(&coeffs) {
                if !(c % num_traits::pow::pow(div.clone(), *m as usize)).is_zero() {
                    div = divs.next()?;
                    continue 'outer;
                }
            }
            return Some(div);
        }
    }
    fn preprocess_roots(&self, poly: &Poly) -> Result<(Expr, Poly)> {
        let mut coeff = self.one();
        let Ok((_, poly)) = self.poly_clear_denoms(poly, true) else {
            return Ok((coeff, poly.clone()));
        };
        let mut poly = self.poly_primitive(&poly)?.1;
        poly = self.poly_retract(&poly, false)?;
        if let Dom::Poly(_) = &poly.dom {
            let all_terms = bela_polys::densebasic::dmp_to_dict(&poly.rep, poly.gens.len() - 1)
                .iter()
                .all(|(_, c)| matches!(c, Coef::Poly(p) if p.terms.len() <= 1));
            // bela: a domain exponent too large to inject densely leaves
            // the coefficients in place (SymPy runs out of memory there).
            let injected = if all_terms {
                match self.poly_inject(&poly, false) {
                    Ok(p) => Some(p),
                    Err(Error::Memory) => None,
                    Err(e) => return Err(e),
                }
            } else {
                None
            };
            if let Some(injected) = injected {
                poly = injected;
                let monoms: Vec<Vec<usize>> =
                    self.poly_terms(&poly).into_iter().map(|(m, _)| m).collect();
                let ngens = poly.gens.len();
                let strips: Vec<Vec<i64>> = (0..ngens)
                    .map(|j| monoms.iter().map(|m| m[j] as i64).collect())
                    .collect();
                let mut gens: Vec<Expr> = poly.gens[1..].to_vec();
                let base = strips[0].clone();
                for (gn, strip) in poly.gens[1..].to_vec().iter().zip(&strips[1..]) {
                    let mut strip = strip.clone();
                    let mut reverse = false;
                    if strip[0] < *strip.last().unwrap() {
                        strip.reverse();
                        reverse = true;
                    }
                    let mut ratio: Option<i64> = None;
                    let mut ok = true;
                    for (a, b) in base.iter().zip(&strip) {
                        if *a == 0 && *b == 0 {
                            continue;
                        } else if *a == 0 || *b == 0 || b % a != 0 {
                            ok = false;
                            break;
                        }
                        let r = b.div_euclid(*a);
                        match ratio {
                            None => ratio = Some(r),
                            Some(x) if x != r => {
                                ok = false;
                                break;
                            }
                            _ => {}
                        }
                    }
                    if ok {
                        let Some(mut ratio) = ratio else {
                            return Err(unsupported("preprocess_roots with an empty strip"));
                        };
                        if reverse {
                            ratio = -ratio;
                        }
                        let i = poly.gens.iter().position(|g| g == gn).unwrap();
                        poly = match self.poly_eval(&poly, i, &self.one())? {
                            Ok(p) => p,
                            Err(_) => unreachable!("a multivariate poly"),
                        };
                        coeff = self.r_mul(&coeff, &self.r_pow_i(gn, -ratio));
                        gens.retain(|g| g != gn);
                    }
                }
                if !gens.is_empty() {
                    poly = self.poly_eject(&poly, &gens)?;
                }
            }
        }
        if poly.gens.len() == 1
            && poly.dom == Dom::ZZ
            && let Some(basis) = self.integer_basis(&poly)
        {
            let n = self.deg(&poly);
            let u = 0;
            let terms: Vec<(Vec<usize>, Coef)> = bela_polys::densebasic::dmp_to_dict(&poly.rep, u)
                .into_iter()
                .filter_map(|(m, c)| {
                    let Coef::Int(c) = c else { unreachable!("ZZ") };
                    let p = num_traits::pow::pow(basis.clone(), (n as usize) - m[0]);
                    let q = c.div_floor(&p);
                    (!q.is_zero()).then_some((m, Coef::Int(q)))
                })
                .collect();
            poly = Poly {
                rep: bela_polys::densebasic::dmp_from_dict(&terms, u, &Dom::ZZ),
                gens: poly.gens.clone(),
                dom: Dom::ZZ,
            };
            coeff = self.r_mul(
                &coeff,
                &self.number(Number::Integer(Integer::from_big(basis))),
            );
        }
        Ok((coeff, poly))
    }
}
