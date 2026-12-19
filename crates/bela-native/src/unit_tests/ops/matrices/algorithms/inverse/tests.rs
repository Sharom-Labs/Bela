use super::*;

#[test]
fn cofactor_uses_float_operator_zero_normalization() {
    let core = bela_core::Context::new();
    let ctx = Ctx::new(&core, &crate::NativeHost);
    let zero = core.number(bela_core::Number::float(0.0).unwrap());
    assert_ne!(zero, core.zero());
    let method = Value::str("berkowitz");
    for index in 0..4 {
        let mut data = vec![core.one(); 4];
        data[index] = zero.clone();
        let matrix = Matrix::new(2, 2, data);
        let row = 1 - index / 2;
        let col = 1 - index % 2;
        assert_eq!(
            cofactor_of(&ctx, &matrix, row as i64, col as i64, &method).unwrap(),
            core.zero(),
        );
        let cofactors = cofactors(&ctx, &matrix, &method).unwrap();
        assert_eq!(cofactors.get(row, col), &core.zero());
    }
}
