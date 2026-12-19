//! The quick witnesses of `bool(Range)` (`bela_sets::range_witness`)
//! against the full comparison under assumptions.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::Fact;
use crate::expr::{Context, Expr};

#[test]
fn witnesses_agree_with_the_assumption_system() {
    check_seeded_witnesses(48, 12);
}

#[test]
#[ignore = "nightly: replay the full 400-pair range witness corpus"]
fn witnesses_agree_with_the_assumption_system_corpus() {
    check_seeded_witnesses(400, 100);
}

/// Wherever the witnesses call a pair undecidable, the full
/// comparison under the finiteness assumptions is undecided too.
fn check_seeded_witnesses(pairs: usize, minimum: usize) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let kinds: [&[(Fact, bool)]; 7] = [
        &[],
        &[(Fact::Integer, true)],
        &[(Fact::Positive, true)],
        &[(Fact::Integer, true), (Fact::Positive, true)],
        &[(Fact::Real, true)],
        &[(Fact::Nonzero, true)],
        &[(Fact::Integer, true), (Fact::Negative, true)],
    ];
    let syms: Vec<Expr> = kinds
        .iter()
        .enumerate()
        .flat_map(|(i, k)| (0..2).map(move |j| (i, j, k)))
        .map(|(i, j, k)| c.symbol_with(&format!("w{i}_{j}"), k).unwrap())
        .collect();
    let mut seed = 0x2545f4914f6cdd1du64;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let term = |next: &mut dyn FnMut(u64) -> u64| -> Expr {
        let s = syms[next(syms.len() as u64) as usize].clone();
        match next(5) {
            0 => c.int(next(7) as i64 - 3),
            1 => s,
            2 => c.mul_(vec![c.int(next(5) as i64 - 2), s]),
            3 => c.pow_(&s, &c.int(next(3) as i64 + 1)),
            _ => c.mul_(vec![s, syms[next(syms.len() as u64) as usize].clone()]),
        }
    };
    let (mut fast, mut total) = (0, 0);
    for _ in 0..pairs {
        let n = 1 + next(3);
        let a = c.add_((0..n).map(|_| term(&mut next)).collect());
        let n = 1 + next(3);
        let b = c.add_((0..n).map(|_| term(&mut next)).collect());
        if c.is_eq(&a, &b).is_some() {
            continue;
        }
        total += 1;
        if !c.range_null_undecidable(&a, &b) {
            continue;
        }
        fast += 1;
        let finite: Vec<Expr> = [&a, &b]
            .into_iter()
            .filter(|e| crate::assume::facts(e).infinite() != Some(true))
            .map(|e| c.q(crate::predicate::Pred::Finite, std::slice::from_ref(e)))
            .collect();
        let assumptions = c.and_or(true, finite).unwrap();
        assert_eq!(
            c.is_eq_assuming(&a, &b, Some(&assumptions), &[]).unwrap(),
            None,
            "{} vs {}",
            crate::display::to_str(&a),
            crate::display::to_str(&b)
        );
    }
    assert!(fast > minimum, "{fast} of {total}");
}
