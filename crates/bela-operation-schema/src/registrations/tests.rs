use super::*;

// A union merge may put two branches' rows in either order. Only the
// relative order of legacy groups' first rows is meaningful, and merges
// keep the order of lines that both sides already had.
#[test]
fn manifest_ignores_declaration_order() {
    for shard in Shard::ALL {
        let rows = shard.rows();
        let manifest = |rows: &[Registration]| manifest_rows("x", "s", rows).unwrap();
        let (legacy, discovered): (Vec<_>, Vec<_>) =
            rows.iter().copied().partition(|r| is_legacy(r.group));
        let mut moved: Vec<_> = discovered.iter().rev().copied().collect();
        moved.extend(&legacy);
        let mut interleaved = legacy.clone();
        for (i, row) in discovered.iter().enumerate() {
            interleaved.insert((i * 7) % (interleaved.len() + 1), *row);
        }
        let expected = manifest(rows);
        assert_eq!(manifest(&moved), expected, "{shard:?}");
        assert_eq!(manifest(&interleaved), expected, "{shard:?}");
    }
}
