use super::*;
#[test]
fn returns_the_owned_receiver_without_conversion() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let obj = crate::object::dict::new(crate::object::dict::Flavor::Dict).object();
    let receiver = Value::Shared(obj.clone());
    for op in [&FLOOR, &CEILING] {
        let args = crate::bind(
            op,
            vec![receiver.clone()],
            std::iter::empty::<(&str, Value)>(),
        )
        .unwrap();
        let Value::Shared(result) = op.run(&c, &args).unwrap() else {
            panic!("lost receiver")
        };
        assert_eq!(obj.identity(), result.identity());
    }
}
