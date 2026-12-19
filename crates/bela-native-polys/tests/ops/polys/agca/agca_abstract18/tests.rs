use super::*;
use crate::{NativeHost, bind::bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

#[test]
fn native_abstract_errors_have_no_arguments() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    for (op, args) in [
        (&MODULE_IDENTITY_HOM, vec![Value::None]),
        (&MODULE_IS_ZERO, vec![Value::None]),
        (&MODULE_IS_SUBMODULE, vec![Value::None, Value::None]),
        (&MODULE_MULTIPLY_IDEAL, vec![Value::None, Value::None]),
        (&MODULE_QUOTIENT_MODULE, vec![Value::None, Value::None]),
        (&MODULE_SUBMODULE, vec![Value::None, Value::None]),
    ] {
        let bound = bind::<String>(op, args, vec![]).unwrap();
        match op.run(&c, &bound).unwrap_err() {
            NativeError::Raised {
                class,
                args,
                message,
                ..
            } => {
                assert_eq!(class, "NotImplementedError");
                assert!(args.is_empty());
                assert!(message.is_empty());
            }
            other => panic!("unexpected error {other:?}"),
        }
    }
}
