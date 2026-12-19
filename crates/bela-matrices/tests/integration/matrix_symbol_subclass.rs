use bela_core::kind::Kind;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
use bela_core::{Context, Node};
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::{self as mx};

struct MatrixSubclass;
impl OpaqueDef for MatrixSubclass {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn matrix_class(&self) -> Option<bela_core::ext::ExtHead> {
        Some(MatClass::MatrixSymbol.ext_head())
    }
}

#[test]
fn host_matrix_metadata_preserves_native_shape_and_symbol_identity() -> bela_core::Result<()> {
    bela_matrices::install();
    let c = Context::new();
    let class = OpaqueClass::new(
        ClassSpec {
            name: "CustomMatrix".into(),
            class_key: (55, 98),
            kind: OpaqueKind::Expr,
            precedence: None,
            given: vec![],
            fact_hooks: 0,
            hooks: 0,
        },
        Box::new(MatrixSubclass),
    )?;
    let x = c.opaque(&class, &[c.str_atom("X"), c.integer(2), c.integer(3)])?;
    assert!(matches!(x.node(), Node::Opaque(..)));
    assert!(mx::is_matrix(&x));
    assert_eq!(mx::shape(&x)?, (c.integer(2), c.integer(3)));
    assert_eq!(bela_core::kind::kind(&x), Kind::Matrix);
    assert!(!bela_core::assume::is_number(&x));
    assert_eq!(
        c.free_symbols(&x).into_iter().collect::<Vec<_>>(),
        vec![x.clone()]
    );
    assert_eq!(x.to_string(), "X");
    let malformed = c.opaque(&class, &[])?;
    assert!(mx::shape(&malformed).is_err());
    Ok(())
}
