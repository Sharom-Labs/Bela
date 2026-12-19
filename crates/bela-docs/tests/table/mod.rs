//! Generated file locations must not change public tables or exported macros.
use bela_docs::{ALIASES, MEMBER_NAMES, MODULES, SYMPY_VERSION, Table, docs};

#[test]
fn tables_and_crate_root_macros_keep_their_paths() {
    const PRODUCT_DOC: &str = bela_docs::sympy__core__mul__prod!();
    let table: Table = docs("core");
    let index = table
        .binary_search_by_key(&"sympy.core.mul.prod", |(key, _)| *key)
        .unwrap();
    assert_eq!(table[index].1, Some(PRODUCT_DOC));
    assert_eq!(SYMPY_VERSION, "1.14.0");
    assert!(!ALIASES.is_empty());
    assert!(!MEMBER_NAMES.is_empty());
    assert!(!MODULES.is_empty());
    assert!(docs("missing-package").is_empty());
    let dispatch = bela_docs::sympy__polys__galoistools_doc!(gf_LC);
    assert_eq!(dispatch, bela_docs::sympy__polys__galoistools__gf_LC!());
}
