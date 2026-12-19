//! Euler/RK4 propagation independent of the calling runtime. The arithmetic
//! provider preserves the caller's numeric precision and callback exceptions;
//! no runtime object or lock is retained by the integration algorithm.

/// The companion ODE's rational coefficient functions, in descending order.
pub fn coefficients(
    f: &crate::Hf,
) -> crate::Result<Vec<(Vec<bela_core::Expr>, Vec<bela_core::Expr>)>> {
    let b = f.base();
    let order = f.ann.order();
    let fractions = crate::function::fracs(b, &f.ann)?;
    (0..order)
        .map(|i| {
            let r = b.fquo(&b.fneg(&fractions[i])?, &fractions[order])?;
            Ok((
                r.num.iter().map(|v| b.ground_sympy(v)).collect(),
                r.den.iter().map(|v| b.ground_sympy(v)).collect(),
            ))
        })
        .collect()
}

/// Numeric operations, not an extension to the native Host interface.
/// A provider evaluates the rational ODE coefficients in its number system.
pub trait Arithmetic {
    type Number: Clone;
    type Coefficient;
    type Error;
    fn number(&self, v: &Self::Number) -> Result<Self::Number, Self::Error>;
    fn integer(&self, v: i64) -> Self::Number;
    fn add(&self, a: &Self::Number, b: &Self::Number) -> Result<Self::Number, Self::Error>;
    fn sub(&self, a: &Self::Number, b: &Self::Number) -> Result<Self::Number, Self::Error>;
    fn mul(&self, a: &Self::Number, b: &Self::Number) -> Result<Self::Number, Self::Error>;
    fn div(&self, a: &Self::Number, b: &Self::Number) -> Result<Self::Number, Self::Error>;
    fn coefficient(
        &self,
        r: &Self::Coefficient,
        x: &Self::Number,
    ) -> Result<Self::Number, Self::Error>;
}

fn rhs<A: Arithmetic>(
    a: &A,
    red: &[A::Coefficient],
    x: &A::Number,
    y: &[A::Number],
) -> Result<A::Number, A::Error> {
    let mut sum = a.integer(0);
    for (i, r) in red.iter().enumerate() {
        let value = a.number(&a.coefficient(r, x)?)?;
        sum = a.add(&sum, &a.mul(&value, &y[i])?)?;
    }
    Ok(sum)
}

/// One source-ordered Euler step. `y0.len() >= red.len()` is checked by
/// the native boundary before calling this engine function.
pub fn euler<A: Arithmetic>(
    a: &A,
    red: &[A::Coefficient],
    x0: &A::Number,
    x1: &A::Number,
    y0: &[A::Number],
) -> Result<Vec<A::Number>, A::Error> {
    let aa = a.number(x0)?;
    let bb = a.number(x1)?;
    let y = y0
        .iter()
        .map(|v| a.number(v))
        .collect::<Result<Vec<_>, _>>()?;
    let h = a.sub(&bb, &aa)?;
    let mut f0 = y[1..].to_vec();
    f0.push(rhs(a, red, &aa, &y)?);
    (0..red.len())
        .map(|i| a.add(&y[i], &a.mul(&h, &f0[i])?))
        .collect()
}

/// One source-ordered fourth-order Runge-Kutta step. Do not combine
/// arithmetic calls: numeric providers may be runtime objects with callbacks.
pub fn rk4<A: Arithmetic>(
    a: &A,
    red: &[A::Coefficient],
    x0: &A::Number,
    x1: &A::Number,
    y0: &[A::Number],
) -> Result<Vec<A::Number>, A::Error> {
    let aa = a.number(x0)?;
    let bb = a.number(x1)?;
    let y = y0
        .iter()
        .map(|v| a.number(v))
        .collect::<Result<Vec<_>, _>>()?;
    let h = a.sub(&bb, &aa)?;
    let two = a.integer(2);
    let h2 = a.div(&h, &two)?;
    let mid = a.add(&aa, &h2)?;
    let end = a.add(&aa, &h)?;
    let mut f0 = y[1..].to_vec();
    f0.push(rhs(a, red, &aa, &y)?);
    let half = |f: &[A::Number]| -> Result<Vec<A::Number>, A::Error> {
        (0..red.len())
            .map(|i| a.add(&y[i], &a.div(&a.mul(&f[i], &h)?, &two)?))
            .collect()
    };
    let y1 = half(&f0)?;
    let mut f1 = y1[1..].to_vec();
    f1.push(rhs(a, red, &mid, &y1)?);
    let y2 = half(&f1)?;
    let mut f2 = y2[1..].to_vec();
    f2.push(rhs(a, red, &mid, &y2)?);
    let y3 = (0..red.len())
        .map(|i| a.add(&y[i], &a.mul(&f2[i], &h)?))
        .collect::<Result<Vec<_>, _>>()?;
    let mut f3 = y3[1..].to_vec();
    f3.push(rhs(a, red, &end, &y3)?);
    let six = a.integer(6);
    (0..red.len())
        .map(|i| {
            let sum = a.add(&f0[i], &a.mul(&two, &f1[i])?)?;
            let sum = a.add(&sum, &a.mul(&two, &f2[i])?)?;
            let sum = a.add(&sum, &f3[i])?;
            a.add(&y[i], &a.div(&a.mul(&h, &sum)?, &six)?)
        })
        .collect()
}

/// Propagate along a nonempty path, retaining every derivative vector.
/// Both the path and initial vector lengths are validated by the boundary.
pub fn path<A: Arithmetic>(
    a: &A,
    red: &[A::Coefficient],
    x0: &A::Number,
    points: &[A::Number],
    y0: &[A::Number],
    method: &str,
) -> Result<Vec<Vec<A::Number>>, A::Error> {
    let step = if method == "Euler" {
        euler::<A>
    } else {
        rk4::<A>
    };
    let mut sol = vec![step(a, red, x0, &points[0], y0)?];
    for i in 1..points.len() {
        let previous = sol.last().unwrap().clone();
        sol.push(step(a, red, &points[i - 1], &points[i], &previous)?);
    }
    Ok(sol)
}
