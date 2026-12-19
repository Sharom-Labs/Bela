//! Matrix extension regression cases.
use bela_core::{Compound, Context, Node};
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::{self as mx};

#[test]
fn constructors_and_class_metadata_use_the_matrix_family() -> bela_core::Result<()> {
    let c = Context::new();
    let a = mx::raw(
        &c,
        MatClass::MatrixSymbol,
        vec![c.str_atom("A"), c.int(2), c.int(2)],
    );
    let b = mx::raw(
        &c,
        MatClass::MatrixSymbol,
        vec![c.str_atom("B"), c.int(2), c.int(2)],
    );
    let sum = c.add_(vec![a.clone(), b.clone()]);
    let product = c.mul_(vec![a.clone(), b]);
    assert_eq!(mx::class(&sum), Some(MatClass::MatAdd));
    assert_eq!(mx::class(&product), Some(MatClass::MatMul));
    assert_eq!(bela_core::kind::kind(&a), bela_core::kind::Kind::Matrix);
    assert_eq!(bela_core::shape::matrix_shape(&sum)?, (c.int(2), c.int(2)));
    assert!(c.diff_wrt(&a)?);
    assert!(!c.diff_wrt(&sum)?);
    assert!(c.free_symbols(&a).contains(&a));
    assert_eq!(a.to_string(), "A");
    assert_eq!(c.pow_(&a, &c.int(2)).args().len(), 2);
    assert!(matches!(a.node(), Node::Compound(Compound::Ext(_), _)));
    Ok(())
}

#[test]
fn explicit_entries_are_mapped_through_the_family() -> bela_core::Result<()> {
    bela_matrices::install();
    let c = Context::new();
    let matrix = bela_core::matrix_node::new(&c, 1, 2, vec![c.int(1), c.int(2)])?;
    let result = bela_core::ext::operations::elementwise(&c, &matrix, &mut |entry| {
        Ok(c.add_(vec![entry.clone(), c.one()]))
    })
    .expect("explicit matrices implement elementwise operations")?;
    let data = bela_core::matrix_node::to_matrix(&result)?;
    assert_eq!(data.data, vec![c.int(2), c.int(3)]);
    assert_eq!(
        bela_core::matrix_node::getitem_flat(&result, &c.int(-1))?,
        c.int(3)
    );
    Ok(())
}
