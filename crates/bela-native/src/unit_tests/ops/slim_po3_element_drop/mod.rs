//! Element drop must use the live helper, parent and term mappings.
use super::{ring, run};
use crate::object::{attr, slot};
use crate::ops::slim_po3_element_drop::{DROP, DROP_PARENT};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn source_drop_removes_absent_dimensions_and_rejects_present_ones() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "drop_source_x,drop_source_y");
    let generators = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &generators, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &generators, &Value::int(1)).unwrap();
    let dropped = run(&c, &DROP, vec![y, x.clone()]).unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &dropped).unwrap()
    else {
        panic!("polynomial")
    };
    assert_eq!(poly.ring.ngens(), 1);
    assert!(poly.is_generator());
    let error = run(&c, &DROP, vec![x.clone(), x]).unwrap_err();
    assert_eq!(crate::error_message(&error), "Cannot drop drop_source_x");
}

#[test]
fn source_drop_parent_helper_returns_original_ground_domain_at_dimension_one() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "drop_source_univariate_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let result = run(&c, &DROP_PARENT, vec![x.clone(), x.clone()]).unwrap();
    let index = slot::get_item(&c, &result, &Value::int(0)).unwrap();
    let domain = slot::get_item(&c, &result, &Value::int(1)).unwrap();
    assert!(crate::native_eq(&index, &Value::int(0)));
    assert_eq!(c.domain(&domain).unwrap().unwrap(), Dom::QQ);
    let one = attr::get(&c, &parent, "one").unwrap();
    let result = run(&c, &DROP, vec![one, x]).unwrap();
    assert!(c.host.eq(&result, &Value::int(1)).unwrap());
}
