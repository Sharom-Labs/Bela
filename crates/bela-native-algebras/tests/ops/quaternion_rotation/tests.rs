use super::*;
use crate::object::base;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

#[test]
fn boxed_list_unpack_length() -> Result<()> {
    let list = Value::Shared(crate::object::list::new((0..4).map(Value::int).collect()).object());
    let host = crate::NativeHost;
    let fields = crate::Host::exact_unpack_items(&host, &list)?.expect("exact native list");
    assert_eq!(fields.len(), 4);
    Ok(())
}

#[test]
fn matrix_entries_in_non_global_contexts() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let class = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let q = base::construct(
            &c,
            &class,
            [1, 2, 2, 0].into_iter().map(Value::int).collect(),
            vec![("norm".into(), Value::int(3))],
        )?;
        let args = crate::bind(
            &QUATERNION_TO_ROTATION_MATRIX,
            vec![q, Value::None, Value::Bool(false)],
            Vec::<(String, Value)>::new(),
        )?;
        let out = QUATERNION_TO_ROTATION_MATRIX.run(&c, &args)?;
        let matrix = c.host.matrix(&out)?;
        assert_eq!((matrix.rows, matrix.cols), (3, 3));
        assert_eq!(bela_core::display::to_str(&matrix.data[0]), "1/9");
        assert_eq!(bela_core::display::to_str(&matrix.data[1]), "8/9");
    }
    Ok(())
}
