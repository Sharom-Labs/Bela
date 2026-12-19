//! Private read-only transport of kernel matrix entries. This is never a
//! mutable owner or a public result; dimensions remain full usize values.
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_native_base::Value;
use bela_native_base::payload::{Exposure, PayloadSpec, PayloadType, ValueFlags, ValueProtocols};
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::EMPTY,
    type_name: |_| "private matrix entries",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |_, _, _| unreachable!("private matrix entries escaped"),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |value, _, _, _| Ok(Value::Payload(value.clone())),
};
const fn spec(key: &'static str) -> PayloadSpec {
    PayloadSpec {
        legacy_mro: None,
        fallible_conversion: false,
        stream: None,
        legacy_type_name: |_| None,

        key,
        exposure: Exposure::SnapshotOnly,
        protocols: &PROTOCOLS,
        legacy_render: |_, _| unreachable!("private matrix entries escaped"),
        debug: |_, f| f.write_str("<private matrix entries>"),
        legacy_expr: |_| None,
        legacy_truth: None,
        context: |_, _| Ok(()),
        runtime_free: |_| true,
        trace_unique: |_, _| true,
        clear_unique: None,
    }
}
pub static SNAPSHOT: PayloadType<Matrix> = PayloadType::new(spec("matrix.storage-read"));
pub static DIMENSIONS: PayloadType<(usize, usize)> =
    PayloadType::new(spec("matrix.dimensions-read"));
pub static ITEMS: PayloadType<Option<Vec<((usize, usize), bela_core::Expr)>>> =
    PayloadType::new(spec("matrix.items-read"));
pub type CellData = Option<(usize, usize, Vec<Value>)>;
pub static CELLS: PayloadType<CellData> = PayloadType::new(spec("matrix.cells-read"));
pub fn snapshot(matrix: Matrix) -> Value {
    SNAPSHOT.value(Arc::new(matrix))
}
pub fn take_snapshot(value: Value) -> Matrix {
    Arc::unwrap_or_clone(SNAPSHOT.into_arc(value).expect("matrix entries transport"))
}
