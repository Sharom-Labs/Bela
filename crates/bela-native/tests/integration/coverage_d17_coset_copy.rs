use bela_combinatorics::{coset_table::CosetTable, free_groups::Word};

#[test]
fn internal_draft_copy_keeps_its_existing_limits() {
    let mut data = CosetTable::new(1, vec![], vec![], 9);
    data.max_stack_size = 7;
    let copied = data.copy();
    assert_eq!(copied.limit, 9);
    assert_eq!(copied.max_stack_size, 7);
    assert_eq!(copied.p_p[&0], Word::identity());
}
