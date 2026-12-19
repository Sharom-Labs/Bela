use bela_native_core_ops::ops::slim_c1_function::eval_arity_counts;

#[test]
fn positional_counts_ignore_keyword_parameters() {
    let parameters = [(0, true), (1, true), (1, false), (3, true), (4, true)];
    let result = eval_arity_counts(
        parameters.into_iter().map(Ok::<_, ()>),
        |p| Ok(p.0),
        |p| Ok(p.1),
    );
    assert_eq!(result, Ok(Some(vec![2, 3])));
}

#[test]
fn variadic_stops_before_default_and_later_errors() {
    let parameters = [Ok(2), Err("unread")];
    assert_eq!(
        eval_arity_counts(parameters, |p| Ok(*p), |_| panic!("unread default")),
        Ok(None)
    );
}

#[test]
fn metadata_errors_propagate() {
    assert_eq!(
        eval_arity_counts([Ok(0)], |_| Err("kind"), |_| Ok(true)),
        Err("kind")
    );
    assert_eq!(
        eval_arity_counts([Ok(1)], |p| Ok::<_, &str>(*p), |_| Err("default")),
        Err("default")
    );
}
