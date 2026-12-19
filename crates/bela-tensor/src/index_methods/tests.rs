use super::*;
use crate::Context;
use crate::assume::Fact;
use crate::indexed::construct;
#[test]
fn repeated_and_nested() {
    let c = Context::new();
    let i = c.symbol_with("i", &[(Fact::Integer, true)]).unwrap();
    let j = c.symbol_with("j", &[(Fact::Integer, true)]).unwrap();
    let b = construct(&c, Kind::Base, vec![c.symbol("A")], vec![]).unwrap();
    let a = construct(
        &c,
        Kind::Indexed,
        vec![b.clone(), i.clone(), j.clone()],
        vec![],
    )
    .unwrap();
    let x = construct(&c, Kind::Indexed, vec![b, j.clone()], vec![]).unwrap();
    let p = c.mul([a, x]).unwrap();
    assert_eq!(get_indices(&p).unwrap(), vec![i]);
    assert!(matches!(&get_contraction_structure(&p).unwrap()[0].0,Key::Indices(v) if v==&vec![j]));
}
