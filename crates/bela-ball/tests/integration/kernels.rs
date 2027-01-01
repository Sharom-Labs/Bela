//! Values at a usual precision against those at a much higher one, which has
//! other working precisions, reductions, and numbers of terms, and against
//! the machine's functions.
use bela_ball::{Ball, ComplexBall, Dyadic, Error, Int, Precision, Result};
use proptest::prelude::*;

type Function = (
    &'static str,
    fn(&Ball, Precision) -> Result<Ball>,
    fn(f64) -> f64,
);
const FUNCTIONS: [Function; 6] = [
    ("exp", Ball::exp, f64::exp),
    ("log", Ball::log, f64::ln),
    ("atan", Ball::atan, f64::atan),
    ("sin", Ball::sin, f64::sin),
    ("cos", Ball::cos, f64::cos),
    ("sqrt", Ball::sqrt, f64::sqrt),
];

fn p(bits: u32) -> Precision {
    Precision::new(bits).unwrap()
}
fn size(x: &Dyadic) -> i64 {
    x.exponent() + x.coefficient().bits() as i64
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    #[test]
    fn functions_contain_their_values_and_are_narrow(
        m in -(1i64 << 50)..(1i64 << 50), e in -95i64..-20, r in 0i64..3, bits in 64u32..500,
    ) {
        let m = Dyadic::new(Int::from(m), e).unwrap();
        let radius = Dyadic::new(Int::from(r), size(&m) - i64::from(bits)).unwrap();
        let x = Ball::new(m.clone(), radius.clone()).unwrap();
        for (name, f, machine) in FUNCTIONS {
            let value = match f(&x, p(bits)) {
                Ok(value) => value,
                Err(error) => {
                    prop_assert!(f(&Ball::exact(m.clone()), p(bits)).is_err() || r > 0);
                    prop_assert!(error != Error::ResourceLimit, "{name}");
                    continue;
                }
            };
            for end in [m.sub(&radius).unwrap(), m.clone(), m.add(&radius).unwrap()] {
                let exact = f(&Ball::exact(end), p(2 * bits + 300)).unwrap();
                prop_assert!(value.contains(&exact).unwrap(), "{name}({m:?})");
            }
            let near = machine(m.round_f64());
            let found = value.midpoint().round_f64();
            let machine_range = near.is_finite() && (near == 0.0 || near.is_normal());
            prop_assert!(
                !machine_range || (found - near).abs() <= 1e-9 * near.abs().max(1e-9),
                "{name}: {found} {near}"
            );
            // `exp` and the periodic functions have the absolute error of a large argument.
            let lost = size(&m).max(0) + 8 + i64::from(name == "sin" || name == "cos") * 64;
            prop_assert!(
                value.is_exact() || size(value.radius()) <= size(value.midpoint()) - i64::from(bits) + lost,
                "{name}({m:?}) at {bits}: {value:?}"
            );
        }
    }

    #[test]
    fn narrow_operations_contain_all_values(
        a in any::<i64>(), b in any::<i64>(), c in any::<i64>(), d in any::<i64>(),
        r in 0i64..1000, s in 0i64..1000, e in -80i64..80, bits in 64u32..200,
    ) {
        let long = |a: i64, b: i64| (Int::from(a) << 64) + Int::from(b);
        let ball = |n: Int, r: i64, e: i64| {
            Ball::new(Dyadic::new(n, e).unwrap(), Dyadic::new(Int::from(r), e + 20).unwrap()).unwrap()
        };
        prop_assume!(a.unsigned_abs() >> 30 != 0 && c.unsigned_abs() >> 30 != 0);
        let (x, y) = (ball(long(a, b), r, e), ball(long(c, d), s, 0));
        let ends = |x: &Ball| { let (a, b) = x.bounds().unwrap(); [Ball::exact(a), Ball::exact(b)] };
        type Operation = fn(&Ball, &Ball, Precision) -> Result<Ball>;
        let all: [Operation; 4] = [Ball::add, Ball::sub, Ball::mul, Ball::div];
        for f in all {
            let value = f(&x, &y, p(bits)).unwrap();
            for u in ends(&x) {
                for v in ends(&y) {
                    prop_assert!(value.contains(&f(&u, &v, p(800)).unwrap()).unwrap());
                }
            }
        }
    }

    #[test]
    fn complex_functions_contain_their_values(
        a in -4000i64..4000, b in -4000i64..4000, bits in 64u32..300,
    ) {
        prop_assume!(b != 0);
        let part = |n: i64| Ball::exact(Dyadic::new(Int::from(n), -9).unwrap());
        let z = ComplexBall { re: part(a), im: part(b) };
        type Operation = fn(&ComplexBall, Precision) -> Result<ComplexBall>;
        let all: [Operation; 8] = [
            ComplexBall::exp, ComplexBall::log, ComplexBall::sqrt, ComplexBall::sin,
            ComplexBall::cos, ComplexBall::sinh, ComplexBall::cosh, |z, p| z.root(3, p),
        ];
        for (k, f) in all.into_iter().enumerate() {
            let (value, exact) = (f(&z, p(bits)).unwrap(), f(&z, p(700)).unwrap());
            prop_assert!(value.re.contains(&exact.re).unwrap(), "{k}");
            prop_assert!(value.im.contains(&exact.im).unwrap(), "{k}");
        }
        let back = z.sqrt(p(bits)).unwrap();
        let back = back.mul(&back, p(bits)).unwrap();
        prop_assert!(back.re.contains(&z.re).unwrap() && back.im.contains(&z.im).unwrap());
    }
}
