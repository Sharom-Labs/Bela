//! Tests of F4 against the definition of a reduced Groebner basis and
//! against Buchberger's algorithm.

use std::sync::Arc;

use num_bigint::BigInt;

use super::monomials::{Layout, Overflow, Table};
use super::{Terms, groebner, groebner_in};
use crate::domain::{Coef, Dom};
use crate::ff::FFDom;
use crate::groebnertools::{buchberger, f5b, is_groebner, is_reduced};
use crate::orderings::MonomialOrder;
use crate::rings::{Gen, PolyRing, SPoly};

mod rational;
mod systems;

const ORDERS: [MonomialOrder; 3] = [
    MonomialOrder::Lex,
    MonomialOrder::Grlex,
    MonomialOrder::Grevlex,
];

/// 2**30 + 3, below and above 2**32, and the largest prime below 2**64.
const PRIMES: [u64; 9] = [
    2,
    3,
    7,
    101,
    2_147_483_647,
    1_073_741_827,
    4_294_967_291,
    4_294_967_311,
    18_446_744_073_709_551_557,
];

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn ring(n: usize, p: u64, order: MonomialOrder) -> Arc<PolyRing> {
    let symbols = (0..n).map(|i| Gen::named(&format!("x{i}"))).collect();
    PolyRing::with_order(symbols, Dom::FF(FFDom::new(p.into(), true).into()), order)
}

fn polynomial(ring: &Arc<PolyRing>, terms: &[(Vec<usize>, i64)]) -> SPoly {
    let k = &ring.dom;
    SPoly::from_terms(
        ring,
        terms.iter().map(|(m, c)| {
            let c = k.convert_from(&Coef::int(*c), &Dom::ZZ).unwrap();
            (m.clone(), c)
        }),
    )
}

fn system(ring: &Arc<PolyRing>, polys: &systems::System) -> Vec<SPoly> {
    let mut polys: Vec<SPoly> = polys.iter().map(|f| polynomial(ring, f)).collect();
    polys.retain(|f| !f.is_zero());
    polys
}

fn f4(ring: &Arc<PolyRing>, polys: &[SPoly]) -> Vec<SPoly> {
    groebner_in(ring, polys)
        .unwrap()
        .expect("a word-size prime field")
}

/// Random polynomials, the coefficients spread over the whole field.
fn random(random: &mut Random, ring: &Arc<PolyRing>, p: u64) -> Vec<SPoly> {
    let n = ring.ngens();
    let count = 1 + random.below(4);
    let degree = 1 + random.below(3);
    (0..count)
        .map(|_| {
            let terms = 1 + random.below(4);
            SPoly::from_terms(
                ring,
                (0..terms).map(|_| {
                    let mut m = vec![0; n];
                    for _ in 0..random.below(degree + 1) {
                        m[random.below(n as u64) as usize] += 1;
                    }
                    let c = (random.below(1 << 31) << 32 | random.below(1 << 31)) % p;
                    (m, Coef::Mod(BigInt::from(c)))
                }),
            )
        })
        .filter(|f| !f.is_zero())
        .collect()
}

/// Compare on `trials` random systems. A few of them take Buchberger's
/// algorithm very long: those are left out.
fn compare(seed: u64, trials: usize) {
    let mut state = Random(seed);
    let mut compared = 0;
    for trial in 0..trials {
        let p = PRIMES[trial % PRIMES.len()];
        let order = ORDERS[trial / PRIMES.len() % 3];
        let ring = ring(1 + trial % 4, p, order);
        let polys = random(&mut state, &ring, p);
        let found = bela_par::work::limited(20_000, || buchberger(&polys, &ring));
        if let Some((expected, _)) = found {
            compared += 1;
            let context = format!("{order:?} modulo {p}: {polys:?}");
            assert_eq!(f4(&ring, &polys), expected.unwrap(), "{context}");
        }
    }
    assert!(20 * compared > 19 * trials, "{compared} of {trials}");
}

#[test]
fn random_systems_have_the_basis_of_buchberger() {
    compare(20_261_231, 3000);
}

/// The ideal's generators and the S-polynomials reduce to zero.
fn check(polys: &[SPoly], basis: &[SPoly]) {
    for f in polys {
        assert!(f.rem_many(basis).unwrap().is_zero());
    }
    assert!(is_groebner(basis).unwrap());
    let mut sorted = basis.to_vec();
    assert!(is_reduced(&mut sorted));
    sorted.reverse();
    assert_eq!(sorted, basis, "by decreasing leading monomial");
}

#[test]
fn classical_systems_have_reduced_bases() {
    for p in [32_003, 1_073_741_827] {
        for (name, polys, size) in [
            ("katsura-4", systems::katsura(4), 13),
            ("cyclic-5", systems::cyclic(5), 20),
            ("eco-6", systems::eco(6), 0),
            ("noon-4", systems::noon(4), 0),
        ] {
            let ring = ring(polys[0][0].0.len(), p, MonomialOrder::Grevlex);
            let polys = system(&ring, &polys);
            let basis = f4(&ring, &polys);
            check(&polys, &basis);
            if size != 0 {
                assert_eq!(basis.len(), size, "{name}");
            }
            assert_eq!(basis, f5b(&polys, &ring).unwrap(), "{name}");
        }
    }
}

#[test]
fn lexicographic_bases_of_classical_systems() {
    for polys in [systems::katsura(3), systems::cyclic(4), systems::eco(5)] {
        let ring = ring(polys[0][0].0.len(), 1_073_741_827, MonomialOrder::Lex);
        let polys = system(&ring, &polys);
        let basis = f4(&ring, &polys);
        check(&polys, &basis);
        assert_eq!(basis, buchberger(&polys, &ring).unwrap());
    }
}

#[test]
fn degenerate_ideals() {
    for order in ORDERS {
        for p in [2, 101, 4_294_967_311] {
            let ring = ring(2, p, order);
            let f = polynomial(&ring, &[(vec![1, 1], 1), (vec![0, 1], 1)]);
            let one = SPoly::one(&ring);
            assert_eq!(f4(&ring, &[]), []);
            assert_eq!(f4(&ring, &[SPoly::zero(&ring)]), []);
            let (itself, unit) = ([f.clone()], [one.clone()]);
            assert_eq!(f4(&ring, &itself), itself);
            let repeated = [f.clone(), SPoly::zero(&ring), f.clone()];
            assert_eq!(f4(&ring, &repeated), itself);
            assert_eq!(f4(&ring, &[f.clone(), one.clone()]), unit);
            // x*y + y and x*y + y + 1
            assert_eq!(f4(&ring, &[f.clone(), f.add(&one)]), unit);
        }
    }
    // The gcd in one variable: (x + 1)**2*x and (x + 1)*(x + 2).
    let ring = ring(1, 101, MonomialOrder::Lex);
    let a = polynomial(&ring, &[(vec![3], 1), (vec![2], 2), (vec![1], 1)]);
    let b = polynomial(&ring, &[(vec![2], 1), (vec![1], 3), (vec![0], 2)]);
    let gcd = polynomial(&ring, &[(vec![1], 1), (vec![0], 1)]);
    assert_eq!(f4(&ring, &[a, b]), [gcd]);
}

#[test]
fn exponents_near_the_packing_limits() {
    // x**e*y + 5*z**e and y*z + 7, whose S-polynomial has z**(e + 1).
    for limit in [1usize << 7, 1 << 15] {
        for order in ORDERS {
            let ring = ring(3, 101, order);
            for e in limit - 3..limit + 3 {
                let polys = [
                    polynomial(&ring, &[(vec![e, 1, 0], 1), (vec![0, 0, e], 5)]),
                    polynomial(&ring, &[(vec![0, 1, 1], 1), (vec![0, 0, 0], 7)]),
                ];
                assert_eq!(f4(&ring, &polys), buchberger(&polys, &ring).unwrap());
            }
        }
    }
    // Beyond the widest field there is no answer rather than a wrong one.
    let polys: Vec<Terms> = vec![vec![(vec![1 << 31, 0], 1)]];
    assert_eq!(groebner(&polys, 2, 101, MonomialOrder::Lex).unwrap(), None);
    let e = (1 << 31) - 1;
    let polys: Vec<Terms> = vec![
        vec![(vec![e, 1, 0], 1), (vec![0, 0, e], 5)],
        vec![(vec![0, 1, 1], 1), (vec![0, 0, 0], 7)],
    ];
    let result = groebner(&polys, 3, 101, MonomialOrder::Grevlex).unwrap();
    assert_eq!(result, None);
}

#[test]
fn an_inverse_order_and_other_domains_are_left_to_buchberger() {
    let ring = ring(2, 101, MonomialOrder::Igrlex);
    assert_eq!(groebner_in(&ring, &[]).unwrap(), None);
    let field = FFDom::new((BigInt::from(1) << 127) - 1, true);
    let ring = PolyRing::with_order(vec![], Dom::FF(field.into()), MonomialOrder::Lex);
    assert_eq!(groebner_in(&ring, &[]).unwrap(), None);
}

#[test]
fn packed_monomials_behave_as_exponent_vectors() {
    let mut state = Random(99);
    for n in 1..20 {
        for (bits, top) in [(8, 1u64 << 7), (16, 1 << 15), (32, 1 << 31)] {
            for order in ORDERS {
                let layout = Layout::new(n, bits, order).unwrap();
                for trial in 0..20 {
                    let bound = if trial % 2 == 0 { 4 } else { top };
                    let mut next =
                        || -> Vec<usize> { (0..n).map(|_| state.below(bound) as usize).collect() };
                    let (a, b) = (next(), next());
                    let pack = |m: &[usize]| {
                        let mut words = vec![];
                        layout.pack(m, &mut words).map(|()| words)
                    };
                    let (x, y) = (pack(&a).unwrap(), pack(&b).unwrap());
                    let (dx, dy) = (layout.degree(&x), layout.degree(&y));
                    assert_eq!(layout.unpack(&x), a);
                    assert_eq!(dx, a.iter().sum::<usize>() as u64);
                    assert_eq!(layout.compare((dx, &x), (dy, &y)), order.cmp(&a, &b));
                    let pairs = || a.iter().zip(&b);
                    assert_eq!(layout.divides(&x, &y), pairs().all(|(a, b)| a <= b));
                    let mut lcm = vec![];
                    layout.lcm(&x, &y, &mut lcm);
                    let expected: Vec<usize> = pairs().map(|(a, b)| *a.max(b)).collect();
                    assert_eq!(layout.unpack(&lcm), expected);
                    assert!(layout.divides(&x, &lcm) && layout.divides(&y, &lcm));
                    // The product, and the table's hash of it.
                    let product: Vec<usize> = pairs().map(|(a, b)| a + b).collect();
                    let (mut one, mut two) = (Table::new(), Table::new());
                    let i = one.insert(&layout, &y);
                    let mut out = vec![];
                    let done = two.insert_products(&layout, &x, &one, &[i], &mut out);
                    match pack(&product) {
                        Ok(words) => {
                            assert_eq!(done, Ok(()));
                            assert_eq!(two.insert(&layout, &words), out[0]);
                            assert_eq!(two.degree(out[0]), dx + dy);
                        }
                        Err(Overflow) => assert_eq!(done, Err(Overflow)),
                    }
                }
            }
        }
    }
    assert!(Layout::new(3, 8, MonomialOrder::Ilex).is_none());
}

#[test]
fn a_work_limit_stops_it() {
    let system = systems::katsura(6);
    for order in ORDERS {
        let ring = ring(7, 32_003, order);
        let polys = self::system(&ring, &system);
        let mut result = None;
        let found = bela_par::work::limited(200, || result = Some(groebner_in(&ring, &polys)));
        assert!(found.is_none() && result.is_some_and(|result| result.is_err()));
    }
}

#[test]
fn both_entries_give_the_basis() {
    use crate::groebner::{GPoly, MonomOrder, groebner};
    let system = systems::cyclic(4);
    for (order, same) in
        ORDERS
            .into_iter()
            .zip([MonomOrder::Lex, MonomOrder::Grlex, MonomOrder::Grevlex])
    {
        let ring = ring(4, 32_003, order);
        let polys = self::system(&ring, &system);
        let convert = |f: &SPoly| GPoly {
            terms: f
                .ordered_terms()
                .into_iter()
                .map(|(m, c)| (m.iter().map(|&e| e as u32).collect(), c))
                .collect(),
        };
        let input: Vec<GPoly> = polys.iter().map(convert).collect();
        let expected: Vec<GPoly> = f4(&ring, &polys).iter().map(convert).collect();
        assert_eq!(groebner(&input, &ring.dom, same).unwrap(), expected);
    }
}
