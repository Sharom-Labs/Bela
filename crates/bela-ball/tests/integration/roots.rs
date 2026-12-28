use bela_ball::{Ball, ComplexBall as C, Dyadic, Error, Precision};
use proptest::prelude::*;

fn p(bits: u32) -> Precision {
    Precision::new(bits).unwrap()
}
fn ball(m: i64, r: i64, e: i64) -> Ball {
    let part = |c: i64| Dyadic::new(c.into(), e).unwrap();
    Ball::new(part(m), part(r)).unwrap()
}
fn boxed(re: (i64, i64), im: (i64, i64), e: i64) -> C {
    C {
        re: ball(re.0, re.1, e),
        im: ball(im.0, im.1, e),
    }
}
fn overlap(a: &C, b: &C) -> bool {
    a.re.overlaps(&b.re).unwrap() && a.im.overlaps(&b.im).unwrap()
}
fn contains(a: &C, b: &C) -> bool {
    a.re.contains(&b.re).unwrap() && a.im.contains(&b.im).unwrap()
}
fn by_logarithm(z: &C, q: u32, p: Precision) -> Result<C, Error> {
    let share = Ball::rational(1.into(), q.into(), p)?;
    z.log(p)?.scale(&share, p)?.exp(p)
}
/// Whether both radii are below `2**e`.
fn narrow(z: &C, e: i64) -> bool {
    let most = Dyadic::new(1.into(), e).unwrap();
    [&z.re, &z.im]
        .iter()
        .all(|x| x.radius().compare(&most).unwrap().is_lt())
}

proptest! {
    // A logarithm at some hundred bits is slow without optimization.
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// The corners of a rectangle have their principal roots in its root, by
    /// the logarithm, which knows nothing of the iteration.
    #[test]
    fn roots_of_rectangles(
        (a, b) in (-900i64..900, -900i64..900),
        (r, s) in (0i64..3, 0i64..3),
        q in prop_oneof![2u32..12, 90u32..1100],
        fine in prop_oneof![Just(0i64), Just(30), Just(200)],
        bits in 20u32..320,
    ) {
        // The center is a whole number, the radius is r/2**fine.
        let at = |m: i64, r: i64| Ball::new(
            Dyadic::new(m.into(), 0).unwrap(),
            Dyadic::new(r.into(), -fine).unwrap(),
        ).unwrap();
        let z = C { re: at(a, r), im: at(b, s) };
        let Ok(root) = z.root(q, p(bits)) else {
            prop_assert!(by_logarithm(&z, q, p(bits)).is_err());
            return Ok(());
        };
        let (x, y) = (z.re.bounds().unwrap(), z.im.bounds().unwrap());
        for re in [&x.0, &x.1] {
            for im in [&y.0, &y.1] {
                let corner = C { re: Ball::exact(re.clone()), im: Ball::exact(im.clone()) };
                let expected = by_logarithm(&corner, q, p(bits + 60)).unwrap();
                prop_assert!(overlap(&root, &expected));
                if fine > 0 && r + s > 0 && bits > 250 {
                    // Rounding is far below the radius of the input.
                    prop_assert!(contains(&root, &expected));
                }
            }
        }
        if r + s == 0 {
            prop_assert!(narrow(&root, 12 - i64::from(bits)));
            prop_assert!(contains(&root.pow_integer(q.into(), p(bits)).unwrap(), &z));
        }
    }

    #[test]
    fn roots_on_the_cut(a in 1i64..5000, q in 2u32..40, bits in 20u32..320) {
        let root = C::root_of_negative(&ball(-a, 0, 0), q, p(bits)).unwrap();
        // The limit from above.
        let above = boxed((-a, 0), (1, 0), 0);
        let above = C { im: ball(1, 0, -600), ..above };
        prop_assert!(overlap(&root, &by_logarithm(&above, q, p(bits)).unwrap()));
        prop_assert!(narrow(&root, 10 - i64::from(bits)));
    }
}

#[test]
fn sides_of_the_cut_and_exact_axes() {
    let below = C {
        re: ball(-8, 0, 0),
        im: ball(-1, 0, -300),
    };
    let above = below.conj();
    for q in [2, 3, 7] {
        for bits in [30, 200, 2000] {
            let root = above.root(q, p(bits)).unwrap();
            assert!(
                !root
                    .im
                    .bounds()
                    .unwrap()
                    .0
                    .compare(&Dyadic::integer(0).unwrap())
                    .unwrap()
                    .is_lt()
            );
            assert!(overlap(&root.conj(), &below.root(q, p(bits)).unwrap()));
        }
    }
    // Real roots of real numbers have no imaginary part at all.
    let eight = C::integer(8).unwrap().root(3, p(3000)).unwrap();
    assert!(eight.im.is_exact() && eight.im.midpoint().is_zero());
    assert!(eight.re.contains(&Ball::integer(2).unwrap()).unwrap());
    let i = C::root_of_negative(&ball(-4, 0, 0), 2, p(100)).unwrap();
    assert!(i.re.is_exact() && i.re.midpoint().is_zero());
    // Neither the cut nor zero may be inside.
    for z in [
        boxed((-4, 1), (0, 1), 0),
        boxed((0, 1), (0, 1), 0),
        C::integer(0).unwrap(),
        C::integer(-1).unwrap(),
    ] {
        for q in [2, 3] {
            assert_eq!(z.root(q, p(50)).unwrap_err(), Error::OutsideRealBranch);
        }
    }
    assert!(C::root_of_negative(&ball(-1, 1, 0), 3, p(50)).is_err());
}
