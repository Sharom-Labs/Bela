use super::super::super::{attr, class::ClassSpec, instance};
use crate::class_identity::{Class, Constructor, Identity, Info, Keywords, OwnedMetadata};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, NativeHost, Result, Value};
use std::sync::Arc;

static REDUCE: Op = Op::method(
    "CopyFixture.__reduce_ex__",
    "sympy.tests.CopyFixture.__reduce_ex__",
    "CopyFixture",
    &[pos("self", Ty::Any), pos("protocol", Ty::Any)],
    Ty::Any,
    |c, a| {
        let state = instance::of(&a.value(0)).unwrap();
        let (class, _, _) = instance::parts(&state)?;
        Ok(Value::Tuple(vec![
            Value::ClassIdentity(class),
            Value::Tuple(vec![attr::get(c, &a.value(0), "argument")?]),
        ]))
    },
);

static BASIC: ClassSpec = ClassSpec {
    key: "sympy.tests.CopyFixture",
    name: "CopyFixture",
    module: "sympy.tests",
    properties: &[],
    methods: &[&REDUCE],
};
static PARENT: ClassSpec = ClassSpec {
    key: "sympy.tests.CopyParent",
    name: "CopyParent",
    module: "sympy.tests",
    properties: &[],
    methods: &[],
};

fn construct(c: &Ctx<'_>, class: &Class, args: &[Value], _: &Keywords) -> Result<Value> {
    assert_eq!(args.len(), 1);
    let node = c.core.symbol("copy-fixture");
    let value = Value::Shared(instance::new_basic(&BASIC, class.clone(), node).object());
    attr::set(c, &value, "argument", args[0].clone())?;
    Ok(value)
}

fn identity() -> Class {
    Identity::new(
        Arc::new(OwnedMetadata {
            info: Info {
                name: "CopyFixture".into(),
                qualname: "CopyFixture".into(),
                module: "sympy.tests".into(),
            },
            bases: vec![],
        }),
        Constructor::Native(construct),
    )
}

fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Shared(left), Value::Shared(right)) => left.is(right),
        _ => false,
    }
}

#[test]
fn shallow_basic_reducer_retains_constructor_argument() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let parent = Value::Shared(instance::new(&PARENT, PARENT.identity()).object());
    let value = construct(&c, &identity(), &[parent.clone()], &[]).unwrap();
    let copied = super::super::shallow(&c, &value).unwrap();
    assert!(!same(&copied, &value));
    assert!(same(&attr::get(&c, &copied, "argument").unwrap(), &parent));
}

#[test]
fn deep_basic_reducer_uses_parent_memo_and_preserves_shared_children() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let parent = Value::Shared(instance::new(&PARENT, PARENT.identity()).object());
    let child = construct(&c, &identity(), &[parent.clone()], &[]).unwrap();
    attr::set(&c, &parent, "first", child.clone()).unwrap();
    attr::set(&c, &parent, "second", child.clone()).unwrap();
    let copied = super::super::deep(&c, &parent).unwrap();
    let first = attr::get(&c, &copied, "first").unwrap();
    let second = attr::get(&c, &copied, "second").unwrap();
    assert!(!same(&copied, &parent));
    assert!(!same(&first, &child));
    assert!(same(&first, &second));
    assert!(same(&attr::get(&c, &first, "argument").unwrap(), &copied));
    attr::set(&c, &child, "argument", Value::None).unwrap();
    attr::set(&c, &first, "argument", Value::None).unwrap();
}
