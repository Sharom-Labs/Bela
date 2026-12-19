//! Original monomial/element/parent protocols, explicitly attached at creation.
use crate::payloads::value;
use crate::protocols::{Protocols, SHARED_KIND};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static MONOMIAL: Protocols = Protocols {
    name: "monomial",
    c_kind: SHARED_KIND,
    repr: Some(|o, c| {
        let state = o
            .typed::<crate::ops::polys::monomial_objects::Object>()
            .expect("a monomial");
        crate::ops::polys::monomial_objects::display(
            c,
            &crate::ops::polys::monomial_objects::snapshot(&state)?,
        )
    }),
    ..Protocols::EMPTY
};
pub static ELEMENT: Protocols = Protocols {
    name: "element",
    c_kind: SHARED_KIND,
    repr: Some(|o, _| {
        let (dom, coef) =
            crate::ops::polys::element_state::read(&value(o))?.expect("an element owner");
        crate::elements::repr(&crate::value::Element {
            rational_source: Default::default(),
            dom,
            coef,
            parent: None,
        })
    }),
    ..Protocols::EMPTY
};
pub static PARENT: Protocols = Protocols {
    name: "parent",
    c_kind: SHARED_KIND,
    get_attr: Some(|o, c, name| {
        crate::ops::polys::parent_protocol::optional_field(c, value(o), name)
    }),
    repr: Some(|o, _| {
        let (ring, field) = crate::ops::polys::parents::core(o)?.expect("a parent");
        Ok(crate::elements::ring_repr(&ring, field))
    }),
    ..Protocols::EMPTY
};
