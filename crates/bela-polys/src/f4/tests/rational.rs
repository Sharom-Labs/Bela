//! Bases over the rational numbers, and what their proof rejects.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::One as _;

use super::*;
use crate::domain::PResult;
use crate::f4::proof::{Verdict, prove};
use crate::f4::rational::{Candidate, IntegralTerms, LANES, Primes, Remainders, Trace, generators};
use crate::f4::{over_rationals, turns};
use crate::groebnertools::Completion;

/// The first prime that the algorithm takes.
const FIRST: i64 = 4_294_967_291;

fn rational_ring(n: usize, order: MonomialOrder) -> Arc<PolyRing> {
    let symbols = (0..n).map(|i| Gen::named(&format!("x{i}"))).collect();
    PolyRing::with_order(symbols, Dom::QQ, order)
}

/// The basis by F4, also where Buchberger's algorithm would do.
fn proved(ring: &Arc<PolyRing>, polys: &[SPoly]) -> PResult<Vec<SPoly>> {
    Ok(over_rationals(ring, polys)?.expect("a proof"))
}

/// Three quadrics in three variables, with coefficients of 1,300 bits.
fn long_coefficients() -> (Arc<PolyRing>, Vec<SPoly>) {
    let ring = rational_ring(3, MonomialOrder::Grevlex);
    let mut state = Random(400);
    let mut coefficient = || {
        let digits = (0..44).map(|_| state.below(1 << 30));
        let n = digits.fold(BigInt::one(), |n, d| (n << 30) + d);
        Coef::Rat(BigRational::from_integer(n))
    };
    let monomials = [
        [2, 0, 0],
        [1, 1, 0],
        [0, 2, 0],
        [0, 1, 1],
        [0, 0, 2],
        [0, 0, 1],
        [0, 0, 0],
    ];
    let polys = [(); 3].map(|()| {
        let terms = monomials.map(|m| (m.to_vec(), coefficient()));
        SPoly::from_terms(&ring, terms)
    });
    (ring, polys.to_vec())
}

fn katsura(n: usize) -> (Arc<PolyRing>, Vec<SPoly>) {
    let ring = rational_ring(n + 1, MonomialOrder::Grevlex);
    let polys = systems::katsura(n);
    let polys = polys.iter().map(|f| polynomial(&ring, f)).collect();
    (ring, polys)
}

#[test]
fn long_coefficients_are_left_to_buchberger() {
    let (ring, polys) = long_coefficients();
    // Measured: 2.35 million, 0.2 seconds where F4 took 102.
    let found = bela_par::work::limited(3_000_000, || groebner_in(&ring, &polys));
    let (basis, used) = found.expect("F4 was started");
    assert!(
        used > 1_000_000,
        "{used} show nothing about long coefficients"
    );
    assert_eq!(basis.unwrap().unwrap(), buchberger(&polys, &ring).unwrap());
}

thread_local! {
    /// How often the host is asked before it says that the user stopped the
    /// computation, which it keeps saying; and whether it has.
    static PATIENCE: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn interrupted() -> bool {
    let left = PATIENCE.get();
    PATIENCE.set(left.map(|n| n.saturating_sub(1)));
    TOLD.set(TOLD.get() || left == Some(0));
    left == Some(0)
}

#[test]
fn an_interrupt_ends_the_trial_and_what_follows() {
    bela_par::work::install_poll(interrupted);
    let (ring, polys) = katsura(6);
    let mut stopped = 0;
    let mut patience = 0;
    loop {
        PATIENCE.set(Some(patience));
        TOLD.set(false);
        let result = groebner_in(&ring, &polys);
        PATIENCE.set(None);
        bela_par::work::resume();
        if !TOLD.get() {
            assert!(result.unwrap().is_some());
            break;
        }
        assert!(result.is_err(), "went on after question {patience}");
        stopped += 1;
        patience += 1 + patience / 3;
    }
    // The trial asks a few times, F4 more often.
    assert!(stopped > 9, "{stopped}");
    // So does a limit of the caller, which is not taken for the trial's.
    let mut failed = false;
    let found = bela_par::work::limited(500, || failed = groebner_in(&ring, &polys).is_err());
    assert!(failed && found.is_none());
}

/// Buchberger's algorithm can be stopped anywhere, and F4 is given up for it.
#[test]
fn turns_give_the_first_basis() {
    let (ring, polys) = katsura(4);
    let expected = buchberger(&polys, &ring).unwrap();
    for step in [0, 7, 300] {
        let mut completion = Completion::new(&polys, &ring);
        let mut turns = 0;
        let basis = loop {
            let budget = 1 + step * turns;
            if let Some((basis, _)) = bela_par::work::limited(budget, || completion.go_on()) {
                break basis.unwrap();
            }
            turns += 1;
            if step == 0 && turns == 50 {
                // Too little for a step, which must not do any harm.
                break completion.go_on().unwrap();
            }
        };
        assert!(turns > 3, "{turns}");
        assert_eq!(basis, expected);
    }
    let completion = || Completion::new(&polys, &ring);
    let endless = || loop {
        turns::long(100_000)?;
    };
    assert_eq!(turns::against(completion(), endless).unwrap(), expected);
    let nothing = || Ok(None);
    assert_eq!(turns::against(completion(), nothing).unwrap(), expected);
    let first = || Ok(Some(vec![]));
    assert_eq!(turns::against(completion(), first).unwrap(), []);
    // A limit ends both.
    let mut failed = false;
    let against = || failed = turns::against(completion(), endless).is_err();
    assert!(bela_par::work::limited(2_000, against).is_none());
    assert!(failed);
}

#[test]
fn random_systems_have_the_basis_of_buchberger() {
    let mut state = Random(1231);
    let mut compared = 0;
    let trials = 1500;
    for trial in 0..trials {
        let order = ORDERS[trial % 3];
        let n = 1 + trial / 3 % 4;
        let ring = rational_ring(n, order);
        // Now and then coefficients of a hundred digits.
        let long = trial % 10 == 0;
        let field = super::ring(n, 19, order);
        let mut polys = vec![];
        for f in random(&mut state, &field, 19) {
            let mut terms = vec![];
            for (m, c) in &f.terms {
                let Coef::Mod(c) = c else { unreachable!() };
                let mut numerator: BigInt = c - 9;
                if long {
                    numerator = numerator * (BigInt::one() << 333) + state.below(1 << 30);
                }
                let denominator = BigInt::from(1 + state.below(7));
                let c = BigRational::new(numerator, denominator);
                terms.push((m.clone(), Coef::Rat(c)));
            }
            polys.push(SPoly::from_terms(&ring, terms));
        }
        polys.retain(|f| !f.is_zero());
        let (expected, finished) = bela_par::work::limited(20_000, || buchberger(&polys, &ring));
        if finished.is_none() {
            continue;
        }
        let (result, finished) = bela_par::work::limited(10_000_000, || proved(&ring, &polys));
        if finished.is_none() {
            continue;
        }
        compared += 1;
        let result = result.unwrap();
        assert_eq!(result, expected.unwrap(), "{order:?}: {polys:?}");
    }
    assert!(20 * compared > 19 * trials, "{compared} of {trials}");
}

#[test]
fn classical_systems_have_reduced_bases() {
    for polys in [
        systems::katsura(4),
        systems::cyclic(5),
        systems::eco(6),
        systems::noon(4),
    ] {
        for order in [MonomialOrder::Grlex, MonomialOrder::Grevlex] {
            let ring = rational_ring(polys[0][0].0.len(), order);
            let polys: Vec<SPoly> = polys.iter().map(|f| polynomial(&ring, f)).collect();
            check(&polys, &proved(&ring, &polys).unwrap());
        }
    }
}

/// `x**2 - y` and `x + p*y`, the second one with the first added. Modulo `p`
/// one of the two solutions is lost: the basis is `x, y`.
fn deceptive() -> systems::System {
    vec![
        vec![(vec![2, 0], 1), (vec![0, 1], -1)],
        vec![(vec![2, 0], 1), (vec![1, 0], 1), (vec![0, 1], FIRST - 1)],
    ]
}

#[test]
fn a_prime_that_loses_a_solution_is_found_out() {
    for order in ORDERS {
        let ring = rational_ring(2, order);
        let polys: Vec<SPoly> = deceptive().iter().map(|f| polynomial(&ring, f)).collect();
        let basis = proved(&ring, &polys).unwrap();
        assert_eq!(basis, buchberger(&polys, &ring).unwrap());
        check(&polys, &basis);
        assert_eq!(basis.iter().map(|f| f.terms.len()).sum::<usize>(), 4);
    }
}

#[test]
fn a_constant_generates_everything() {
    let ring = rational_ring(2, MonomialOrder::Lex);
    let square = vec![(vec![2, 0], 1)];
    let seven = vec![(vec![0, 0], 7)];
    // x - 1 and x - 2 have no common root either.
    let near = vec![(vec![1, 0], 1), (vec![0, 0], -1)];
    let far = vec![(vec![1, 0], 1), (vec![0, 0], -2)];
    for system in [
        vec![square, seven.clone()],
        vec![seven.clone(), seven],
        vec![near, far],
    ] {
        let polys: Vec<SPoly> = system.iter().map(|f| polynomial(&ring, f)).collect();
        assert_eq!(proved(&ring, &polys).unwrap(), [SPoly::one(&ring)]);
    }
}

#[test]
fn a_trace_that_leaves_something_out_is_rejected() {
    let order = MonomialOrder::Grevlex;
    let layout = Layout::homogeneous(2, 8, order).unwrap();
    let plain = Layout::new(2, 8, order).unwrap();
    // A constant ends the computation early.
    let polys = integral(&vec![vec![(vec![2, 0], 1)], vec![(vec![0, 0], 7)]]);
    assert!(trace_of(&layout, &plain, &polys).is_none());
    // Without the steps no generator has a row.
    let polys = integral(&vec![vec![(vec![2, 0], 1)], vec![(vec![0, 1], 1)]]);
    let mut trace = trace_of(&layout, &plain, &polys).unwrap();
    trace.steps.clear();
    trace.homogeneous = 0;
    let candidate = Candidate {
        polynomials: generators(&trace, &polys).unwrap(),
        primes: vec![],
    };
    let proof = prove(&trace, &candidate, &mut Primes::new(&polys));
    assert_eq!(proof.unwrap_or_else(|_| panic!()), Verdict::Rejected);
}

/// The trace of the first prime.
fn trace_of(layout: &Layout, plain: &Layout, polys: &[IntegralTerms]) -> Option<Trace> {
    Trace::new(layout, plain, polys, FIRST as u64).unwrap_or_else(|_| panic!())
}

fn integral(system: &systems::System) -> Vec<IntegralTerms> {
    let homogeneous = |f: &Vec<(Vec<usize>, i64)>| {
        let top = f.iter().map(|(m, _)| m.iter().sum()).max().unwrap_or(0);
        let term = |(m, c): &(Vec<usize>, i64)| {
            let mut m = m.clone();
            m.push(top - m.iter().sum::<usize>());
            (m, BigInt::from(*c))
        };
        f.iter().map(term).collect()
    };
    system.iter().map(homogeneous).collect()
}

#[test]
fn the_proof_rejects_what_is_wrong() {
    let order = MonomialOrder::Grevlex;
    for (system, deceived) in [(deceptive(), true), (systems::cyclic(4), false)] {
        let n = system[0][0].0.len();
        let layout = Layout::homogeneous(n, 8, order).unwrap();
        let plain = Layout::new(n, 8, order).unwrap();
        let polys = integral(&system);
        let trace = trace_of(&layout, &plain, &polys).unwrap();
        // The basis modulo the first prime, taken for one over the rationals.
        let mut polynomials = generators(&trace, &polys).unwrap();
        let symmetric = |c: &u32| {
            let c = i64::from(*c);
            BigInt::from(if 2 * c > FIRST { c - FIRST } else { c })
        };
        for f in &trace.engine.coefficients[trace.engine.inputs..] {
            polynomials.push(f.iter().map(symmetric).collect());
        }
        // A last step to the reduced basis would need more.
        assert_eq!(trace.steps.len(), trace.homogeneous);
        let mut candidate = Candidate {
            polynomials,
            primes: vec![],
        };
        let proof = |c: &Candidate| {
            let proof = prove(&trace, c, &mut Primes::new(&polys));
            proof.unwrap_or_else(|_| panic!()) == Verdict::Proved
        };
        assert_eq!(proof(&candidate), !deceived);
        if !deceived {
            // One coefficient changed, by one or by a multiple of many primes.
            let many: BigInt = Primes::new(&polys).take(LANES).map(BigInt::from).product();
            for by in [BigInt::one(), many] {
                for i in trace.engine.inputs..candidate.polynomials.len() {
                    *candidate.polynomials[i].last_mut().unwrap() += &by;
                    assert!(!proof(&candidate));
                    *candidate.polynomials[i].last_mut().unwrap() -= &by;
                }
            }
        }
    }
}

#[test]
fn numbers_from_remainders() {
    let mut state = Random(5);
    let primes: Vec<u64> = Primes::new(&[]).take(9).collect();
    for words in [2, 4, 8] {
        let remainders = Remainders::new(&primes, words);
        let modulus = BigInt::from(remainders.modulus.clone());
        for bits in 0..286u32 {
            let mut n = BigInt::from(1 + state.below(1 << 30)) << bits >> 30u32;
            n += state.below(3);
            if state.below(2) == 1 {
                n = -n;
            }
            assert!(&n + &n < modulus && -(&n + &n) < modulus);
            let residues = || {
                primes
                    .iter()
                    .map(|p| crate::f4::rational::residue(&n, *p) as u32)
            };
            assert_eq!(remainders.combine(residues()), n);
            let bound = remainders.bits(residues());
            assert!(bound >= n.bits());
            let least = modulus.bits().saturating_sub(64 * words as u64 - 64);
            assert!(bound <= n.bits().max(least) + 2, "{bound} for {n}");
        }
    }
}

#[test]
fn hilbert_functions_of_generic_forms() {
    use crate::f4::hilbert::generic;
    // x**2, y**3 in three variables, and the ideal of cyclic-3 by its leads.
    let leads = vec![vec![2, 0, 0], vec![0, 3, 0]];
    assert_eq!(generic(leads, &[2, 3], 9).unwrap(), vec![true; 10]);
    let leads = vec![vec![1, 0, 0], vec![0, 2, 0], vec![0, 0, 3]];
    assert_eq!(generic(leads, &[1, 2, 3], 7).unwrap(), vec![true; 8]);
    // x*y and x*z have x in common: one more element of degree 3 than two
    // generic forms leave.
    let leads = vec![vec![1, 1, 0], vec![1, 0, 1]];
    let found = generic(leads, &[2, 2], 5).unwrap();
    assert_eq!(found, [true, true, true, false, false, false]);
    // Too many forms.
    assert_eq!(generic(vec![vec![1], vec![2]], &[1, 2], 3).unwrap(), []);
}
