use super::*;
#[test]
fn float_zero_cell_uses_operator_not_constructor_rules() {
    let c = Context::new();
    let zero = c.float(0.0);
    let one = c.int(1);
    assert_eq!(c.add([zero.clone(), one.clone()]).unwrap(), one);
    let a = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![zero]),
    };
    let b = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![one]),
    };
    for (a, b) in [(&a, &b), (&b, &a)] {
        let result = elementwise(&c, a, Operand::Array(b), Operation::Add).unwrap();
        assert_eq!(dense(&c, &result).unwrap(), [c.float(1.0)]);
    }
}
