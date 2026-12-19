use super::*;
use crate::class_identity::Identity;
use bela_tensor::array_expr as ae;
#[test]
fn fresh_context_constructs_and_rebuilds_actual_array_expressions() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let matrix = ae::elements::array_symbol(
        &core,
        &core.symbol("A"),
        vec![core.integer(2), core.integer(2)],
    )
    .unwrap();
    let product = ae::product::new(&core, vec![matrix.clone(), matrix], false).unwrap();
    let contraction = ae::contraction::new(&core, &product, vec![vec![1, 2]], false).unwrap();
    let diagonal = ae::diagonal::new(&core, &product, vec![vec![0, 3]], false, false).unwrap();
    for expr in [product, contraction, diagonal] {
        let owner =
            Identity::construct(&CLASS.identity(), &c, &[Value::Expr(expr.clone())], &[]).unwrap();
        let entries = attr::get(&c, &owner, "args_with_ind").unwrap();
        let first = slot::get_item(&c, &entries, &Value::int(0)).unwrap();
        let range = attr::call(&c, &owner, "get_absolute_range", vec![first]).unwrap();
        assert_eq!(range.py_repr().unwrap(), "(0, 2)");
        let result = attr::call(&c, &owner, "to_array_contraction", vec![])
            .unwrap_or_else(|error| panic!("rebuilding {expr}: {error:?}"));
        let rebuilt = c.convert(&result).unwrap();
        assert_eq!(
            ae::get_shape(&expr).unwrap(),
            ae::get_shape(&rebuilt).unwrap()
        );
        let rows = attr::get(&c, &owner, "args_with_ind").unwrap();
        assert_eq!(slot::len(&c, &rows).unwrap(), 2);
        attr::call(&c, &owner, "track_permutation_start", vec![]).unwrap();
        attr::call(&c, &owner, "to_array_contraction", vec![]).unwrap();
    }
}
