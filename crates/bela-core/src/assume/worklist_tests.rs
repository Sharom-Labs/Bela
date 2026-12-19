use super::*;
use proptest::prelude::*;

// Independent copy of the old heap-backed wave algorithm. In particular,
// keep its sorted/deduplicated trigger list and duplicate conclusions.
fn reference(kb: &Kb<'_>, facts: &[(Fact, bool)], checked: bool) -> bool {
    let mut ok = true;
    let mut facts = facts.to_vec();
    while !facts.is_empty() {
        let mut triggers = Vec::new();
        for &(k, v) in &facts {
            if checked {
                if let Some(Some(cur)) = get(kb.load(), k) {
                    ok &= cur == v;
                    continue;
                }
                kb.tell(k, Some(v));
            } else if !kb.tell(k, Some(v)) {
                continue;
            }
            for &(key, value) in IMPLICATIONS[k as usize][v as usize] {
                if checked {
                    if let Some(Some(cur)) = get(kb.load(), key) {
                        ok &= cur == value;
                    }
                }
                kb.tell(key, Some(value));
            }
            triggers.extend_from_slice(BETA_TRIGGERS[k as usize][v as usize]);
        }
        triggers.sort_unstable();
        triggers.dedup();
        facts.clear();
        for b in triggers {
            let (cond, implied) = BETA_RULES[b as usize];
            if cond.iter().all(|&(k, v)| kb.known(k) == Some(v)) {
                facts.push(implied);
            }
        }
    }
    ok
}

fn compare(initial: u64, facts: &[(Fact, bool)], checked: bool, chunk_size: usize) {
    let actual = AtomicU64::new(initial);
    let expected = AtomicU64::new(initial);
    for chunk in facts.chunks(chunk_size) {
        let expected_ok = reference(&Kb(&expected), chunk, checked);
        if checked {
            assert_eq!(Kb(&actual).deduce_checked(chunk), expected_ok);
        } else {
            Kb(&actual).deduce(chunk);
        }
        assert_eq!(
            actual.load(Ordering::Acquire),
            expected.load(Ordering::Acquire)
        );
    }
}

#[test]
fn fact_pairs_match_heap_reference_in_both_orders() {
    for a in Fact::ALL {
        for b in Fact::ALL {
            for av in [false, true] {
                for bv in [false, true] {
                    for checked in [false, true] {
                        let facts = [(a, av), (b, bv)];
                        compare(0, &facts, checked, 2);
                        compare(0, &facts, checked, 1);
                    }
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn arbitrary_waves_preserve_cached_unknowns_and_conflicts(
        initial in any::<u64>(),
        input in prop::collection::vec((0usize..NUM_FACTS, any::<bool>()), 0..256),
    ) {
        let facts: Vec<_> = input.into_iter().map(|(i, v)| (Fact::ALL[i], v)).collect();
        for bits in [0, initial] {
            for checked in [false, true] {
                compare(bits, &facts, checked, facts.len().max(1));
                compare(bits, &facts, checked, 7);
            }
        }
    }
}
