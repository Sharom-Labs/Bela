use super::*;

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
fn inherited_raw_associative_constructors_preserve_order_and_singletons() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    for mul in [false, true] {
        let class = associative_class(mul);
        let value = c
            .assoc_subclass_constructor(&class, vec![y.clone(), x.clone()], mul, false)
            .unwrap();
        assert_eq!(value.args(), &[y.clone(), x.clone()]);
        assert_eq!(
            c.assoc_subclass_constructor(&class, vec![value.clone()], mul, true)
                .unwrap(),
            value
        );
        assert_eq!(
            c.assoc_subclass_constructor(&class, vec![], mul, true)
                .unwrap(),
            c.integer(i64::from(mul))
        );
    }
}

struct HostNone;

impl OpaqueDef for HostNone {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn is_none(&self, _e: &Expr) -> bool {
        true
    }
}

#[test]
fn host_none_is_metadata_and_not_an_evaluation_result() {
    use crate::{Error, Func};
    let ctx = Context::new();
    let none_class = OpaqueClass::new(
        ClassSpec {
            name: "not_a_type_name_check".into(),
            class_key: (5, 0),
            kind: OpaqueKind::Basic,
            precedence: None,
            given: vec![],
            fact_hooks: 0,
            hooks: 0,
        },
        Box::new(HostNone),
    )
    .unwrap();
    let none = ctx.opaque(&none_class, &[]).unwrap();
    for f in [Func::Conjugate, Func::Transpose, Func::Adjoint] {
        assert!(matches!(ctx.func(f, std::slice::from_ref(&none)),
                Err(Error::Attribute(message)) if message == format!(
                    "'NoneType' object has no attribute '_eval_{}'", f.name())));
    }
    let held = ctx
        .func_unevaluated(Func::Adjoint, std::slice::from_ref(&none))
        .unwrap();
    assert!(matches!(ctx.func(Func::Adjoint, &[held]),
            Err(Error::Attribute(message)) if message.ends_with("'_eval_conjugate'")));
    for f in [Func::Conjugate, Func::Transpose] {
        let held = ctx
            .func_unevaluated(f, std::slice::from_ref(&none))
            .unwrap();
        let expected = ctx
            .func_unevaluated(f, std::slice::from_ref(&held))
            .unwrap();
        assert_eq!(ctx.func(f, &[held]).unwrap(), expected);
    }
    let spoof = ctx.opaque(&class("NoneType", true), &[]).unwrap();
    assert!(!is_none(&spoof));
    assert!(ctx.func(Func::Conjugate, &[spoof]).is_ok());
}

#[test]
fn identity_is_class_and_args() {
    let ctx = Context::new();
    let (x, y) = (ctx.symbol("x"), ctx.symbol("y"));
    let (a, b) = (class("A", true), class("A", true));
    let ax = ctx.opaque(&a, std::slice::from_ref(&x)).unwrap();
    assert_eq!(ax, ctx.opaque(&a, std::slice::from_ref(&x)).unwrap());
    assert_ne!(ax, ctx.opaque(&a, &[y]).unwrap());
    // Same name, different class.
    assert_ne!(ax, ctx.opaque(&b, std::slice::from_ref(&x)).unwrap());
    assert!(ax.has_opaque() && !x.has_opaque());
    assert_eq!(ax.to_string(), "A(x)");
    assert_eq!(crate::display::srepr(&ax), "A(Symbol('x'))");
}
