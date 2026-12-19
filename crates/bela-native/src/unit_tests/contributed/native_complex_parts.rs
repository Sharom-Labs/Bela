use super::op_native_function_support::{apply, context};

#[test]
fn test_native_phase() {
    let c = context();
    let i = c.imaginary_unit();
    let pi = c.pi();
    assert_eq!(apply("phase", &[c.integer(-3)]), pi);
    assert_eq!(
        apply("phase", &[i.clone()]),
        c.div(&pi, &c.integer(2)).unwrap()
    );
    let one_plus_i = c.add([c.one(), i]).unwrap();
    assert_eq!(
        apply("phase", &[one_plus_i]),
        c.div(&pi, &c.integer(4)).unwrap()
    );
}

#[test]
fn test_expression_real_part() {
    let c = context();
    let x = c.symbol("x");
    let z = c.add([x.clone(), c.imaginary_unit()]).unwrap();
    assert_eq!(apply("real_part", &[z]), apply("real_part", &[x]));
    assert_eq!(apply("real_part", &[c.imaginary_unit()]), c.zero());
}

#[test]
fn test_expression_imaginary_part() {
    let c = context();
    let z = c.add([c.integer(-7), c.imaginary_unit()]).unwrap();
    assert_eq!(apply("imaginary_part", &[z]), c.one());
    assert_eq!(apply("imaginary_part", &[c.integer(-7)]), c.zero());
}
