use super::tuple;

#[test]
fn fixed_seed_matches_cpython() {
    // `PYTHONHASHSEED=0 python -c "print(hash(s))"` (CPython 3.14).
    let h = super::fixed_seed_str_hash;
    assert_eq!(h("a"), 4644417185603328019);
    assert_eq!(h("x"), (-3368204716105132637i64) as u64);
    assert_eq!(h("Symbol"), 4478241074089145211);
    assert_eq!(h("Literal"), (-2200660848177409092i64) as u64);
    assert_eq!(h("\u{e9}"), 6047309291227476195);
    assert_eq!(h("\u{20ac}"), (-5529981157763016009i64) as u64);
    assert_eq!(h(""), 0);
}

#[test]
fn tuple_matches_cpython() {
    assert_eq!(tuple([]), 5740354900026072187);
    assert_eq!(tuple([1, 2]), (-3550055125485641917i64) as u64);
}
