//! Bit-exact agreement of `lambertw` with mpmath 1.3.0 on the vectors
//! from `gen/lambertw_vectors.py`.

use crate::mpf::Mpf;
use crate::special::{Num, lambertw};

fn mpf(s: &str) -> Mpf {
    let p: Vec<&str> = s.split(',').collect();
    Mpf::new(
        p[0].parse().unwrap(),
        p[1].parse().unwrap(),
        crate::exponent::Exponent::from(p[2].parse::<crate::int::Int>().unwrap()),
        p[3].parse().unwrap(),
    )
}

fn num(s: &str) -> Num {
    match s.strip_prefix('(') {
        Some(inner) => {
            let (a, b) = inner.strip_suffix(')').unwrap().split_once(';').unwrap();
            Num::C((mpf(a), mpf(b)))
        }
        None => Num::R(mpf(s)),
    }
}

#[test]
fn lambertw_vectors() {
    let mut bad = Vec::new();
    let mut n = 0;
    for line in include_str!("vectors.txt").lines() {
        let (lhs, want) = line.split_once(" => ").unwrap();
        let p: Vec<&str> = lhs.split(' ').collect();
        let (prec, k) = (p[0].parse().unwrap(), p[1].parse().unwrap());
        let got = lambertw(&num(p[2]), k, prec);
        n += 1;
        if got.as_ref().ok() != Some(&num(want)) {
            bad.push(format!("{line}\n    got {got:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {n} differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn lambertw_types() {
    let r = |x: f64| Num::R(crate::mpf::from_float(x, 0, crate::mpf::ROUND_FAST));
    assert!(matches!(lambertw(&r(2.0), 0, 53), Ok(Num::R(_))));
    assert!(matches!(lambertw(&r(-1.0), 0, 53), Ok(Num::C(_))));
    assert!(matches!(lambertw(&r(-0.2), -1, 53), Ok(Num::R(_))));
    assert_eq!(lambertw(&r(0.0), 1, 53), Ok(Num::R(Mpf::ninf())));
    assert_eq!(lambertw(&r(0.0), 0, 53), Ok(Num::R(Mpf::zero())));
}
