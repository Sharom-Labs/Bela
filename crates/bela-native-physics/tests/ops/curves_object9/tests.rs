use super::*;
use crate::context::NativeHost;

#[test]
fn native_class_names_are_not_replaced_by_the_declaring_class() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &NativeHost);
    for (class, expected) in [
        ("CharacteristicCurveFunction", "CharacteristicCurveFunction"),
        ("example.Child", "Child"),
    ] {
        let args = crate::bind(
            &CHARACTERISTICCURVEFUNCTION_EVAL,
            vec![Value::Class(class.into())],
            std::iter::empty::<(&str, Value)>(),
        )
        .unwrap();
        let error = CHARACTERISTICCURVEFUNCTION_EVAL.run(&c, &args).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("Cannot directly instantiate '{expected}',"))
        );
    }
}
