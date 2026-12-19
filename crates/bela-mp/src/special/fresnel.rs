//! The Fresnel integrals `fresnels` and `fresnelc`
//! (`mpmath/functions/expintegrals.py`), as `1F2` series.

use super::ctx::{Kw, R};
use super::hyper::hyper;
use super::value::V;
use super::wrapped;

/// `-pi**2*z**4/16`.
fn arg(z: &V) -> R<V> {
    (-V::pi().pow(&V::int(2))? * z.pow(&V::int(4))?).div(&V::int(16))
}

/// The phase `pi*z**2/2` of a large argument needs twice its size in bits.
fn add_phase_bits(z: &V) -> R<()> {
    if z.isnan() || z.isinf() {
        return Ok(());
    }
    if let Some(size) = z.mag().filter(|size| *size > 2) {
        super::ctx::add_prec(crate::mpf::precision(&(size.clone() + size))?);
    }
    Ok(())
}

/// `ctx.fresnels(z)`.
pub(crate) fn fresnels(z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        if z.eq(&V::inf()) {
            return Ok(V::f(0.5));
        }
        if z.eq(&V::ninf()) {
            return Ok(V::f(-0.5));
        }
        add_phase_bits(&z)?;
        let c = (V::pi() * z.pow(&V::int(3))?).div(&V::int(6))?;
        let h = hyper(
            &[V::q(3, 4)],
            &[V::q(3, 2), V::q(7, 4)],
            &arg(&z)?,
            &Kw::default(),
        )?;
        Ok(c * h)
    })
}

/// `ctx.fresnelc(z)`.
pub(crate) fn fresnelc(z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        if z.eq(&V::inf()) {
            return Ok(V::f(0.5));
        }
        if z.eq(&V::ninf()) {
            return Ok(V::f(-0.5));
        }
        add_phase_bits(&z)?;
        let h = hyper(
            &[V::q(1, 4)],
            &[V::q(1, 2), V::q(5, 4)],
            &arg(&z)?,
            &Kw::default(),
        )?;
        Ok(&z * h)
    })
}
