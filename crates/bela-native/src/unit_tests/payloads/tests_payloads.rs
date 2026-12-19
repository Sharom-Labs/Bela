//! Golden behaviour of the consolidated payloads, recorded from their
//! per-type arms before deletion (contract A1's deletion rule): repr,
//! projection, length, iteration and C kind, unchanged.
use crate::shared::Shared;
use crate::{Host, NativeHost, Value};

fn ctx() -> crate::Ctx<'static> {
    crate::Ctx::new(bela_core::Context::global(), &NativeHost)
}

#[test]
fn mapping() {
    let m = crate::shared_map::new();
    crate::shared_map::set(&NativeHost, &m, Value::str("a"), Value::int(1)).unwrap();
    let v = Value::Shared(m.object());
    assert_eq!(v.py_repr().unwrap(), "<shared Mapping>");
    assert_eq!(NativeHost.sequence_len(&v).unwrap(), 1);
    let it = NativeHost.iterator(&v).unwrap();
    assert_eq!(
        NativeHost
            .next_item(&it)
            .unwrap()
            .unwrap()
            .py_repr()
            .unwrap(),
        "'a'"
    );
    assert!(NativeHost.next_item(&it).unwrap().is_none());
    assert!(v.to_expr().is_none());
}

#[test]
fn records() {
    let x = Value::Expr(bela_core::Context::global().symbol("x"));
    let beam = crate::record::new("Beam", vec![]).unwrap();
    let b = Value::Shared(beam.object());
    assert_eq!(b.py_repr().unwrap(), "<shared Beam>");
    assert!(b.to_expr().is_none());
    assert!(NativeHost.sequence_len(&b).is_err());
    let dim = crate::record::new("DimensionSystem", vec![("_node".into(), x)]).unwrap();
    let d = Value::Shared(dim.object());
    assert_eq!(d.py_repr().unwrap(), "x");
    assert_eq!(d.to_expr().unwrap().to_string(), "x");
}

#[test]
fn matrices() {
    let c = bela_core::Context::global();
    let m = bela_core::matrix_data::Matrix::new(
        1,
        2,
        vec![
            c.integer(bela_core::Integer::from(1)),
            c.integer(bela_core::Integer::from(2)),
        ],
    );
    let state = Shared::new(
        "MutableDenseMatrix",
        bela_core::matrix_data::MatrixStorage::new(m, true),
    );
    let v = Value::Shared(state.object());
    assert_eq!(v.py_repr().unwrap(), "Matrix([[1, 2]])");
    assert_eq!(v.to_expr().unwrap().to_string(), "Matrix([[1, 2]])");
    let _ = ctx();
}

/// `container_protocol`: live list cursors, mapping projections
/// and their errors, recorded before the typed arms moved to the tables.
#[test]
fn container_traversal() {
    use crate::container_protocol::{Projection, mapping_iter};
    let list = crate::physics_data::new(Value::List(vec![Value::int(1)])).unwrap();
    let lv = Value::Shared(list.object());
    let it = NativeHost.iterator(&lv).unwrap();
    assert_eq!(
        NativeHost
            .next_item(&it)
            .unwrap()
            .unwrap()
            .py_repr()
            .unwrap(),
        "1"
    );
    crate::physics_data::write(&list, Value::List(vec![Value::int(1), Value::int(2)])).unwrap();
    assert_eq!(
        NativeHost
            .next_item(&it)
            .unwrap()
            .unwrap()
            .py_repr()
            .unwrap(),
        "2"
    );
    assert!(NativeHost.next_item(&it).unwrap().is_none());
    let tuple = crate::physics_data::new(Value::Tuple(vec![Value::int(7)])).unwrap();
    let tv = Value::Shared(tuple.object());
    let it = NativeHost.iterator(&tv).unwrap();
    assert_eq!(
        NativeHost
            .next_item(&it)
            .unwrap()
            .unwrap()
            .py_repr()
            .unwrap(),
        "7"
    );
    // A physics dict without an origin has no live mapping view.
    let dict =
        crate::physics_data::new(Value::Dict(vec![(Value::str("k"), Value::int(1))])).unwrap();
    let dv = Value::Shared(dict.object());
    let err = mapping_iter(&dv, Projection::Items).err().unwrap();
    assert_eq!(crate::error_message(&err), "expected an owned mapping");
    let legacy = NativeHost
        .iterator(&dv)
        .map(|_| ())
        .map_err(|e| crate::error_message(&e));
    assert_eq!(format!("{legacy:?}"), LEGACY_DICT_ITER);
    // Shared maps project keys, values and items.
    let m = crate::shared_map::new();
    crate::shared_map::set(&NativeHost, &m, Value::str("a"), Value::int(1)).unwrap();
    let mv = Value::Shared(m.object());
    for (p, want) in [(Projection::Values, "1"), (Projection::Items, "('a', 1)")] {
        let it = mapping_iter(&mv, p).unwrap();
        assert_eq!(
            NativeHost
                .next_item(&it)
                .unwrap()
                .unwrap()
                .py_repr()
                .unwrap(),
            want
        );
    }
    assert!(mapping_iter(&Value::int(3), Projection::Keys).is_err());
}

const LEGACY_DICT_ITER: &str = "Err(\"'PhysicsDict' object is not iterable\")";

/// Record attributes through the host (the former `Host::get_attr` arm):
/// fields, `StateSpace` aliases, and the missing-field error.
#[test]
fn record_attributes() {
    let beam = crate::record::new("Beam", vec![("length".into(), Value::int(5))]).unwrap();
    let b = Value::Shared(beam.object());
    assert_eq!(
        NativeHost
            .get_attr(&b, "length")
            .unwrap()
            .py_repr()
            .unwrap(),
        "5"
    );
    assert!(NativeHost.get_attr(&b, "nope").is_err());
    let ss = crate::record::new(
        "StateSpace",
        vec![
            ("_A".into(), Value::int(1)),
            ("_is_SISO".into(), Value::Bool(true)),
        ],
    )
    .unwrap();
    let s = Value::Shared(ss.object());
    assert_eq!(
        NativeHost
            .get_attr(&s, "state_matrix")
            .unwrap()
            .py_repr()
            .unwrap(),
        "1"
    );
    assert_eq!(
        NativeHost
            .get_attr(&s, "is_SISO")
            .unwrap()
            .py_repr()
            .unwrap(),
        "True"
    );
}
