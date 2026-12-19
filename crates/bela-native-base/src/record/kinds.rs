//! The record kinds, declared once each (milestone D, consolidation): a
//! [`ClassSpec`] (SymPy's qualified class, its derived properties), its
//! native base class, how the Python adapter encodes a written field, how
//! its Python view is built, and an attribute delegate. The kind whitelist
//! and the per-kind switches in the hub files read these declarations.
use super::{Codec, Kind, View};
use crate::object::class::{ClassSpec, Property};

const fn class(
    key: &'static str,
    name: &'static str,
    module: &'static str,
    properties: &'static [Property],
) -> ClassSpec {
    ClassSpec {
        key,
        name,
        module,
        properties,
        methods: &[],
    }
}

const fn kind(
    class: ClassSpec,
    base: Option<&'static Kind>,
    codec: Codec,
    view: View,
    declares: &'static [&'static str],
) -> Kind {
    Kind {
        class,
        base,
        codec,
        view,
        declares,
        delegate: None,
    }
}

/// A kind with no properties, base or declared methods.
macro_rules! plain {
    ($static:ident, $name:literal, $module:literal, $codec:ident, $view:ident) => {
        pub static $static: Kind = kind(
            class(concat!($module, ".", $name), $name, $module, &[]),
            None,
            Codec::$codec,
            View::$view,
            &[],
        );
    };
}

/// `Standard_Cartan` defines `rank` and `series`; its subclasses inherit them.
pub static STANDARD_CARTAN: Kind = kind(
    class(
        "sympy.liealgebras.cartan_type.Standard_Cartan",
        "Standard_Cartan",
        "sympy.liealgebras.cartan_type",
        &[],
    ),
    None,
    Codec::Cartan,
    View::FromState,
    &["rank", "series"],
);
macro_rules! cartan {
    ($static:ident, $name:literal, $module:literal) => {
        pub static $static: Kind = kind(
            class(
                concat!("sympy.liealgebras.", $module, ".", $name),
                $name,
                concat!("sympy.liealgebras.", $module),
                &[],
            ),
            Some(&STANDARD_CARTAN),
            Codec::Cartan,
            View::FromState,
            &[],
        );
    };
}
cartan!(TYPE_A, "TypeA", "type_a");
cartan!(TYPE_B, "TypeB", "type_b");
cartan!(TYPE_C, "TypeC", "type_c");
cartan!(TYPE_D, "TypeD", "type_d");
cartan!(TYPE_E, "TypeE", "type_e");
cartan!(TYPE_F, "TypeF", "type_f");
cartan!(TYPE_G, "TypeG", "type_g");

plain!(
    ROOT_SYSTEM,
    "RootSystem",
    "sympy.liealgebras.root_system",
    Children,
    FromState
);
plain!(
    WEYL_GROUP,
    "WeylGroup",
    "sympy.liealgebras.weyl_group",
    Children,
    FromState
);

/// Every record kind.
pub static KINDS: &[&Kind] = &[
    &STANDARD_CARTAN,
    &TYPE_A,
    &TYPE_B,
    &TYPE_C,
    &TYPE_D,
    &TYPE_E,
    &TYPE_F,
    &TYPE_G,
    &ROOT_SYSTEM,
    &WEYL_GROUP,
];
