//! Basic-backed instances natively: identity and `__dict__` per instance,
//! equality, hash and projection by the interned node.
use crate::object::{attr, class, copy, instance, key};
use crate::{Ctx, Value};

use super::tests::ctx;

fn quaternion(c: &Ctx<'_>) -> Value {
    let spec = class::spec("sympy.algebras.quaternion.Quaternion").unwrap();
    let args: Vec<Value> = (1..=4).map(Value::int).collect();
    crate::class_identity::Identity::construct(&spec.identity(), c, &args, &[]).unwrap()
}

#[test]
fn identity_and_state_are_the_instances_equality_is_the_nodes() {
    let c = ctx();
    let (q, r) = (quaternion(&c), quaternion(&c));
    let (Value::Shared(x), Value::Shared(y)) = (&q, &r) else {
        panic!()
    };
    assert!(!x.is(y));
    assert!(key::equal(&q, &r));
    assert_eq!(key::hash(&q).unwrap(), key::hash(&r).unwrap());
    assert!(crate::object::compare::equal(&c, &q, &r).unwrap());
    // Projection: the node, the same for both.
    assert_eq!(q.to_expr(), r.to_expr());
    assert_eq!(
        attr::get(&c, &q, "args").unwrap().py_repr().unwrap(),
        "(1, 2, 3, 4)"
    );
    // set_norm is per instance.
    attr::call(&c, &q, "set_norm", vec![Value::int(30)])
        .err()
        .unwrap();
    let err = attr::call(&c, &q, "set_norm", vec![Value::int(-1)])
        .err()
        .unwrap();
    assert_eq!(crate::error_message(&err), "Input norm must be positive.");
    attr::call(&c, &q, "set_norm", vec![Value::None]).unwrap();
    let sym = Value::Expr(bela_core::Context::global().symbol("n"));
    attr::call(&c, &q, "set_norm", vec![sym]).unwrap();
    assert_eq!(attr::get(&c, &q, "_norm").unwrap().py_repr().unwrap(), "n");
    // Native construction is `Quaternion.__new__`: SymPy's defaults.
    assert_eq!(
        attr::get(&c, &r, "_norm").unwrap().py_repr().unwrap(),
        "None"
    );
    assert_eq!(
        attr::get(&c, &r, "_real_field").unwrap().py_repr().unwrap(),
        "True"
    );
    // copy is `cls.__new__(cls, *self.args)`: the defaults, not q's norm.
    let copied = copy::shallow(&c, &q).unwrap();
    assert!(key::equal(&copied, &q));
    assert_eq!(
        attr::get(&c, &copied, "_norm").unwrap().py_repr().unwrap(),
        "None"
    );
    let d = instance::dict(&instance::of(&copied).unwrap()).unwrap();
    assert_eq!(crate::object::dict::len(&c, &d).unwrap(), 2);
    // Bad arguments are the constructor's errors.
    let spec = class::spec("sympy.algebras.quaternion.Quaternion").unwrap();
    let bad = crate::class_identity::Identity::construct(
        &spec.identity(),
        &c,
        &[Value::int(1)],
        &[("bogus".into(), Value::int(1))],
    );
    assert!(
        crate::error_message(&bad.err().unwrap()).contains("unexpected keyword argument 'bogus'")
    );
}
