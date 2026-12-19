//! Object-K: the node kind of Basic-backed classes (contract A7.3a, G15).
//! reproducer: a natively constructed `Basic` (not `Expr`)
//! subclass projects with SymPy's MRO, without a runtime.
use crate::Value;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{base, class};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use super::tests::ctx;

fn node_mro(key: &str) -> Vec<&'static str> {
    let c = ctx();
    let spec = class::spec(key).unwrap();
    let s = Value::Expr(bela_core::Context::global().symbol("s"));
    let obj = base::construct(
        &c,
        &Value::ClassIdentity(spec.identity()),
        vec![s.clone(), Value::int(1), s],
        vec![],
    )
    .unwrap();
    let node = c.host.convert(c.core, &obj).unwrap();
    bela_printing::mro::mro(&node).to_vec()
}

#[test]
fn a_registered_basic_kind_is_not_an_expr() {
    // SymPy: isinstance(TransferFunction(1, s, s), Expr) is False.
    let mro = node_mro("sympy_bela._probes.BasicKindProbe");
    assert!(mro.contains(&"Basic"), "{mro:?}");
    assert!(!mro.contains(&"Expr"), "{mro:?}");
    assert_eq!(
        class::node_kind(class::spec("sympy_bela._probes.BasicKindProbe").unwrap()),
        bela_core::opaque::OpaqueKind::Basic
    );
}

#[test]
fn a_subclass_inherits_its_bases_kind_and_the_default_is_expr() {
    let child = node_mro("sympy_bela._probes.BasicKindProbeChild");
    assert!(!child.contains(&"Expr"), "{child:?}");
    let quaternion = class::spec("sympy.algebras.quaternion.Quaternion").unwrap();
    assert_eq!(
        class::node_kind(quaternion),
        bela_core::opaque::OpaqueKind::Expr
    );
}

#[test]
fn list_reverse_is_native() {
    // hyperexpand Operator probe (G21): [1, 0, 1].reverse() natively.
    let c = ctx();
    let l = Value::Shared(
        crate::object::list::new(vec![Value::int(1), Value::int(0), Value::int(2)]).object(),
    );
    let r = crate::object::attr::call(&c, &l, "reverse", vec![]).unwrap();
    assert!(matches!(r, Value::None));
    assert_eq!(crate::object::repr::of(&c, &l).unwrap(), "[2, 0, 1]");
    let e = crate::object::attr::call(&c, &l, "reverse", vec![Value::int(1)]).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "list.reverse() takes no arguments (1 given)"
    );
}

fn op(name: &str, args: Vec<Value>) -> Value {
    let op = crate::ops::find(name).unwrap();
    let bound = crate::bind(op, args, std::iter::empty::<(&str, Value)>()).unwrap();
    op.run(&ctx(), &bound).unwrap()
}

#[test]
fn old_polynomial_ring_dtype_is_its_element_class() {
    // DifferentialOperator: isinstance(j, base.dtype) for
    // QQ.old_poly_ring(x) (DMP) and its elements; DMF for the local ring.
    use crate::Host;
    let c = ctx();
    let x = Value::Expr(bela_core::Context::global().symbol("x"));
    let qq = Value::Domain(bela_polys::domain::Dom::QQ);
    let ring = op("Domain.old_poly_ring", vec![qq, x]);
    let dtype = crate::object::attr::get(&c, &ring, "dtype").unwrap();
    assert!(matches!(&dtype, Value::Class(n) if n.as_ref() == "DMP"));
    let one = crate::object::attr::get(&c, &ring, "one").unwrap();
    assert!(crate::NativeHost.instance_of(&one, &dtype).unwrap());
    assert!(
        !crate::NativeHost
            .instance_of(&Value::int(1), &dtype)
            .unwrap()
    );
    let zz = Value::Domain(bela_polys::domain::Dom::ZZ);
    let dtype = crate::object::attr::get(&c, &zz, "dtype").unwrap();
    assert!(
        crate::NativeHost
            .instance_of(&Value::int(1), &dtype)
            .unwrap()
    );
}

fn probe(args: Vec<Value>) -> Value {
    let c = ctx();
    let spec = class::spec("sympy_bela._probes.BasicKindProbe").unwrap();
    base::construct(&c, &Value::ClassIdentity(spec.identity()), args, vec![]).unwrap()
}

#[test]
fn raw_basic_arguments_are_kept_exactly() {
    // SymPy: MediumN('m', 2).args == ('m', 2) (a str and an int), and
    // MediumN('m', [1, 2]) keeps the very list (G16).
    use crate::object::{attr, compare, copy, key, list, repr};
    let c = ctx();
    let a = probe(vec![Value::str("m"), Value::int(2)]);
    let args = attr::get(&c, &a, "args").unwrap();
    let Value::Tuple(items) = &args else {
        panic!("a tuple")
    };
    assert!(matches!(&items[0], Value::Str(s) if s.as_ref() == "m"));
    assert!(matches!(&items[1], Value::Int(_)));
    assert_eq!(repr::of(&c, &args).unwrap(), "('m', 2)");
    // Equality and hash are the argument tuples'.
    let b = probe(vec![Value::str("m"), Value::int(2)]);
    let other = probe(vec![Value::str("m"), Value::int(3)]);
    assert!(compare::equal(&c, &a, &b).unwrap());
    assert!(!compare::equal(&c, &a, &other).unwrap());
    assert_eq!(key::hash(&a).unwrap(), key::hash(&b).unwrap());
    // A mutable argument is the very object, and makes the instance unhashable.
    let l = Value::Shared(list::new(vec![Value::int(1)]).object());
    let with_list = probe(vec![Value::str("m"), l.clone()]);
    let Value::Tuple(items) = attr::get(&c, &with_list, "args").unwrap() else {
        panic!("a tuple")
    };
    let (Value::Shared(x), Value::Shared(y)) = (&items[1], &l) else {
        panic!("engine lists")
    };
    assert!(x.is(y));
    assert!(key::hash(&with_list).is_err());
    // A copy reconstructs on the same exact arguments.
    let copied = copy::shallow(&c, &a).unwrap();
    assert_eq!(
        repr::of(&c, &attr::get(&c, &copied, "args").unwrap()).unwrap(),
        "('m', 2)"
    );
    // Basic arguments alone keep the node's arguments.
    let s = Value::Expr(bela_core::Context::global().symbol("s"));
    let plain = probe(vec![s]);
    assert_eq!(
        repr::of(&c, &attr::get(&c, &plain, "args").unwrap()).unwrap(),
        "(s,)"
    );
}

#[test]
fn a_native_node_carries_its_class_assumptions() {
    // Object-M (G3 residue): Quaternion's `is_commutative = False`
    // is the natively made node's assumption, as SymPy's
    // `default_assumptions`, without a runtime.
    use bela_core::assume::{Fact, ask};
    let c = ctx();
    let spec = &crate::ops::quaternion_object::QUATERNION;
    let args = [Value::int(1), Value::int(2), Value::int(3), Value::int(4)];
    let obj = class::basic_new(&c, spec, &spec.identity(), &args).unwrap();
    let node = c.host.convert(c.core, &obj).unwrap();
    assert_eq!(ask(&node, Fact::Commutative), Some(false));
}
