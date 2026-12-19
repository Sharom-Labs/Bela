//! Printing owns the runtime class/MRO/string metadata.
static METADATA: crate::runtime_services::ClassMetadata = crate::runtime_services::ClassMetadata {
    mro: bela_printing::mro::mro,
    class_repr: bela_printing::sympy_class_repr,
    string_repr: bela_printing::py_str_repr,
};
static SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.class-metadata/v1",
    value: &METADATA,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SERVICE, &PICTURE_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }

static PICTURE: crate::runtime_services::Picture = crate::runtime_services::Picture {
    decode: |host, value| match value {
        crate::Value::Str(text) => Ok(crate::owned_transport::Owned::new(
            bela_printing::pretty::stringpict::Pict::new(text, 0),
        )),
        _ => Err(bela_core::Error::Type(format!(
            "expected a stringPict, got {}",
            host.type_name(value)
        ))
        .into()),
    },
};
static PICTURE_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.picture/v1",
    value: &PICTURE,
};
