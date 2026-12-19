use bela_core::matrix_data::{Matrix, MatrixStorage};
use bela_native::ops::physics_vector_records::kinematics::SourceKin;
use bela_native::{MatrixClass, Value, shared::Shared};
use bela_physics::vector::Kinematics;

#[test]
fn dense_entry_codec_accepts_native_owners_and_results() {
    let c = bela_native::protocols::native_ctx();
    let mut adapter = SourceKin { c: &c };
    let matrix = Matrix::zeros(c.core, 3, 1);
    let snapshot = bela_native_matrix_support::values::from_arc(std::sync::Arc::new((
        matrix.clone(),
        MatrixClass::MutableDense,
    )));
    let owner = Shared::new("MutableDenseMatrix", MatrixStorage::new(matrix, true));
    let value = Value::Shared(owner.object());
    for carrier in [&snapshot, &value] {
        assert_eq!(adapter.c_entries(carrier).unwrap().len(), 3);
    }
    owner.lock().unwrap().set(1, 0, c.core.one());
    assert!(adapter.c_entries(&value).unwrap()[1].is_one());
    assert!(adapter.c_entries(&snapshot).unwrap()[1].is_zero());
}
