//! Physics schema selection; original kinds/classes remain compatibility views.
use super::kinds;
use bela_native_base::payload::CopyMode;
use bela_native_base::protocols::Protocols;
use bela_native_base::record::{Kind, PreparedField, RecordSchema};

const fn schema(
    kind: &'static Kind,
    protocols: &'static Protocols,
    field_codec: &'static str,
) -> RecordSchema {
    RecordSchema {
        key: kind.class.key,
        class: &kind.class,
        protocols,
        legacy_kind: Some(kind),
        base: None,
        view: kind.view,
        field_codec,
        declares: kind.declares,
        delegate: match &kind.delegate {
            Some(delegate) => Some(delegate),
            None => None,
        },
        prepare: |_, _, value, origin| {
            Ok(PreparedField {
                value: bela_native_base::owned_data::own(value)?,
                origin,
            })
        },
        // Existing graph/alias/origin copy semantics, not a new snapshot policy.
        copy: |_, state, mode, _| {
            bela_native_base::record::copy_fields(state, matches!(mode, CopyMode::Deep))
        },
    }
}
macro_rules! entry {
    ($name:ident, $protocols:ident, $kind:ident, $codec:literal) => {
        pub static $name: RecordSchema = schema(&kinds::$kind, &$protocols, $codec);
        static $protocols: Protocols = Protocols {
            record_schema: Some(&$name),
            ..bela_native_base::payloads::RECORD
        };
    };
}
entry!(BEAM, BEAM_PROTOCOLS, BEAM, "record.plain");
entry!(BEAM3D, BEAM3D_PROTOCOLS, BEAM3D, "record.plain");
entry!(
    STATE_SPACE,
    STATE_SPACE_PROTOCOLS,
    STATE_SPACE,
    "physics.control"
);
entry!(
    UNIT_SYSTEM,
    UNIT_SYSTEM_PROTOCOLS,
    UNIT_SYSTEM,
    "physics.units"
);
entry!(
    DIMENSION_SYSTEM,
    DIMENSION_SYSTEM_PROTOCOLS,
    DIMENSION_SYSTEM,
    "physics.units"
);
entry!(
    TRANSFER_FUNCTION_MATRIX,
    TFM_PROTOCOLS,
    TRANSFER_FUNCTION_MATRIX,
    "physics.control"
);

pub static SCHEMAS: &[&RecordSchema] = &[
    &BEAM,
    &BEAM3D,
    &STATE_SPACE,
    &UNIT_SYSTEM,
    &DIMENSION_SYSTEM,
    &TRANSFER_FUNCTION_MATRIX,
];
