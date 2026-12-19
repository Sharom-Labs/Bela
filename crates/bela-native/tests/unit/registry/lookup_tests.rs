use super::*;
use std::collections::BTreeMap;
use bela_operation_schema::Shard;

fn schema_projection() -> Vec<&'static Op> {
    let mut next = [0; Shard::ALL.len()];
    let installed = Shard::ALL.map(Shard::installed);
    let mut projected = Vec::with_capacity(TABLE.len());
    for source in schema_table::sources() {
        for (slot, &op) in source.ops.iter().enumerate() {
            let bound = match schema_table::classify(source, op) {
                Some(shard) if shard.is_promoted() => {
                    let index = shard as usize;
                    let row = installed[index][next[index]];
                    assert_eq!((row.group, row.slot), (source.key, slot));
                    let bound = source.ops[row.slot];
                    assert_eq!(
                        (row.name, row.qualified, row.receiver),
                        (bound.name, bound.sympy, bound.receiver)
                    );
                    next[index] += 1;
                    bound
                }
                _ => op,
            };
            projected.push(bound);
        }
    }
    for shard in Shard::ALL.into_iter().filter(|s| s.is_promoted()) {
        assert_eq!(next[shard as usize], shard.rows().len(), "{shard:?}");
    }
    projected
}

fn winners(table: &[&'static Op], qualified: bool) -> BTreeMap<&'static str, *const Op> {
    let mut first = BTreeMap::new();
    for &op in table {
        first.entry(op.name).or_insert(op as *const Op);
        if qualified {
            first.entry(op.sympy).or_insert(op as *const Op);
        }
    }
    first
}

#[test]
fn generated_installation_and_lookup_match_legacy() {
    let generated = schema_projection();
    assert_eq!(TABLE.len(), generated.len());
    for (slot, (&old, &new)) in TABLE.iter().zip(&generated).enumerate() {
        assert!(
            std::ptr::eq(old, new),
            "installation slot {slot}: {} vs {}",
            old.sympy,
            new.sympy
        );
    }
    // Python's index uses short names only. The shared/C lookup admits
    // both spellings in one first-match scan, including colliding keys.
    for qualified in [false, true] {
        let old = winners(TABLE, qualified);
        let new = winners(&generated, qualified);
        assert_eq!(new.len(), old.len());
        for (key, target) in old {
            assert_eq!(
                new.get(key).copied(),
                Some(target),
                "lookup winner for {key}"
            );
            if qualified {
                assert_eq!(
                    find(key).map(std::ptr::from_ref),
                    Some(target),
                    "installed winner for {key}"
                );
            }
        }
    }
}
