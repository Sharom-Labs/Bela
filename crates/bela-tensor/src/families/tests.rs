//! The head flags replace class checks the kernel made on the tensor
//! classes; these pin them to those checks.
use super::super::array_expr::ArrClass;
use super::super::tens::{T, TensClass};
use crate::Compound;
use crate::ext::flags::*;
#[allow(unused_imports)]
use crate::prelude::*;

fn has(k: Compound, flag: u32) -> bool {
    matches!(k, Compound::Ext(h) if h.has(flag))
}

#[test]
fn array_expression_heads() {
    for &c in ArrClass::ALL {
        let k = c.head();
        assert_eq!(ArrClass::of(k), Some(c));
        assert_eq!(has(k, BASIC), !c.is_expr(), "{c:?}");
        assert_eq!(has(k, SUM), c == ArrClass::ArraySum, "{c:?}");
        assert_eq!(has(k, DERIVATIVE), c == ArrClass::ArrayElement, "{c:?}");
        assert_eq!(has(k, DIFF_VARIABLE), c == ArrClass::ArrayElement, "{c:?}");
        assert!(has(k, DOIT) && has(k, FIXED_COMMUTATIVITY) && has(k, MAYBE_NC));
        assert!(!has(k, NOT_EXPR) && !has(k, ADD_POSTPROCESS) && !has(k, SUBS));
        assert_eq!(k.has_limits(), c == ArrClass::ArraySum);
    }
}

#[test]
fn tensor_heads() {
    for &c in TensClass::ALL {
        let k = c.head();
        assert_eq!(TensClass::of(k), Some(c));
        assert_eq!(has(k, BASIC), !c.is_expr(), "{c:?}");
        assert_eq!(has(k, ADD_POSTPROCESS), c.is_expr(), "{c:?}");
        assert_eq!(has(k, MUL_POSTPROCESS), c.is_expr(), "{c:?}");
        for f in [DOIT, SUBS, MATCHES, REWRITE, FIXED_COMMUTATIVITY, MAYBE_NC] {
            assert!(has(k, f), "{c:?}");
        }
        assert!(!has(k, NOT_EXPR) && !has(k, SUM) && !has(k, DERIVATIVE));
        assert_eq!(c.name() == "_WildTensExpr", c == T::WildTensExpr);
    }
}
