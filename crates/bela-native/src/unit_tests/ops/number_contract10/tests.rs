use super::*;
#[test]
fn base_contracts_use_class_names_without_evaluating_numbers() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for (op, message) in [
        (&NUMBER_FLOOR, "NoneType needs .floor() method"),
        (&NUMBER_CEILING, "NoneType needs .ceiling() method"),
    ] {
        let args = crate::bind(op, vec![Value::None], std::iter::empty::<(&str, Value)>()).unwrap();
        let error = op.run(&c, &args).unwrap_err();
        assert_eq!(crate::exception_class(&error), Some("NotImplementedError"));
        assert_eq!(crate::error_message(&error), message);
    }
}
