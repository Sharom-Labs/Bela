use super::CosetTable;
use crate::free_groups::Word;

fn source_table() -> CosetTable {
    let mut table = CosetTable::new(1, vec![], vec![], 10);
    table.p_p.clear();
    table
}

#[test]
fn sparse_source_word_map_reports_missing_root() {
    let table = source_table();
    assert_eq!(table.pp(0).unwrap_err().message, "KeyError: 0");
}

#[test]
fn modified_define_initializes_only_the_new_label() {
    let mut table = source_table();
    table.define(0, 1, true).unwrap();
    assert_eq!(table.p_p.len(), 1);
    assert_eq!(table.p_p.get(&1), Some(&Word::identity()));
    assert!(!table.p_p.contains_key(&0));
}

#[test]
fn modified_rep_compresses_and_multiplies_subgroup_words() {
    let mut table = source_table();
    table.p = vec![0, 0, 1, 2];
    for label in 1..=3 {
        table.p_p.insert(label, Word(vec![(0, label as i64)]));
    }
    assert_eq!(table.rep(3, true).unwrap(), 0);
    assert_eq!(table.p, vec![0, 0, 0, 0]);
    assert_eq!(table.p_p[&2], Word(vec![(0, 3)]));
    assert_eq!(table.p_p[&3], Word(vec![(0, 6)]));
    assert!(!table.p_p.contains_key(&0));
}
