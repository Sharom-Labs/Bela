//! The stack-integer summator loop agrees bit for bit with the bigint loop.

use std::collections::BTreeMap;

use num_integer::Integer;

use super::super::hypsum::{Ty, summator_with};
use super::super::value::V;
use super::{CAP, Fx, SMALL};
use crate::int::Int;
use crate::mpf::{Rnd, from_float};

/// splitmix64: a fixed-seed stream for the law checks.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A signed integer of up to `limbs` limbs, often with all-ones or
    /// zero limbs (carries and borrows).
    fn int(&mut self, limbs: usize) -> Int {
        let n = (self.next() as usize) % (limbs + 1);
        let mut x = Int::from(0);
        for _ in 0..n {
            let limb = match self.next() % 4 {
                0 => u64::MAX,
                1 => 0,
                _ => self.next(),
            };
            x = (x << 64) + Int::from(limb);
        }
        if self.next() % 2 == 0 { -x } else { x }
    }
}

fn fx<const C: usize>(x: &Int) -> Fx<C> {
    Fx::<C>::from_big(x).expect("fits")
}

#[test]
fn fixed_arithmetic_matches_bigint() {
    arithmetic_law::<SMALL>(7);
    arithmetic_law::<CAP>(8);
}

fn arithmetic_law<const C: usize>(seed: u64) {
    let mut rng = Rng(seed);
    for _ in 0..20_000 {
        let (a, b) = (rng.int(C / 2 + 1), rng.int(C / 2 + 1));
        let (fa, fb) = (fx::<C>(&a), fx::<C>(&b));
        assert_eq!(fa.to_big(), a);
        assert_eq!(fa.bits(), a.bits() as i64);
        assert_eq!(fa.add(&fb).map(Fx::<C>::to_big), Some(&a + &b));
        assert_eq!(fa.sub(&fb).map(Fx::<C>::to_big), Some(&a - &b));
        let product = &a * &b;
        match fa.mul(&fb) {
            Some(p) => assert_eq!(p.to_big(), product),
            // Only a product that may not fit is refused.
            None => assert!(product.bits() > 64 * (C as u64 - 1)),
        }
        let k = (rng.next() % 600) as i64;
        assert_eq!(fa.shr(k).to_big(), crate::int::shr(&a, k));
        match fa.shl(k) {
            Some(x) => assert_eq!(x.to_big(), crate::int::shl(&a, k)),
            None => assert!(a.bits() as i64 + k > 64 * C as i64),
        }
        let wide = rng.int(C / 2 + 2);
        if wide.bits() > 0 {
            let q = fa.div_floor(&fx::<C>(&wide)).map(Fx::<C>::to_big);
            assert_eq!(q, Some(a.div_floor(&wide)), "{a} // {wide}");
            // Exact quotients and divisors that share the top limb.
            let exact = &a * &wide;
            if let Some(e) = Fx::<C>::from_big(&exact) {
                assert_eq!(
                    e.div_floor(&fx::<C>(&wide)).map(Fx::<C>::to_big),
                    Some(a.clone())
                );
            }
        }
        let d = (rng.next() as i64 >> (rng.next() % 63)) as i128;
        if d != 0 {
            let q = fa.div_floor_small(d).map(Fx::<C>::to_big);
            assert_eq!(q, Some(a.div_floor(&Int::from(d))));
        }
    }
}

#[test]
fn fixed_arithmetic_refuses_what_does_not_fit() {
    refuses::<SMALL>();
    refuses::<CAP>();
}

fn refuses<const C: usize>() {
    let top = (Int::from(1) << (64 * C)) - 1;
    assert!(Fx::<C>::from_big(&(&top + 1)).is_none());
    let t = fx::<C>(&top);
    assert!(t.add(&Fx::<C>::from_i128(1)).is_none());
    assert!(t.mul(&Fx::<C>::from_i128(2)).is_none());
    assert_eq!(
        t.neg().add(&Fx::<C>::from_i128(1)).unwrap().to_big(),
        Int::from(1) - &top
    );
}

fn real(x: f64) -> V {
    V::R(from_float(x, 53, Rnd::Nearest))
}

fn complex(re: f64, im: f64) -> V {
    V::C((
        from_float(re, 53, Rnd::Nearest),
        from_float(im, 53, Rnd::Nearest),
    ))
}

fn sum(p: usize, params: &[(V, Ty)], z: &V, wp: i64, fixed: bool) -> String {
    let coeffs: Vec<V> = params.iter().map(|(v, _)| v.clone()).collect();
    let types: Vec<Ty> = params.iter().map(|(_, t)| *t).collect();
    let mut mags: BTreeMap<i64, Option<i64>> = [(3, None), (40, None)].into_iter().collect();
    let r = summator_with(p, &coeffs, &types, z, 53, wp, 25, &mut mags, None, fixed);
    match r {
        Ok(s) => format!("{:?} {:?} {} {:?}", s.re, s.im, s.magn, mags),
        Err(e) => format!("error {e:?}"),
    }
}

/// Real and complex series, with integer, rational, real and complex
/// parameters, near cancellation (large negative arguments), at working
/// precisions that fit, that overflow part way (the bigint loop takes over)
/// and that never fit.
#[test]
fn fixed_summator_matches_bigint_summator() {
    let z = |n: i64| V::Z(Int::from(n));
    let q = |n: i64, d: i64| V::Q(Int::from(n), Int::from(d));
    let series: Vec<(usize, Vec<(V, Ty)>)> = vec![
        (0, vec![]),
        (0, vec![(z(1), Ty::Z)]),
        (1, vec![(q(1, 2), Ty::Q), (q(3, 2), Ty::Q)]),
        (2, vec![(z(-7), Ty::Z), (q(1, 3), Ty::Q), (z(2), Ty::Z)]),
        (1, vec![(real(0.3), Ty::R), (z(3), Ty::Z)]),
        (1, vec![(complex(0.5, 1.25), Ty::C), (q(5, 4), Ty::Q)]),
        (1, vec![(q(-1, 2), Ty::Q), (real(2.5), Ty::R)]),
        (0, vec![(complex(1.5, -0.5), Ty::C)]),
    ];
    let args = [
        real(0.75),
        real(-3.5),
        real(-40.0),
        real(-150.0),
        complex(-30.0, 12.0),
        complex(0.25, -0.5),
    ];
    let (mut total, mut errors) = (0, 0);
    for (p, params) in &series {
        for arg in &args {
            for wp in [60, 120, 230, 330, 700] {
                let bigint = sum(*p, params, arg, wp, false);
                let fixed = sum(*p, params, arg, wp, true);
                assert_eq!(fixed, bigint, "p={p} params={params:?} z={arg:?} wp={wp}");
                total += 1;
                errors += bigint.starts_with("error") as usize;
            }
        }
    }
    // The comparison is over sums, not over a wall of identical errors.
    assert!(errors * 10 < total, "{errors} of {total} series failed");
}

/// exp(-150) at 230 bits: the terms grow to about 2**216 before they
/// cancel, so the products outgrow 512-bit integers part way through and
/// the loop hands over; at 60 bits it runs to the end.
#[test]
fn fixed_loop_hands_over_part_way() {
    let wp = 230;
    let z = crate::int::shl(&Int::from(-150), wp);
    let zero = Int::from(0);
    let one = Int::from(1) << wp as usize;
    let run_at = |wp: i64, z: &Int, one: &Int| {
        let (mut n, mut pre, mut pim, mut sre, mut sim) =
            (1, one.clone(), Int::from(0), one.clone(), Int::from(0));
        let setup = super::Setup {
            wp,
            epsshift: 25,
            max: wp * 100,
            have_complex: false,
            have_complex_arg: false,
            zre: z,
            zim: &zero,
        };
        let mut series = super::Series {
            n: &mut n,
            pre: &mut pre,
            pim: &mut pim,
            sre: &mut sre,
            sim: &mut sim,
            aint: &mut [],
            bint: &mut [],
            arat: &mut [],
            brat: &mut [],
            areal: &mut [],
            breal: &mut [],
            acomplex: &mut [],
            bcomplex: &mut [],
        };
        let outcome = super::run_with::<SMALL>(&setup, &mut series, &mut BTreeMap::new()).unwrap();
        (outcome, n)
    };
    let (outcome, n) = run_at(wp, &z, &one);
    assert_eq!(outcome, super::Outcome::Resume);
    assert!(n > 1, "handed over at n = {n}");
    let (outcome, _) = run_at(
        60,
        &crate::int::shl(&Int::from(-150), 60),
        &(Int::from(1) << 60),
    );
    assert_eq!(outcome, super::Outcome::Converged);
}

/// Kernel timing, fixed loop against bigint loop. Not a regular test: run
/// `cargo test --release -p bela-mp --lib kernel_timing -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn fixed_loop_kernel_timing() {
    let q = |n: i64, d: i64| V::Q(Int::from(n), Int::from(d));
    type Case = (&'static str, usize, Vec<(V, Ty)>);
    let cases: Vec<Case> = vec![
        (
            "2F1 rational",
            2,
            vec![(q(1, 3), Ty::Q), (q(2, 3), Ty::Q), (q(5, 2), Ty::Q)],
        ),
        ("1F1 rational", 1, vec![(q(1, 2), Ty::Q), (q(3, 2), Ty::Q)]),
        (
            "1F2 real",
            1,
            vec![(real(0.3), Ty::R), (real(1.7), Ty::R), (real(2.2), Ty::R)],
        ),
        (
            "1F1 complex",
            1,
            vec![(complex(0.5, 1.25), Ty::C), (complex(1.5, -0.5), Ty::C)],
        ),
    ];
    for (name, p, params) in &cases {
        for (zname, z) in [("real", real(-0.75)), ("complex", complex(-3.0, 2.5))] {
            for wp in [83, 133, 233] {
                let mut t = [0.0; 2];
                for (slot, fixed) in [(0, false), (1, true)] {
                    let start = std::time::Instant::now();
                    for i in 0..300 {
                        let _ = sum(*p, params, &z, wp + (i % 3), fixed);
                    }
                    t[slot] = start.elapsed().as_secs_f64() * 1e6 / 300.0;
                }
                println!(
                    "{name:13} {zname:7} wp={wp}: bigint {:7.1} us, fixed {:7.1} us, {:.2}x",
                    t[0],
                    t[1],
                    t[0] / t[1]
                );
            }
        }
    }
}
