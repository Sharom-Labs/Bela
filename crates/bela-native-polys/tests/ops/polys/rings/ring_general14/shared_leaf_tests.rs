use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, object::slot};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn intrinsic_comparison_views_do_not_replace_source_authority() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = bela_polys::rings::PolyRing::new(
        vec![c.core.expr_gen(&c.core.symbol("x"))],
        bela_polys::domain::Dom::ZZ,
    );
    let intrinsic = Value::Ring(ring.clone(), false);
    let shared = super::super::parents::value(ring, false);
    let source = comparison_owner(&c, intrinsic.clone()).unwrap();
    assert!(
        c.host
            .same_object(&source, &comparison_owner(&c, source.clone()).unwrap())
    );
    for (left, expected) in [(shared, false), (source.clone(), false)] {
        let args = crate::bind(
            &POLYRING_DUNDER_NE,
            vec![left, intrinsic.clone()],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        assert!(
            matches!(POLYRING_DUNDER_NE.run(&c, &args).unwrap(), Value::Bool(value) if value == expected)
        );
    }
    attr::set(
        &c,
        &source,
        "domain",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )
    .unwrap();
    let args = crate::bind(
        &POLYRING_DUNDER_NE,
        vec![source, intrinsic],
        Vec::<(String, Value)>::new(),
    )
    .unwrap();
    assert!(matches!(
        POLYRING_DUNDER_NE.run(&c, &args).unwrap(),
        Value::Bool(true)
    ));
}
#[test]
fn intrinsic_parent_methods_preserve_parent_authority_in_general_results() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = bela_polys::rings::PolyRing::new(
        vec![c.core.expr_gen(&c.core.symbol("x"))],
        bela_polys::domain::Dom::ZZ,
    );
    let parent = super::super::parents::value(ring, false);
    let data = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    crate::object::dict::set_item(&c, &data, Value::Tuple(vec![Value::int(1)]), Value::int(3))
        .unwrap();
    for data in [
        Value::Shared(data.object()),
        Value::Dict(vec![(Value::Tuple(vec![Value::int(1)]), Value::int(3))]),
    ] {
        let p = attr::call(&c, &parent, "from_dict", vec![data]).unwrap();
        assert!(instance::of(&p).is_some());
        assert!(
            c.host
                .same_object(&attr::get(&c, &p, "ring").unwrap(), &parent)
        );
        assert_eq!(
            c.host
                .format_object(&slot::get_item(&c, &p, &Value::Tuple(vec![Value::int(1)])).unwrap())
                .unwrap(),
            "3"
        );
    }
}
