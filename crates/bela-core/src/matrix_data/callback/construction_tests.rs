use super::*;
#[test]
fn constructor_stops_immediately_on_error() {
    let c = Context::new();
    let mut calls = 0;
    let result = Matrix::from_callback(&c, 2, 3, |_, _| {
        calls += 1;
        if calls == 3 {
            Err(crate::Error::Type("stop".into()))
        } else {
            Ok(c.zero())
        }
    });
    assert!(matches!(result, Err(crate::Error::Type(message)) if message == "stop"));
    assert_eq!(calls, 3);
}
#[test]
fn empty_shapes_and_size_overflow_never_call_host() {
    let c = Context::new();
    for (rows, cols) in [(0, usize::MAX), (usize::MAX, 0)] {
        let matrix =
            Matrix::from_callback(&c, rows, cols, |_, _| panic!("empty callback")).unwrap();
        assert_eq!((matrix.rows, matrix.cols), (rows, cols));
    }
    assert!(Matrix::from_callback(&c, usize::MAX, 2, |_, _| panic!("overflow callback")).is_err());
}
