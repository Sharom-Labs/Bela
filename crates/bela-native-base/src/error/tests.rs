use super::*;
use std::{any::Any, fmt};
use bela_core::foreign::{ExceptionKind, ForeignError, ForeignException};

#[derive(Debug)]
struct CallbackError(Option<&'static str>);
impl fmt::Display for CallbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IndexError: this text is not class metadata")
    }
}
impl ForeignException for CallbackError {
    fn kind(&self) -> ExceptionKind {
        ExceptionKind::Other
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn exception_class(&self) -> Option<&'static str> {
        self.0
    }
}

#[test]
fn implicit_context_survives_core_transport_without_changing_primary_metadata() {
    let original = NativeError::Core(Error::Foreign(ForeignError::new(CallbackError(Some(
        "ValueError",
    )))));
    let packet = with_context(
        NativeError::Core(Error::Type("catch label".into())),
        original,
    );
    let restored = NativeError::from(packet.into_core());
    assert_eq!(exception_class(&restored), Some("TypeError"));
    assert_eq!(error_message(&restored), "catch label");
    let context = &deferred_ref(&restored)
        .unwrap()
        .source::<ExceptionContext>()
        .unwrap()
        .context;
    assert_eq!(exception_class(context), Some("ValueError"));
    assert!(matches!(context, NativeError::Core(Error::Foreign(error))
            if error.payload().is::<CallbackError>()));
}

#[test]
fn callback_class_metadata_is_preserved_without_guessing_from_text() {
    for class in [Some("IndexError"), Some("TypeError"), None] {
        let foreign = ForeignError::new(CallbackError(class));
        let clone = foreign.clone();
        let error = NativeError::Core(Error::Foreign(foreign));
        assert_eq!(exception_class(&error), class);
        assert_eq!(error_message(&error), clone.to_string());
        assert_eq!(clone.exception_class(), class);
        assert!(clone.payload().is::<CallbackError>());
    }
}
