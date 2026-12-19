use super::op_native_function_support::{apply, context, error, rational};

#[test]
fn test_native_sqrt() {
    let c = context();
    assert_eq!(apply("sqrt", &[c.integer(9)]), c.integer(3));
    assert_eq!(apply("sqrt", &[rational(1, 4)]), rational(1, 2));
}

#[test]
fn test_native_root() {
    let c = context();
    assert_eq!(apply("root", &[c.integer(16), c.integer(4)]), c.integer(2));
    // The principal root of a negative number is not real.
    assert_ne!(apply("root", &[c.integer(-8), c.integer(3)]), c.integer(-2));
    let message = error("root", &[c.integer(2), c.zero()], &[]);
    assert!(message.contains("nonzero"), "{message}");
}

#[test]
fn test_native_cube_root() {
    let c = context();
    for n in -5..=5i64 {
        assert_eq!(apply("cube_root", &[c.integer(n * n * n)]), c.integer(n));
    }
    let x = c.symbol("x");
    let root = apply("cube_root", &[x.clone()]);
    assert_eq!(c.subs(&root, &x, &c.integer(-27)).unwrap(), c.integer(-3));
    let message = error("cube_root", &[c.imaginary_unit()], &[]);
    assert!(message.contains("root(x, n)"), "{message}");
}

#[test]
fn test_native_real_root() {
    let c = context();
    assert_eq!(
        apply("real_root", &[c.integer(-32), c.integer(5)]),
        c.integer(-2)
    );
    assert_eq!(
        apply("real_root", &[rational(1, 8), c.integer(3)]),
        rational(1, 2)
    );
    let message = error("real_root", &[c.integer(16), c.integer(4)], &[]);
    assert!(
        message.contains("odd") && message.contains("root(x, n)"),
        "{message}"
    );
}
