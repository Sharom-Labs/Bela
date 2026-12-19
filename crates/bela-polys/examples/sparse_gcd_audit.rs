//! Profile the shared native engine leaf or the general cofactors entry.
//! Run with `leaf|cofactors`, number of variables, degree per variable, seed.
use std::time::Instant;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{Gen, PolyRing, SPoly, heugcd};

fn random(ring: &std::sync::Arc<PolyRing>, state: &mut u64, degree: usize) -> SPoly {
    let mut next = || {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 32
    };
    SPoly::from_terms(
        ring,
        (0..6).map(|_| {
            let c = next() as i64 % 2001 - 1000;
            let m = (0..ring.ngens())
                .map(|_| next() as usize % (degree + 1))
                .collect();
            (m, Coef::Int(c.into()))
        }),
    )
    .add(&SPoly::one(ring))
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n: usize = args.get(2).map(|v| v.parse().unwrap()).unwrap_or(12);
    let degree: usize = args.get(3).map(|v| v.parse().unwrap()).unwrap_or(3);
    let mut state: u64 = args.get(4).map(|v| v.parse().unwrap()).unwrap_or(1);
    let r = PolyRing::new(
        (0..n).map(|i| Gen::named(&format!("x{i}"))).collect(),
        Dom::ZZ,
    );
    let mut h = random(&r, &mut state, degree);
    let a = random(&r, &mut state, degree);
    let b = random(&r, &mut state, degree);
    let f = h.mul(&a);
    let g = h.mul(&b);
    if !Dom::ZZ.is_nonnegative(&h.lc()) {
        h = h.neg();
    }
    println!(
        "variables={n} degree={degree} terms={},{}",
        f.terms.len(),
        g.terms.len()
    );
    let start = Instant::now();
    let result = if args.get(1).is_some_and(|v| v == "leaf") {
        heugcd(&f, &g)
    } else {
        f.cofactors(&g)
    }
    .unwrap();
    println!("seconds={:.9}", start.elapsed().as_secs_f64());
    assert_eq!(result.0, h);
    assert_eq!(result.0.mul(&result.1), f);
    assert_eq!(result.0.mul(&result.2), g);
    println!("exact gcd and both cofactors verified");
}
