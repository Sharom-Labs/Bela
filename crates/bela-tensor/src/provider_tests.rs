use super::*;
use crate::indexed::{Kind, construct};
use crate::{Context, Error};

#[test]
fn provider_keeps_nested_results_and_host_order_failures() {
    install_index_analysis();
    let c = Context::new();
    let i = c.symbol("i");
    let j = c.symbol("j");
    let base = construct(&c, Kind::Base, vec![c.symbol("A")], vec![]).unwrap();
    let a = construct(&c, Kind::Indexed, vec![base.clone(), i, j.clone()], vec![]).unwrap();
    let b = construct(&c, Kind::Indexed, vec![base, j], vec![]).unwrap();
    let e = c.mul([a, b]).unwrap();
    let facade = crate::indexed::index_methods::get_contraction_structure(&e).unwrap();
    assert_eq!(
        facade,
        index_methods::get_contraction_structure(&e).unwrap()
    );
    let mut calls = 0;
    let error = crate::indexed::index_methods::contraction_with_order(&e, &mut |_| {
        calls += 1;
        Err(Error::Type("set order sentinel".into()))
    })
    .unwrap_err();
    assert_eq!(calls, 1);
    assert!(matches!(error, Error::Type(ref text) if text == "set order sentinel"));
}
