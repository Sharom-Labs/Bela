//! Marshalling for the FLINT 3 dynamic library. The C bridge owns every
//! FLINT object; Rust passes only scalar integers, strings and exponent arrays.

use super::{FlintFactorization, GcdMode, IntegerPoly, rust_gcd};
use crate::densearith::dmp_neg;
use crate::densebasic::{Dmp, Monom, dmp_from_dict, dmp_ground_lc, dmp_zero_p};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::Gcd;
use crate::rings::SPoly;
use num_bigint::BigInt;
use num_traits::{ToPrimitive as _, Zero as _};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

pub(super) struct Flint;

#[repr(C)]
struct Term {
    exps: *const u64,
    large: *const c_char,
    small: i32,
}

type Sink =
    unsafe extern "C" fn(*mut c_void, usize, usize, i64, *const c_char, *const u64) -> c_int;

unsafe extern "C" {
    fn bela_flint_compute(
        operation: c_int,
        nvars: usize,
        a: *const Term,
        alen: usize,
        b: *const Term,
        blen: usize,
        data: *mut c_void,
        receiver: Sink,
    ) -> c_int;
}

enum Exponents {
    Uni(u64),
    Multi(Vec<u64>),
}

struct EncodedTerm {
    exps: Exponents,
    large: Option<CString>,
    small: i32,
}

impl EncodedTerm {
    fn new(exps: Exponents, coefficient: &Coef) -> Option<Self> {
        let Coef::Int(c) = coefficient else {
            return None;
        };
        let (small, large) = match c.to_i32() {
            Some(n) => (n, None),
            None => (0, Some(CString::new(c.to_str_radix(16)).ok()?)),
        };
        Some(Self { exps, large, small })
    }

    fn borrow(&self) -> Term {
        Term {
            exps: match &self.exps {
                Exponents::Uni(exponent) => ptr::from_ref(exponent),
                Exponents::Multi(exps) => exps.as_ptr(),
            },
            large: self.large.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            small: self.small,
        }
    }
}

impl IntegerPoly<'_> {}

fn encode(input: IntegerPoly<'_>) -> Option<Vec<EncodedTerm>> {
    fn leaf(f: &[Coef], exps: &mut Vec<u64>, terms: &mut Vec<EncodedTerm>) -> Option<()> {
        // The FLINT ABI normalizes the polynomial. The low-level dense
        // entry points also accept noncanonical source lists whose leading
        // zero changes strict results or errors. Keep those on Rust.
        if f.first().is_some_and(Coef::is_zero) {
            return None;
        }
        for (i, c) in f.iter().rev().enumerate() {
            if c.is_zero() {
                continue;
            }
            let exponents = if exps.is_empty() {
                Exponents::Uni(i as u64)
            } else {
                let mut m = Vec::with_capacity(exps.len() + 1);
                m.extend_from_slice(exps);
                m.push(i as u64);
                Exponents::Multi(m)
            };
            terms.push(EncodedTerm::new(exponents, c)?);
        }
        Some(())
    }
    fn visit(
        p: &Dmp,
        level: usize,
        exps: &mut Vec<u64>,
        terms: &mut Vec<EncodedTerm>,
    ) -> Option<()> {
        match p {
            Dmp::L(f) if level == 0 => leaf(f, exps, terms),
            Dmp::N(f) if level > 0 && !f.is_empty() => {
                if f.len() > 1 && dmp_zero_p(&f[0], level - 1) {
                    return None;
                }
                for (i, child) in f.iter().rev().enumerate() {
                    exps.push(i as u64);
                    visit(child, level - 1, exps, terms)?;
                    exps.pop();
                }
                Some(())
            }
            _ => None,
        }
    }
    let mut terms = Vec::new();
    let mut exps = Vec::new();
    match input {
        IntegerPoly::Uni(f) => leaf(f, &mut exps, &mut terms)?,
        IntegerPoly::Multi(f, level) => visit(f, level, &mut exps, &mut terms)?,
    }
    Some(terms)
}

#[derive(Default)]
struct Polynomial {
    power: usize,
    linear: Vec<(usize, Coef)>,
    terms: Vec<(Monom, Coef)>,
}

impl Polynomial {
    fn into_dense(self, level: usize) -> Dmp {
        if level != 0 {
            return dmp_from_dict(&self.terms, level, &Dom::ZZ);
        }
        let Some(degree) = self.linear.first().map(|(degree, _)| *degree) else {
            return Dmp::L(Vec::new());
        };
        let mut flat = Vec::with_capacity(degree + 1);
        // The bridge emits univariate terms in decreasing degree order.
        for (exp, coeff) in self.linear {
            flat.resize_with(degree - exp, || Dom::ZZ.zero());
            flat.push(coeff);
        }
        flat.resize_with(degree + 1, || Dom::ZZ.zero());
        Dmp::L(flat)
    }

    fn into_sparse(mut self, ring: &SPoly) -> SPoly {
        self.terms
            .extend(self.linear.into_iter().map(|(i, c)| (vec![i], c)));
        SPoly::from_terms(&ring.ring, self.terms)
    }
}

struct Output {
    nvars: usize,
    factorization: bool,
    constant: Option<Coef>,
    polynomials: Vec<Polynomial>,
}

unsafe extern "C" fn collect(
    data: *mut c_void,
    group: usize,
    power: usize,
    small: i64,
    large: *const c_char,
    exps: *const u64,
) -> c_int {
    // SAFETY: compute passes an exclusive pointer to its Output, uses this
    // callback synchronously and does not retain it or any output pointers.
    let out = unsafe { &mut *data.cast::<Output>() };
    let coeff = if large.is_null() {
        BigInt::from(small)
    } else {
        // SAFETY: the bridge provides a NUL-terminated fmpz_get_str result
        // which remains owned by FLINT and valid until the callback returns.
        let Some(coeff) = BigInt::parse_bytes(unsafe { CStr::from_ptr(large) }.to_bytes(), 16)
        else {
            return 0;
        };
        coeff
    };
    if out.factorization && power == 0 && group == 0 && exps.is_null() && out.constant.is_none() {
        out.constant = Some(Coef::Int(coeff));
        return 1;
    }
    if power == 0 || exps.is_null() {
        return 0;
    }
    let mut index = group;
    if out.factorization {
        let Some(i) = index.checked_sub(1) else {
            return 0;
        };
        index = i;
        if index == out.polynomials.len() {
            out.polynomials.push(Polynomial {
                power,
                ..Default::default()
            });
        }
    }
    let Some(poly) = out.polynomials.get_mut(index) else {
        return 0;
    };
    if poly.power != power {
        return 0;
    }
    // SAFETY: each emitted nonconstant record points to a live array with
    // exactly nvars entries, including the one-entry univariate buffer.
    if out.nvars == 1 {
        let Ok(exponent) = usize::try_from(unsafe { *exps }) else {
            return 0;
        };
        if poly
            .linear
            .last()
            .is_some_and(|(prev, _)| exponent >= *prev)
        {
            return 0;
        }
        poly.linear.push((exponent, Coef::Int(coeff)));
        return 1;
    }
    let Ok(monom) = unsafe { std::slice::from_raw_parts(exps, out.nvars) }
        .iter()
        .copied()
        .map(usize::try_from)
        .collect::<Result<Monom, _>>()
    else {
        return 0;
    };
    poly.terms.push((monom, Coef::Int(coeff)));
    1
}

fn compute(a: IntegerPoly<'_>, b: Option<IntegerPoly<'_>>, mode: GcdMode) -> Option<Output> {
    let nvars = a.level().checked_add(1)?;
    if b.is_some_and(|b| b.level() != a.level()) {
        return None;
    }
    let a = encode(a)?;
    let b = b.map_or(Some(None), |b| encode(b).map(Some))?;
    compute_encoded(nvars, &a, b.as_deref(), mode)
}

fn compute_encoded(
    nvars: usize,
    a: &[EncodedTerm],
    b: Option<&[EncodedTerm]>,
    mode: GcdMode,
) -> Option<Output> {
    let factorization = b.is_none();
    let a_terms: Vec<_> = a.iter().map(EncodedTerm::borrow).collect();
    let b_terms: Vec<_> = b
        .unwrap_or_default()
        .iter()
        .map(EncodedTerm::borrow)
        .collect();
    let mut output = Output {
        nvars,
        factorization,
        constant: None,
        polynomials: Vec::new(),
    };
    let operation = if factorization {
        0
    } else if mode == GcdMode::OnlyGcd {
        1
    } else {
        2
    };
    if !factorization {
        for _ in 0..3 {
            output.polynomials.push(Polynomial {
                power: 1,
                ..Default::default()
            });
        }
    }
    // SAFETY: the slices, their exponent arrays and any coefficient strings
    // are kept alive for the call. The bridge takes no ownership of them.
    let ok = unsafe {
        bela_flint_compute(
            operation,
            nvars,
            a_terms.as_ptr(),
            a_terms.len(),
            b_terms.as_ptr(),
            b_terms.len(),
            ptr::from_mut(&mut output).cast(),
            collect,
        )
    };
    (ok == 1).then_some(output)
}

impl Flint {
    pub(super) fn factor_flint(f: IntegerPoly<'_>) -> Option<FlintFactorization> {
        let res = compute(f, None, GcdMode::OnlyGcd)?;
        let k = &Dom::ZZ;
        let u = f.level();
        let mut content = res.constant?;
        let mut factors = Vec::with_capacity(res.polynomials.len());
        for poly in res.polynomials {
            let power = poly.power;
            let mut f = poly.into_dense(u);
            if k.is_negative(&dmp_ground_lc(&f, u, k)) {
                f = dmp_neg(&f, u, k);
                if power % 2 == 1 {
                    content = k.neg(&content);
                }
            }
            factors.push((f, power));
        }
        Some((content, factors))
    }

    pub(super) fn gcd_flint(
        a: IntegerPoly<'_>,
        b: IntegerPoly<'_>,
        mode: GcdMode,
    ) -> Option<Gcd<Dmp>> {
        let res = compute(a, Some(b), mode)?;
        let u = a.level();
        let k = &Dom::ZZ;
        let [h, a, b]: [_; 3] = res.polynomials.try_into().ok()?;
        let [h, a, b] = [h, a, b].map(|p| p.into_dense(u));
        if k.is_negative(&dmp_ground_lc(&h, u, k)) {
            Some((dmp_neg(&h, u, k), dmp_neg(&a, u, k), dmp_neg(&b, u, k)))
        } else {
            Some((h, a, b))
        }
    }

    pub(super) fn sparse_gcd_flint(a: &SPoly, b: &SPoly) -> Option<Gcd<SPoly>> {
        let nvars = a.ring.ngens();
        if a.ring != b.ring || nvars == 0 {
            return None;
        }
        let encode = |p: &SPoly| -> Option<Vec<EncodedTerm>> {
            p.terms
                .iter()
                .map(|(m, c)| {
                    // The univariate FLINT representation is dense. Preserve
                    // Rust's sparse path for shapes that would expand abruptly.
                    if m.len() != nvars || (nvars == 1 && m[0] >= p.terms.len().saturating_mul(8)) {
                        return None;
                    }
                    let exponents = if nvars == 1 {
                        Exponents::Uni(m[0] as u64)
                    } else {
                        Exponents::Multi(m.iter().map(|&e| e as u64).collect())
                    };
                    EncodedTerm::new(exponents, c)
                })
                .collect()
        };
        let res = compute_encoded(nvars, &encode(a)?, Some(&encode(b)?), GcdMode::Cofactors)?;
        let [h, f, g]: [_; 3] = res.polynomials.try_into().ok()?;
        let [h, f, g] = [h, f, g].map(|p| p.into_sparse(a));
        if Dom::ZZ.is_negative(&h.lc()) {
            Some((h.neg(), f.neg(), g.neg()))
        } else {
            Some((h, f, g))
        }
    }
}

// In the legacy integer heuristic, a gcd reconstructed from a cofactor
// can have a negative leading coefficient. FLINT always chooses the positive
// associate. Use Rust when the legacy sign is not guaranteed; QQ callers
// already make the result monic and scale both cofactors accordingly.
fn legacy_sign_is_positive(a: IntegerPoly<'_>, b: IntegerPoly<'_>) -> bool {
    let k = &Dom::ZZ;
    match (a, b) {
        (IntegerPoly::Uni(f), IntegerPoly::Uni(g)) => {
            let bound = |p: &[Coef]| -> Option<(BigInt, bool)> {
                let (head, tail) = p.split_first()?;
                let Coef::Int(head) = head else { return None };
                if head.is_zero() {
                    return None;
                }
                let mut max = head.magnitude();
                let mut uniform = true;
                for c in tail {
                    let Coef::Int(c) = c else { return None };
                    max = max.max(c.magnitude());
                    uniform &= c.is_zero() || c.sign() == head.sign();
                }
                Some((BigInt::from(max / head.magnitude()), uniform))
            };
            if f.is_empty() || g.is_empty() {
                return true;
            }
            let uniform = |p: &[Coef]| {
                let Coef::Int(head) = &p[0] else { return false };
                !head.is_zero()
                    && p[1..].iter().all(
                        |c| matches!(c, Coef::Int(c) if c.is_zero() || c.sign() == head.sign()),
                    )
            };
            if uniform(f) && uniform(g) {
                return true;
            }
            let Some((f, fu)) = bound(f) else {
                return false;
            };
            let Some((g, gu)) = bound(g) else {
                return false;
            };
            // Every heuristic evaluation point is at least 2*min(norm/|lc|)+4.
            // Above the root bound, each evaluation has the sign of its lc,
            // so the balanced-base interpolation of a cofactor cannot flip it.
            let lower: BigInt = 2 * (&f).min(&g) + 3;
            (fu || f < lower) && (gu || g < lower)
        }
        (IntegerPoly::Multi(f, u), IntegerPoly::Multi(g, _)) => {
            crate::densebasic::dmp_zero_p(f, u)
                || crate::densebasic::dmp_zero_p(g, u)
                || (!k.is_negative(&dmp_ground_lc(f, u, k))
                    && !k.is_negative(&dmp_ground_lc(g, u, k)))
        }
        _ => false,
    }
}

impl Flint {
    pub(super) fn gcd(a: IntegerPoly<'_>, b: IntegerPoly<'_>, mode: GcdMode) -> PResult<Gcd<Dmp>> {
        if mode != GcdMode::HeuristicCofactors && !legacy_sign_is_positive(a, b) {
            return rust_gcd(a, b, mode);
        }
        Self::gcd_flint(a, b, mode)
            .map(Ok)
            .unwrap_or_else(|| rust_gcd(a, b, mode))
    }

    pub(super) fn sparse_gcd(a: &SPoly, b: &SPoly) -> PResult<Gcd<SPoly>> {
        if Dom::ZZ.is_negative(&a.lc()) || Dom::ZZ.is_negative(&b.lc()) {
            return crate::rings::heugcd(a, b);
        }
        Self::sparse_gcd_flint(a, b)
            .map(Ok)
            .unwrap_or_else(|| crate::rings::heugcd(a, b))
    }
}
