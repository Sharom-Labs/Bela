//! The record kinds, declared once each (milestone D, consolidation): a
//! [`ClassSpec`] (SymPy's qualified class, its derived properties), its
//! native base class, how the Python adapter encodes a written field, how
//! its Python view is built, and an attribute delegate. The kind whitelist
//! and the per-kind switches in the hub files read these declarations.
use super::{Codec, Delegate, Kind, View};
use crate::object::class::{ClassSpec, Property};
use crate::{Ctx, Result, Value};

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
            codec!($codec),
            View::$view,
            &[],
        );
    };
}

macro_rules! codec {
    (Plain) => {
        Codec::Plain
    };
    (Units) => {
        Codec::Owner("physics.units")
    };
}
plain!(
    BEAM,
    "Beam",
    "sympy.physics.continuum_mechanics.beam",
    Plain,
    Record
);
plain!(
    BEAM3D,
    "Beam3D",
    "sympy.physics.continuum_mechanics.beam",
    Plain,
    Record
);

/// A property reading one stored field.
macro_rules! alias {
    ($name:literal => $field:literal) => {
        Property {
            name: $name,
            get: |_, v| super::get(&super::state_of(v)?, $field),
            set: None,
        }
    };
}

/// `getattr(record.<field>, attr)`.
fn field_attr(c: &Ctx<'_>, v: &Value, field: &str, attr: &str) -> Result<Value> {
    c.host
        .get_attr(&super::get(&super::state_of(v)?, field)?, attr)
}

static STATE_SPACE_PROPERTIES: &[Property] = &[
    alias!("A" => "_A"),
    alias!("state_matrix" => "_A"),
    alias!("B" => "_B"),
    alias!("input_matrix" => "_B"),
    alias!("C" => "_C"),
    alias!("output_matrix" => "_C"),
    alias!("D" => "_D"),
    alias!("feedforward_matrix" => "_D"),
    alias!("is_SISO" => "_is_SISO"),
    Property {
        name: "num_states",
        get: |c, v| field_attr(c, v, "_A", "rows"),
        set: None,
    },
    Property {
        name: "num_inputs",
        get: |c, v| field_attr(c, v, "_D", "cols"),
        set: None,
    },
    Property {
        name: "num_outputs",
        get: |c, v| field_attr(c, v, "_D", "rows"),
        set: None,
    },
    Property {
        name: "shape",
        get: |c, v| {
            Ok(Value::Tuple(vec![
                c.host.get_attr(v, "num_outputs")?,
                c.host.get_attr(v, "num_inputs")?,
            ]))
        },
        set: None,
    },
    Property {
        name: "args",
        get: |c, v| field_attr(c, v, "_node", "args"),
        set: None,
    },
];
pub static STATE_SPACE: Kind = kind(
    class(
        "sympy.physics.control.lti.StateSpace",
        "StateSpace",
        "sympy.physics.control.lti",
        STATE_SPACE_PROPERTIES,
    ),
    None,
    Codec::Owner("physics.control"),
    View::Node,
    &[],
);

static TRANSFER_FUNCTION_MATRIX_PROPERTIES: &[Property] = &[
    Property {
        name: "shape",
        get: |c, v| field_attr(c, v, "_expr_mat", "shape"),
        set: None,
    },
    Property {
        name: "num_inputs",
        get: |c, v| field_attr(c, v, "_expr_mat", "cols"),
        set: None,
    },
    Property {
        name: "num_outputs",
        get: |c, v| field_attr(c, v, "_expr_mat", "rows"),
        set: None,
    },
];
pub static TRANSFER_FUNCTION_MATRIX: Kind = Kind {
    delegate: Some(Delegate {
        own: &["_node", "_expr_mat", "is_StateSpace_object"],
        to: "_node",
    }),
    ..kind(
        class(
            "sympy.physics.control.lti.TransferFunctionMatrix",
            "TransferFunctionMatrix",
            "sympy.physics.control.lti",
            TRANSFER_FUNCTION_MATRIX_PROPERTIES,
        ),
        None,
        Codec::Owner("physics.control"),
        View::Node,
        &[],
    )
};

plain!(
    UNIT_SYSTEM,
    "UnitSystem",
    "sympy.physics.units.unitsystem",
    Units,
    Object
);
plain!(
    DIMENSION_SYSTEM,
    "DimensionSystem",
    "sympy.physics.units.dimensions",
    Units,
    Node
);

// prep-N5: facade compatibility enumeration retains every original position.
pub use bela_native_base::record::kinds::{
    ROOT_SYSTEM, STANDARD_CARTAN, TYPE_A, TYPE_B, TYPE_C, TYPE_D, TYPE_E, TYPE_F, TYPE_G,
    WEYL_GROUP,
};
pub static KINDS: &[&Kind] = &[
    &BEAM,
    &BEAM3D,
    &STATE_SPACE,
    &UNIT_SYSTEM,
    &DIMENSION_SYSTEM,
    &TRANSFER_FUNCTION_MATRIX,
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
