//! The geometry heads' flags agree with the class hierarchy they replaced.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::GeomClass;
use crate::Compound;
use crate::ext::flags::{BASIC, SET, SUBS};

fn has(k: Compound, flag: u32) -> bool {
    matches!(k, Compound::Ext(h) if h.has(flag))
}

#[test]
fn heads_round_trip() {
    for (i, &c) in GeomClass::ALL.iter().enumerate() {
        assert_eq!(c as usize, i);
        assert_eq!(GeomClass::of(c.head()), Some(c));
    }
}

#[test]
fn flags_match_the_classes() {
    super::super::install();
    for &c in GeomClass::ALL {
        let k = c.head();
        assert_eq!(has(k, SET), c.is_set(), "{c:?}");
        assert_eq!(k.is_set(), c.is_set(), "{c:?}");
        assert!(has(k, BASIC) && has(k, SUBS), "{c:?}");
        assert_eq!(k.name(), c.name());
    }
}
