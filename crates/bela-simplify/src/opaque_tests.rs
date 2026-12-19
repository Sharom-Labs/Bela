//! Opaque associative evaluation reaches polynomial/simplify owners.
use bela_core::Context;
use bela_core::assume::Fact;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
struct Plain;

impl OpaqueDef for Plain {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn class(name: &str, commutative: bool) -> OpaqueClass {
    let given = if commutative {
        vec![(Fact::Commutative, true)]
    } else {
        vec![]
    };
    let spec = ClassSpec {
        name: name.into(),
        class_key: (5, 0),
        kind: OpaqueKind::Expr,
        precedence: None,
        given,
        fact_hooks: 0,
        hooks: 0,
    };
    OpaqueClass::new(spec, Box::new(Plain)).unwrap()
}

struct Assoc(bool);

impl OpaqueDef for Assoc {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assoc_is_mul(&self) -> Option<bool> {
        Some(self.0)
    }
}

fn associative_class(mul: bool) -> OpaqueClass {
    OpaqueClass::new(
        ClassSpec {
            name: if mul {
                "InheritedProduct"
            } else {
                "InheritedSum"
            }
            .into(),
            class_key: (0x4153534f43, i64::from(mul)),
            kind: OpaqueKind::Expr,
            precedence: None,
            given: vec![(Fact::Commutative, true)],
            fact_hooks: 0,
            hooks: 0,
        },
        Box::new(Assoc(mul)),
    )
    .unwrap()
}

#[test]
fn inherited_associative_classes_own_results_and_flatten_natively() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    for mul in [false, true] {
        let class = associative_class(mul);
        let value = c
            .assoc_subclass_constructor(&class, vec![x.clone(), y.clone()], mul, true)
            .unwrap();
        assert!(matches!(value.node(), bela_core::Node::Opaque(owner, _) if *owner == class));
        let base = if mul {
            c.mul(vec![x.clone(), y.clone()]).unwrap()
        } else {
            c.add(vec![x.clone(), y.clone()]).unwrap()
        };
        assert_ne!(value, base);
        assert_eq!(
            bela_core::display::to_str(&value),
            bela_core::display::to_str(&base)
        );
        let nested = c
            .assoc_subclass_constructor(&class, vec![value.clone(), z.clone()], mul, true)
            .unwrap();
        assert_eq!(nested.args().len(), 3);
        if mul {
            assert!(c.div(&value, &base).unwrap().is_one());
        } else {
            assert!(c.sub(&value, &base).unwrap().is_zero());
        }
    }
}

#[test]
fn noncommutative_factors_keep_their_order() {
    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let (x, y) = (ctx.symbol("x"), ctx.symbol("y"));
    let e = class("E", false);
    let ex = ctx.opaque(&e, std::slice::from_ref(&x)).unwrap();
    let ey = ctx.opaque(&e, std::slice::from_ref(&y)).unwrap();
    let xy = ctx.mul([ex.clone(), ey.clone()]).unwrap();
    let yx = ctx.mul([ey.clone(), ex.clone()]).unwrap();
    assert_ne!(xy, yx);
    assert_eq!(bela_core::assume::ask(&xy, Fact::Commutative), Some(false));
    assert_eq!(bela_core::assume::ask(&ex, Fact::Commutative), None);
    let p = ctx
        .mul([y.clone(), ey.clone(), x.clone(), ex.clone(), ey.clone()])
        .unwrap();
    assert_eq!(p.to_string(), "x*y*E(y)*E(x)*E(y)");
    let sq = ctx.mul([ex.clone(), ex]).unwrap();
    assert_eq!(sq.to_string(), "E(x)**2");
}
