//! Parent formatting reads source fields rather than detached definitions.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::attr;
use crate::ops::slim_po3_parent_printing::{FIELD_REPR, FIELD_STR, RING_REPR, RING_STR};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::Dom;

#[test]
fn source_parent_display_uses_live_fields_without_a_mathematical_projection() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let polynomial = ring(&c, "parent_printing_x,parent_printing_y");
    let field = run(
        &c,
        &crate::ops::slim_po3_family::FIELD_NEW,
        vec![
            Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
            Value::str("parent_printing_x,parent_printing_y"),
            Value::Domain(Dom::QQ),
        ],
    )
    .unwrap();
    for (parent, operations, prefix) in [
        (polynomial, [&RING_STR, &RING_REPR], "Polynomial ring"),
        (field, [&FIELD_STR, &FIELD_REPR], "Rational function field"),
    ] {
        for operation in operations {
            let result = run(&c, operation, vec![parent.clone()]).unwrap();
            assert_eq!(
                c.host.to_str(&result).unwrap(),
                format!("{prefix} in parent_printing_x, parent_printing_y over QQ with lex order")
            );
        }
        // These deliberately non-mathematical replacements cannot be decoded
        // as a ring. Formatting must read them as ordinary canonical fields.
        attr::set(
            &c,
            &parent,
            "symbols",
            Value::Tuple(vec![Value::str("renamed")]),
        )
        .unwrap();
        attr::set(&c, &parent, "domain", Value::str("live domain")).unwrap();
        attr::set(&c, &parent, "order", Value::str("live order")).unwrap();
        for operation in operations {
            let result = run(&c, operation, vec![parent.clone()]).unwrap();
            assert_eq!(
                c.host.to_str(&result).unwrap(),
                format!("{prefix} in renamed over live domain with live order order")
            );
        }
    }
}
