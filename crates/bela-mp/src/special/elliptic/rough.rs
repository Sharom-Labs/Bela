//! `R_J` to some ten digits in machine numbers, by quadrature of its integral
//! along a path that its branches follow. That is enough to tell on which
//! branch Carlson's algorithm is.

/// A complex machine number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rough(pub f64, pub f64);

impl Rough {
    fn plus(self, o: Rough) -> Rough {
        Rough(self.0 + o.0, self.1 + o.1)
    }
    fn times(self, o: Rough) -> Rough {
        Rough(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn scaled(self, k: f64) -> Rough {
        Rough(self.0 * k, self.1 * k)
    }
    fn size(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn inverse(self) -> Rough {
        let square = self.0 * self.0 + self.1 * self.1;
        Rough(self.0 / square, -self.1 / square)
    }
    /// The principal root (`+i` times a number for a negative one).
    fn root(self) -> Rough {
        let size = self.size();
        if size == 0.0 {
            return Rough(0.0, 0.0);
        }
        let half = ((size + self.0.abs()) / 2.0).sqrt();
        let other = self.1.abs() / (2.0 * half);
        let (re, im) = if self.0 >= 0.0 {
            (half, other)
        } else {
            (other, half)
        };
        Rough(re, if self.1 < 0.0 { -im } else { im })
    }
}

/// The Gauss-Kronrod rule of 7 and 15 points: point, Kronrod weight, and
/// Gauss weight.
#[expect(clippy::excessive_precision, reason = "the digits of the tables")]
const RULE: [(f64, f64, f64); 8] = [
    (
        0.991_455_371_120_812_639_2,
        0.022_935_322_010_529_224_96,
        0.0,
    ),
    (
        0.949_107_912_342_758_524_5,
        0.063_092_092_629_978_553_29,
        0.129_484_966_168_869_693_27,
    ),
    (
        0.864_864_423_359_769_072_8,
        0.104_790_010_322_250_183_84,
        0.0,
    ),
    (
        0.741_531_185_599_394_439_9,
        0.140_653_259_715_525_918_75,
        0.279_705_391_489_276_667_9,
    ),
    (
        0.586_087_235_467_691_130_3,
        0.169_004_726_639_267_902_83,
        0.0,
    ),
    (
        0.405_845_151_377_397_166_9,
        0.190_350_578_064_785_409_91,
        0.381_830_050_505_118_944_95,
    ),
    (
        0.207_784_955_007_898_467_6,
        0.204_432_940_075_298_892_41,
        0.0,
    ),
    (
        0.0,
        0.209_482_141_084_727_828_01,
        0.417_959_183_673_469_387_76,
    ),
];

fn rule(f: &impl Fn(f64) -> Rough, a: f64, b: f64) -> (Rough, f64) {
    let (middle, half) = (f64::midpoint(a, b), (b - a) / 2.0);
    let (mut fine, mut coarse) = (Rough(0.0, 0.0), Rough(0.0, 0.0));
    for (point, kronrod, gauss) in RULE {
        let mut value = f(middle + half * point);
        if point > 0.0 {
            value = value.plus(f(middle - half * point));
        }
        fine = fine.plus(value.scaled(kronrod * half));
        coarse = coarse.plus(value.scaled(gauss * half));
    }
    (fine, fine.plus(coarse.scaled(-1.0)).size())
}

/// The integral of `f` from 0 to 1, divided where the error is large, which is
/// often near 0. `None` if it takes too many parts.
fn integral(f: impl Fn(f64) -> Rough) -> Option<Rough> {
    const MOST_PARTS: usize = 400;
    const SMALL: f64 = 1e-10;
    let mut total = Rough(0.0, 0.0);
    let mut open = vec![(0.0, 1.0)];
    for _ in 0..MOST_PARTS {
        let Some((a, b)) = open.pop() else {
            return Some(total);
        };
        let (value, error) = rule(&f, a, b);
        if !error.is_finite() {
            return None;
        }
        if error <= SMALL * value.size().max(1.0) {
            total = total.plus(value);
        } else {
            let middle = if a == 0.0 {
                b / 8.0
            } else {
                f64::midpoint(a, b)
            };
            open.extend([(middle, b), (a, middle)]);
        }
    }
    None
}

/// `R_J` of arguments of which the largest is about 1: the integral from 0
/// straight to `end`, and on parallel to the real axis.
pub(super) fn rj(arguments: [Rough; 4], end: Rough) -> Option<Rough> {
    let integrand = |t: Rough| {
        let [x, y, z, p] = arguments.map(|v| v.plus(t));
        x.root().times(y.root()).times(z.root()).times(p).inverse()
    };
    // t = end*u^2, since one argument may be 0.
    let near = integral(|u| integrand(end.scaled(u * u)).times(end).scaled(2.0 * u))?;
    // t = end + (u/(1 - u))^2.
    let far = integral(|u| {
        let left = 1.0 - u;
        let w = u / left;
        integrand(end.plus(Rough(w * w, 0.0))).scaled(2.0 * w / (left * left))
    })?;
    let value = near.plus(far).scaled(1.5);
    value.size().is_finite().then_some(value)
}
