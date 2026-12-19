use super::*;
use crate::object::instance;
#[test]
fn editable_lists_retain_arguments_and_permutation_aliases() {
    let c = crate::protocols::native_ctx();
    let owner = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    let first = Value::Shared(
        instance::new(
            &super::super::array_editor9::CLASS,
            super::super::array_editor9::CLASS.identity(),
        )
        .object(),
    );
    let second = Value::Shared(
        instance::new(
            &super::super::array_editor9::CLASS,
            super::super::array_editor9::CLASS.identity(),
        )
        .object(),
    );
    attr::set(
        &c,
        &first,
        "indices",
        fresh_list(&c, vec![Value::None, Value::int(-1)]).unwrap(),
    )
    .unwrap();
    attr::set(
        &c,
        &second,
        "indices",
        fresh_list(&c, vec![Value::int(0)]).unwrap(),
    )
    .unwrap();
    let entries = fresh_list(&c, vec![first.clone(), second.clone()]).unwrap();
    attr::set(&c, &owner, "args_with_ind", entries.clone()).unwrap();
    attr::set(&c, &owner, "number_of_contraction_indices", Value::int(1)).unwrap();
    let count = attr::call(&c, &owner, "count_args_with_index", vec![Value::int(0)]).unwrap();
    assert!(c.host.eq(&count, &Value::int(1)).unwrap());
    let found = attr::call(&c, &owner, "get_args_with_index", vec![Value::int(0)]).unwrap();
    assert!(c.host.same_object(
        &slot::get_item(&c, &found, &Value::int(0)).unwrap(),
        &second
    ));
    assert!(
        c.host
            .eq(
                &number_of_diagonal_indices(&c, &owner).unwrap(),
                &Value::int(1)
            )
            .unwrap()
    );
    let rows = fresh_list(
        &c,
        vec![
            fresh_list(&c, vec![Value::int(0)]).unwrap(),
            fresh_list(&c, vec![Value::int(1)]).unwrap(),
        ],
    )
    .unwrap();
    let first_row = slot::get_item(&c, &rows, &Value::int(0)).unwrap();
    attr::set(&c, &owner, "_track_permutation", rows.clone()).unwrap();
    attr::call(
        &c,
        &owner,
        "track_permutation_merge",
        vec![first.clone(), second.clone()],
    )
    .unwrap();
    assert_eq!(slot::len(&c, &rows).unwrap(), 1);
    assert_eq!(slot::len(&c, &first_row).unwrap(), 2);
    assert!(c.host.same_object(
        &slot::get_item(&c, &rows, &Value::int(0)).unwrap(),
        &first_row
    ));
    attr::call(
        &c,
        &owner,
        "insert_after",
        vec![first.clone(), first.clone()],
    )
    .unwrap();
    assert_eq!(slot::len(&c, &entries).unwrap(), 3);
    assert!(c.host.same_object(
        &slot::get_item(&c, &entries, &Value::int(1)).unwrap(),
        &first
    ));
}
