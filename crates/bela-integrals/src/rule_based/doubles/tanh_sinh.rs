//! Integrals over `0..1` by the tanh-sinh rule, also with an integrable
//! singularity at either end.
use num_complex::Complex64;

/// The step is halved this many times.
const LEVELS: usize = 8;
/// The relative difference of two levels at which the last one is taken; the
/// error is about its square.
const AGREE: f64 = 1e-9;
/// The relative change that ends the refinement early: the error of the next
/// value is far less, but this is what is known of it.
const SETTLED: f64 = 1e-12;

/// The way from 0 to 1.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Path {
    Straight,
    /// `u - i*u*(1-u)` for `u` in `0..1`: below a singularity on the line, as for
    /// an argument on a cut, whose values `evalf` takes from below.
    Below,
    /// `u + i*u*(1-u)`: away from a singularity just below the line.
    Above,
}

/// A singularity closer to the straight way than this, next to the depth of the
/// others, takes too many points.
const CLOSE: f64 = 0.2;

impl Path {
    /// The way for functions with singularities at the `1/z`, `None` where
    /// one is too close to both ways or between them.
    pub(super) fn among(singular: &[Complex64]) -> Option<Path> {
        let real = |z: &Complex64| z.re >= 1.0 && z.im == 0.0;
        let close = |z: &Complex64| z.re >= 1.0 && z.im.abs() <= 1e-12 * z.re;
        if singular
            .iter()
            .any(|z| (z - 1.0).norm() < 1e-9 || close(z) && !real(z))
        {
            return None;
        }
        // Where they lie over the line, next to how far the other ways go. The
        // ray from one of them away from 0, where the principal branch of a power
        // ends, meets no way that leaves it on the same side as the line does.
        let heights: Vec<f64> = singular
            .iter()
            .map(|z| 1.0 / z)
            .filter(|t| t.re > 0.0 && t.re < 1.0)
            .map(|t| t.im / (t.re * (1.0 - t.re)))
            .collect();
        let between = |low: f64, high: f64| heights.iter().any(|h| low < *h && *h < high);
        let distance = |way: f64| {
            let all = heights.iter().map(|h| (h - way).abs());
            all.fold(f64::INFINITY, f64::min)
        };
        if singular.iter().any(real) {
            return (!between(-1.05, 0.0)).then_some(Path::Below);
        }
        let mut best = (Path::Straight, distance(0.0));
        if best.1 < CLOSE {
            for (path, way, free) in [
                (Path::Below, -1.0, !between(-1.05, 0.0)),
                (Path::Above, 1.0, !between(0.0, 1.05)),
            ] {
                if free && distance(way) > best.1 {
                    best = (path, distance(way));
                }
            }
        }
        Some(best.0)
    }
}

/// A point on the path: `t` and `1 - t`, both exact also where they are tiny,
/// with their logarithms.
#[derive(Clone, Copy)]
pub(super) struct At {
    pub(super) t: Complex64,
    pub(super) rest: Complex64,
    pub(super) ln_t: Complex64,
    pub(super) ln_rest: Complex64,
}

impl At {
    /// The point for `u` in `0..1`, given by the logarithms of `u` and `1-u`,
    /// and `dt/du*u*(1-u)/(t*(1-t))` there.
    fn new(path: Path, ln_u: f64, ln_rest: f64) -> (At, Complex64) {
        let (u, rest) = (ln_u.exp(), ln_rest.exp());
        if path == Path::Straight {
            let at = At {
                t: u.into(),
                rest: rest.into(),
                ln_t: ln_u.into(),
                ln_rest: ln_rest.into(),
            };
            return (at, 1.0.into());
        }
        let side = if path == Path::Above { 1.0 } else { -1.0 };
        let (left, right) = (
            Complex64::new(1.0, side * rest),
            Complex64::new(1.0, -side * u),
        );
        let at = At {
            t: u * left,
            rest: rest * right,
            ln_t: ln_u + left.ln(),
            ln_rest: ln_rest + right.ln(),
        };
        (at, Complex64::new(1.0, side * (rest - u)) / (left * right))
    }
}

/// The integrals of `N` functions, and those of their sizes. `f` gives each
/// function multiplied by `t*(1-t)`, which falls at least like `t**decay.0`
/// and `(1-t)**decay.1`; `result` is the number that must settle;
/// its last change, far more than what is left, comes with them.
pub(super) fn integrals<const N: usize>(
    path: Path,
    decay: (f64, f64),
    f: impl Fn(At) -> [Complex64; N],
    result: impl Fn(&[Complex64; N]) -> Complex64,
) -> Option<([Complex64; N], [f64; N], f64)> {
    // `t = 1/(1 + exp(-pi*sinh(u)))`, to where the functions are below 1e-18.
    let end = |decay: f64| (42.0 / (std::f64::consts::PI * decay)).asinh();
    let (low, high) = (end(decay.0.min(1.0)), end(decay.1.min(1.0)));
    let mut sums = [Complex64::from(0.0); N];
    let mut sizes = [0.0; N];
    let mut before: Option<Complex64> = None;
    let mut step = 0.5;
    for level in 0..LEVELS {
        // Later levels add the points halfway between those there are.
        let (first, stride) = if level == 0 {
            (0.0, step)
        } else {
            (step, 2.0 * step)
        };
        let mut add = |u: f64| {
            let v = std::f64::consts::PI * u.sinh();
            let (ln_t, ln_rest) = (-(-v).exp().ln_1p(), -v.exp().ln_1p());
            let (at, weight) = At::new(path, ln_t, ln_rest);
            let weight = weight * std::f64::consts::PI * u.cosh();
            for (i, v) in f(at).into_iter().enumerate() {
                sums[i] += v * weight;
                sizes[i] += (v * weight).norm();
            }
        };
        let mut u = first;
        while u <= high {
            add(u);
            u += stride;
        }
        let mut u = first.max(stride - first);
        while u <= low {
            add(-u);
            u += stride;
        }
        let values = sums.map(|s| s * step);
        let value = result(&values);
        if !value.is_finite() {
            return None;
        }
        if let Some(before) = before {
            let change = (value - before).norm();
            let last = level + 1 == LEVELS;
            if change <= if last { AGREE } else { SETTLED } * value.norm() {
                bela_par::work::charge(1 << level);
                return Some((values, sizes.map(|s| s * step), change));
            }
        }
        before = Some(value);
        step /= 2.0;
    }
    None
}
