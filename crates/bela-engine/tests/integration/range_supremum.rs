use bela_core::{Context, Expr};
use bela_sets::prelude::*;

fn s(e: &Expr) -> String {
    e.to_string()
}

#[test]
fn ranges() {
    bela_engine::install_all();
    let c = Context::new();
    let r = c
        .range_new(&[c.integer(1), c.integer(10), c.integer(2)])
        .unwrap();
    assert_eq!(s(&r), "Range(1, 11, 2)");
    assert_eq!(s(&c.range_size(&r).unwrap()), "5");
    assert_eq!(s(&c.set_sup(&r).unwrap()), "9");
}
