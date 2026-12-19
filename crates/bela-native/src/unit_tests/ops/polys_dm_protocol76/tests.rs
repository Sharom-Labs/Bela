use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[test]
fn sparse_owner_projects_its_builtin_part_for_dense_conversion() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for fmt in ["dense", "sparse"] {
        let rows = Value::Dict(vec![(
            Value::int(0),
            Value::Dict(vec![(Value::int(1), Value::int(3))]),
        )]);
        let args = crate::bind(
            &NEW,
            vec![
                Value::Class("DomainMatrix".into()),
                rows,
                Value::Tuple(vec![Value::int(2), Value::int(2)]),
                Value::Domain(bela_polys::domain::Dom::ZZ),
            ],
            [("fmt", Value::str(fmt))],
        )
        .unwrap();
        let value = NEW.run(&c, &args).unwrap();
        let rep = c.domain_matrix(&value).unwrap().unwrap();
        assert_eq!(rep.shape(), (2, 2));
        assert_eq!(
            rep.to_dense().a[0][1],
            bela_polys::domain::Coef::Int(3.into())
        );
    }
}
