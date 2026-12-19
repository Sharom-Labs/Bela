//! Binary64 complex multiplication used by Expr.as_terms' coefficient key.
//!
//! CPython 3.14's `_Py_c_prod` (Objects/complexobject.c, PSF-2.0) recovers
//! infinities after a NaN+NaNj product, following C11 Annex G.5.1. Earlier
//! Python versions use just the four products. The bindings select their
//! interpreter's behavior once on initialization; standalone Rust uses C11.
//!
//! Before 3.14, `_Py_c_prod` computed each part as one C expression
//! (`a.real*b.real - a.imag*b.imag`), which compilers that contract
//! floating-point expressions (clang on arm64: python.org's and uv's macOS
//! builds) turn into a fused multiply-add, so the parts differ in the last
//! bits and a mathematically real product keeps a tiny imaginary part.
//! 3.14 stores the four products first, so nothing is fused. Whether and how
//! an interpreter fuses depends on its build, so the binding probes it
//! (`ProductForm::detect`).

use num_complex::Complex64;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

static INFINITY_RECOVERY: AtomicBool = AtomicBool::new(true);
static FORM: AtomicU8 = AtomicU8::new(ProductForm::Plain as u8);

/// How an interpreter's complex product rounds its two parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ProductForm {
    /// `(ac - bd, ad + bc)`, each product rounded.
    Plain = 0,
    /// `(fma(a, c, -bd), fma(a, d, bc))`: clang's contraction.
    FusedFirst = 1,
    /// `(fma(-b, d, ac), fma(b, c, ad))`: the other product fused.
    FusedSecond = 2,
}

impl ProductForm {
    const ALL: [ProductForm; 3] = [
        ProductForm::Plain,
        ProductForm::FusedFirst,
        ProductForm::FusedSecond,
    ];

    /// The parts of `z * w` before infinity recovery.
    fn parts(self, z: Complex64, w: Complex64) -> Complex64 {
        let (a, b, c, d) = (z.re, z.im, w.re, w.im);
        match self {
            ProductForm::Plain => Complex64::new(a * c - b * d, a * d + b * c),
            ProductForm::FusedFirst => Complex64::new(a.mul_add(c, -(b * d)), a.mul_add(d, b * c)),
            ProductForm::FusedSecond => Complex64::new((-b).mul_add(d, a * c), b.mul_add(c, a * d)),
        }
    }

    /// Operand pairs whose products tell the forms apart.
    pub fn probes() -> [(Complex64, Complex64); 4] {
        [
            (
                Complex64::new(0.9305791296111062, 0.24976491786059418),
                Complex64::new(0.4129404090082639, -0.11083208730500017),
            ),
            (Complex64::new(0.1, 0.7), Complex64::new(0.3, 1.0 / 3.0)),
            (
                Complex64::new(-1.2345678901234567, 0.987654321),
                Complex64::new(0.555555555555555, -1.75),
            ),
            (
                Complex64::new(std::f64::consts::PI, std::f64::consts::E),
                Complex64::new(std::f64::consts::SQRT_2, -std::f64::consts::LN_2),
            ),
        ]
    }

    /// The form that reproduces the interpreter's `products` of
    /// `probes()`; `Plain` when none does.
    pub fn detect(products: &[Complex64]) -> ProductForm {
        let probes = Self::probes();
        Self::ALL
            .into_iter()
            .find(|form| {
                probes.len() == products.len()
                    && probes
                        .iter()
                        .zip(products)
                        .all(|(&(z, w), p)| same_bits(form.parts(z, w), *p))
            })
            .unwrap_or(ProductForm::Plain)
    }
}

fn same_bits(x: Complex64, y: Complex64) -> bool {
    x.re.to_bits() == y.re.to_bits() && x.im.to_bits() == y.im.to_bits()
}

/// Select the interpreter's binary64 complex multiplication convention.
pub fn set_infinity_recovery(enabled: bool) {
    INFINITY_RECOVERY.store(enabled, Ordering::Relaxed);
}

/// Select how the interpreter rounds a complex product's parts.
pub fn set_product_form(form: ProductForm) {
    FORM.store(form as u8, Ordering::Relaxed);
}

fn product_form() -> ProductForm {
    match FORM.load(Ordering::Relaxed) {
        1 => ProductForm::FusedFirst,
        2 => ProductForm::FusedSecond,
        _ => ProductForm::Plain,
    }
}

pub fn multiply(z: Complex64, w: Complex64) -> Complex64 {
    product(
        z,
        w,
        INFINITY_RECOVERY.load(Ordering::Relaxed),
        product_form(),
    )
}

fn nan_to_zero(x: f64) -> f64 {
    if x.is_nan() { 0.0_f64.copysign(x) } else { x }
}

fn box_infinity(x: f64) -> f64 {
    (if x.is_infinite() { 1.0_f64 } else { 0.0_f64 }).copysign(x)
}

fn product(z: Complex64, w: Complex64, recover: bool, form: ProductForm) -> Complex64 {
    let (mut a, mut b, mut c, mut d) = (z.re, z.im, w.re, w.im);
    let (ac, bd, ad, bc) = (a * c, b * d, a * d, b * c);
    let mut r = form.parts(z, w);
    if recover && r.re.is_nan() && r.im.is_nan() {
        let mut recalc = false;
        if a.is_infinite() || b.is_infinite() {
            a = box_infinity(a);
            b = box_infinity(b);
            c = nan_to_zero(c);
            d = nan_to_zero(d);
            recalc = true;
        }
        if c.is_infinite() || d.is_infinite() {
            c = box_infinity(c);
            d = box_infinity(d);
            a = nan_to_zero(a);
            b = nan_to_zero(b);
            recalc = true;
        }
        if !recalc && [ac, bd, ad, bc].iter().any(|x| x.is_infinite()) {
            a = nan_to_zero(a);
            b = nan_to_zero(b);
            c = nan_to_zero(c);
            d = nan_to_zero(d);
            recalc = true;
        }
        if recalc {
            r = Complex64::new(
                f64::INFINITY * (a * c - b * d),
                f64::INFINITY * (a * d + b * c),
            );
        }
    }
    r
}

#[cfg(test)]
#[path = "python_complex/tests.rs"]
mod tests;
