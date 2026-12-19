//! Solutions of `w**2 = A*x**2 + B*y**2` (`ldescent`, `descent` with
//! `gaussian_reduce`), Holzer reduction (`holzer`) and the integer core of
//! `base_solution_linear`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};
use bela_ntheory::factor::divisors;

use super::numbers::{
    Z, floordiv, nint_or_floor, pymod, remove_gcd, sgn, sqrt_mod, square_factor, z,
};
use crate::error::{Error, Result};

fn none_type() -> Error {
    Error::Type("cannot unpack non-iterable NoneType object".into())
}

/// `ldescent(A, B)`: `(w, x, y)` with `w**2 = A*x**2 + B*y**2`, or `None`.
pub fn ldescent(a: &Z, b: &Z) -> Result<Option<(Z, Z, Z)>> {
    if a.is_zero() || b.is_zero() {
        return Err(Error::InvalidArgument(
            "A and B must be non-zero integers".into(),
        ));
    }
    if a.abs() > b.abs() {
        let (w, y, x) = ldescent(b, a)?.ok_or_else(none_type)?;
        return Ok(Some((w, x, y)));
    }
    if a.is_one() {
        return Ok(Some((z(1), z(1), z(0))));
    }
    if b.is_one() {
        return Ok(Some((z(1), z(0), z(1))));
    }
    if *b == z(-1) {
        return Ok(None);
    }
    let Some(r) = sqrt_mod(a, b) else {
        return Ok(None);
    };
    let q = floordiv(&(&r * &r - a), b)?;
    if q.is_zero() {
        return Ok(Some((r, z(-1), z(0))));
    }
    for i in divisors(&q, false) {
        let (d, exact) = bela_ntheory::integer_nthroot(&floordiv(&q.abs(), &i)?, 2);
        if exact {
            let b0 = sgn(&q) * &i;
            let (ww, xx, yy) = ldescent(a, &b0)?.ok_or_else(none_type)?;
            let v = remove_gcd(&[-a * &xx + &r * &ww, &r * &xx - &ww, &yy * &b0 * &d])?;
            return Ok(Some((v[0].clone(), v[1].clone(), v[2].clone())));
        }
    }
    Ok(None)
}

/// `descent(A, B)`: `(x, y, z)` with `x**2 = A*y**2 + B*z**2` by Lagrange's
/// descent.
pub fn descent(a: &Z, b: &Z) -> Result<(Z, Z, Z)> {
    stacker::maybe_grow(64 * 1024, 1024 * 1024, || descent_(a, b))
}

fn descent_(a: &Z, b: &Z) -> Result<(Z, Z, Z)> {
    if a.abs() > b.abs() {
        let (x, y, zz) = descent(b, a)?;
        return Ok((x, zz, y));
    }
    if b.is_one() {
        return Ok((z(1), z(0), z(1)));
    }
    if a.is_one() {
        return Ok((z(1), z(1), z(0)));
    }
    if *b == -a {
        return Ok((z(0), z(1), z(1)));
    }
    if b == a {
        let (x, zz, y) = descent(&z(-1), a)?;
        return Ok((a * y, zz, x));
    }
    let w = sqrt_mod(a, b).ok_or_else(|| {
        Error::Type("unsupported operand type(s) for *: 'int' and 'NoneType'".into())
    })?;
    let (x0, z0) = gaussian_reduce(&w, a, b)?;
    let t = floordiv(&(&x0 * &x0 - a * &z0 * &z0), b)?;
    let t2 = square_factor(&t);
    let t1 = floordiv(&t, &(&t2 * &t2))?;
    let (x1, z1, y1) = descent(a, &t1)?;
    let v = remove_gcd(&[
        &x0 * &x1 + a * &z0 * &z1,
        &z0 * &x1 + &x0 * &z1,
        &t1 * &t2 * &y1,
    ])?;
    Ok((v[0].clone(), v[1].clone(), v[2].clone()))
}

/// `gaussian_reduce(w, a, b)`: a small `(x, z)` with `x = w*z (mod b)`.
pub fn gaussian_reduce(w: &Z, a: &Z, b: &Z) -> Result<(Z, Z)> {
    let a = a.abs();
    let dot = |u: &(Z, Z), v: &(Z, Z)| &u.0 * &v.0 + &a * &u.1 * &v.1;
    let mut u = (b.clone(), z(0));
    let mut v = if !(b * w).is_negative() {
        (w.clone(), z(1))
    } else {
        (-w, z(-1))
    };
    if b * b < w * w + &a {
        std::mem::swap(&mut u, &mut v);
    }
    loop {
        let dv = dot(&v, &v);
        if dot(&u, &u) <= dv {
            break;
        }
        let k = floordiv(&dot(&u, &v), &dv)?;
        let nv = (&u.0 - &k * &v.0, &u.1 - &k * &v.1);
        u = std::mem::replace(&mut v, nv);
    }
    let c = (&v.0 - &u.0, &v.1 - &u.1);
    let uu = dot(&u, &u);
    if dot(&c, &c) <= uu && uu <= dot(&u, &v) * 2 {
        return Ok(c);
    }
    Ok(u)
}

/// `holzer(x, y, z, a, b, c)`: a Holzer-reduced solution of `a*x**2 +
/// b*y**2 = c*z**2`.
pub fn holzer(x: &Z, y: &Z, zz: &Z, a: &Z, b: &Z, c: &Z) -> Result<(Z, Z, Z)> {
    let k = if c.is_odd() {
        c * 2
    } else {
        c.div_floor(&z(2))
    };
    let small = a * b * c;
    let mut step = 0;
    let (mut x, mut y, mut zz) = (x.clone(), y.clone(), zz.clone());
    let mut prev: Option<(Z, Z, Z)> = None;
    loop {
        let (t1, t2, t3) = (a * &x * &x, b * &y * &y, c * &zz * &zz);
        if &t1 + &t2 != t3 {
            return match prev {
                Some(p) if step > 0 => Ok(p),
                _ => Err(Error::InvalidArgument("bad starting solution".into())),
            };
        }
        let (x0, y0, z0) = (x.clone(), y.clone(), zz.clone());
        prev = Some((x0.clone(), y0.clone(), z0.clone()));
        if t1.clone().max(t2).max(t3) <= small {
            return Ok((x0, y0, z0));
        }
        let Some((u, v)) = base_solution_linear_int(&k, &y0, &-&x0)? else {
            return Ok((x0, y0, z0));
        };
        let p = -(a * &u * &x0 + b * &v * &y0);
        let q = c * &z0;
        let w = if c.is_even() {
            nint_or_floor(&p, &q)?
        } else {
            let mut w = floordiv(&p, &q)?;
            if (a * &u + b * &v + c * &w).is_odd() {
                w += 1;
            }
            w
        };
        let aa = a * &u * &u + b * &v * &v + c * &w * &w;
        let bb = a * &u * &x0 + b * &v * &y0 + c * &w * &z0;
        x = exact_div(&(&x0 * &aa - &u * &bb * 2), &k)?;
        y = exact_div(&(&y0 * &aa - &v * &bb * 2), &k)?;
        zz = exact_div(&(&z0 * &aa - &w * &bb * 2), &k)?;
        step += 1;
    }
}

/// `Rational(p, k)` asserted to be an integer.
fn exact_div(p: &Z, k: &Z) -> Result<Z> {
    let (q, r) = p.div_rem(k);
    if !r.is_zero() {
        return Err(Error::InvalidArgument("AssertionError".into()));
    }
    Ok(q)
}

/// `base_solution_linear(c, a, b)` without a parameter: `(x, y)` with
/// `a*x + b*y == c`, or `None`.
pub fn base_solution_linear_int(c: &Z, a: &Z, b: &Z) -> Result<Option<(Z, Z)>> {
    Ok(base_solution_linear_parts(c, a, b)?.map(|LinearParts { x0, y0, .. }| (x0, y0)))
}

/// `base_solution_linear(c, a, b, t)` as `x = x0 + xt*t`, `y = y0 + yt*t`.
pub struct LinearParts {
    pub x0: Z,
    pub xt: Z,
    pub y0: Z,
    pub yt: Z,
}

/// The parts of `base_solution_linear(c, a, b, t)`; `None` for no
/// solution.
pub fn base_solution_linear_parts(c: &Z, a: &Z, b: &Z) -> Result<Option<LinearParts>> {
    let v = remove_gcd(&[a.clone(), b.clone(), c.clone()])?;
    let (a, b, c) = (&v[0], &v[1], &v[2]);
    // `if b < 0: t = -t`
    let ts = if b.is_negative() { z(-1) } else { z(1) };
    if c.is_zero() {
        return Ok(Some(LinearParts {
            x0: z(0),
            xt: b * &ts,
            y0: z(0),
            yt: -a * &ts,
        }));
    }
    let (mut x0, mut y0, d) = if a.is_zero() && b.is_zero() {
        (z(0), z(1), z(0))
    } else {
        bela_ntheory::util::igcdex(&a.abs(), &b.abs())
    };
    x0 *= sgn(a);
    y0 *= sgn(b);
    if !pymod(c, &d)?.is_zero() {
        return Ok(None);
    }
    Ok(Some(LinearParts {
        x0: c * x0,
        xt: b * &ts,
        y0: c * y0,
        yt: -a * &ts,
    }))
}
