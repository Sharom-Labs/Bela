//! No-build prep cases; deliberately do not install the whole engine.
use bela_codegen::CodegenClass as C;
use bela_codegen::token::TokenContext;
use bela_core::assume::{Fact, ask};
use bela_core::{Compound, Context, Node};
use bela_stats::RootContext as StatsRootContext;
use bela_stats::StatsClass as S;
use bela_vector::RootContext as VectorRootContext;
use bela_vector::coordsys::CoordsysContext;

#[test]
fn token_constructor_installs_standalone_metadata_and_keeps_hidden_hash_payload() {
    let c = Context::new();
    let a = c.codegen_string(C::String, "a");
    let b = c.codegen_string(C::String, "b");
    assert_eq!(a.to_string(), "a");
    assert_eq!(bela_core::display::srepr(&a), "String('a')");
    assert!(bela_core::order::sympy_args(&a).is_empty());
    assert_eq!(a.args().len(), 1);
    assert_ne!(a, b);
    let nested = c.codegen(C::CodeBlock, vec![a]);
    assert!(nested.to_string().contains("CodeBlock"));
}

#[test]
fn stats_constructor_installs_seed_and_indexed_symbol_protocols() {
    let c = Context::new();
    let ps = c.stats_raw_pub(S::SingleContinuousPSpace, vec![]);
    let symbol = c.symbol("X");
    let rv = c.stats_raw_pub(S::RandomSymbol, vec![symbol.clone(), ps.clone()]);
    assert_eq!(ask(&rv, Fact::Finite), Some(true));
    assert_eq!(ask(&rv, Fact::Commutative), Some(true));
    assert_eq!(ask(&rv, Fact::Real), Some(true));
    assert_eq!(ask(&rv, Fact::Positive), None);
    assert_eq!(ask(&rv, Fact::Integer), None);
    assert_eq!(rv.to_string(), "X");
    assert_eq!(c.free_symbols(&rv), [rv.clone()].into_iter().collect());
    assert!(c.diff_wrt(&rv).unwrap());

    let index = c.symbol("t");
    let f = bela_core::function::FunctionHead::undefined("X", &[]).unwrap();
    let applied = c.apply_(&f, vec![index.clone()]);
    let ris = c.stats_raw_pub(S::RandomIndexedSymbol, vec![applied, ps.clone()]);
    let symbols = c.free_symbols(&ris);
    assert!(symbols.contains(&index));
    assert!(symbols.contains(&ris));
    let joint = c.stats_raw_pub(S::JointRandomSymbol, vec![symbol.clone(), ps.clone()]);
    for (e, expected) in [(&joint, true), (&ris, false)] {
        let h = bela_core::ext::head(e).unwrap();
        assert_eq!(bela_core::ext::family(h.family).has_getitem(h), expected);
    }
    let matrix = c.stats_raw_pub(S::RandomMatrixSymbol, vec![symbol, c.int(2), c.int(3), ps]);
    assert!(bela_core::matrix_node::is_matrix(&matrix));
    assert_eq!(
        bela_core::shape::matrix_shape(&matrix).unwrap(),
        (c.int(2), c.int(3))
    );
    assert_eq!(ask(&matrix, Fact::Commutative), Some(false));
}

#[test]
fn vector_constructor_preserves_unit_heads_and_owner_ordering() {
    let c = Context::new();
    let zero = c.vector_zero();
    assert!(matches!(zero.node(), Node::Compound(Compound::VectorZero, a) if a.is_empty()));
    assert_eq!(zero.to_string(), "0");
    let sys = c
        .coordsys_new(bela_vector::coordsys::CoordSysSpec {
            name: "C".into(),
            ..Default::default()
        })
        .unwrap();
    let i = c.sys_attr(&sys, "i").unwrap();
    let j = c.sys_attr(&sys, "j").unwrap();
    assert_eq!(i.to_string(), "C.i");
    assert!(
        bela_vector::print::latex_form(&i)
            .unwrap()
            .contains("mathbf")
    );
    let sum = c.add_(vec![j, i]);
    assert_eq!(
        bela_vector::print::basis_ordered_terms(&sum),
        bela_core::vector_class::print::structural_ordered_terms(&sum),
    );
    assert_eq!(c.diff1(&sum, &c.symbol("x")).unwrap(), c.zero());
}
