//! Object-N: registered node hooks (G26), the native `Basic.__new__`
//! keyword rule (G24), the function metaclasses (G27), defaults made once
//! (G28) and `type(value)(items)` (G29).
use crate::object::{base, class, construct, dict, list};
use crate::op::{Lit, Op, Ty, opt};
use crate::{Args, Ctx, Result, Value};

use super::tests::ctx;

fn probe(args: Vec<Value>) -> (Value, bela_core::Expr) {
    let c = ctx();
    let spec = class::spec("sympy_bela._probes.NodeHookProbe").unwrap();
    let obj = base::construct(&c, &Value::ClassIdentity(spec.identity()), args, vec![]).unwrap();
    let node = c.basic(&obj).unwrap();
    (obj, node)
}

#[test]
fn private_basic_args_read_retained_arguments_and_explicit_overrides() {
    let c = ctx();
    let spec = class::spec("sympy_bela._probes.NodeHookProbe").unwrap();
    let raw = Value::Shared(list::new(vec![Value::int(3)]).object());
    let object = base::construct(
        &c,
        &Value::ClassIdentity(spec.identity()),
        vec![raw.clone()],
        vec![],
    )
    .unwrap();
    let Value::Tuple(args) = super::attr::get(&c, &object, "_args").unwrap() else {
        panic!("Basic._args is a tuple")
    };
    let (Value::Shared(actual), Value::Shared(expected)) = (&args[0], &raw) else {
        panic!("raw argument stays shared")
    };
    assert!(actual.is(expected));
    super::attr::set(&c, &object, "_args", Value::Tuple(vec![Value::int(9)])).unwrap();
    let Value::Tuple(overridden) = super::attr::get(&c, &object, "_args").unwrap() else {
        panic!("explicit _args override")
    };
    assert!(crate::context::native_eq(&overridden[0], &Value::int(9)));
}

#[test]
fn a_basic_backed_instance_inherits_the_node_printer() {
    let c = ctx();
    let (object, _) = probe(vec![Value::Expr(c.core.symbol("x"))]);
    assert_eq!(super::repr::of(&c, &object).unwrap(), "NodeHookProbe(x)");
}

#[test]
fn the_basic_index_does_not_keep_a_dead_instances_node() {
    let c = ctx();
    let (object, node) = probe(vec![Value::Expr(c.core.symbol("weak_basic_index"))]);
    let weak = node.downgrade();
    drop(node);
    assert!(weak.is_alive());
    drop(object);
    assert!(!weak.is_alive());
}

#[test]
fn legacy_dispatch_respects_a_general_instances_method_override() {
    static REPLACEMENT: Op = Op::function(
        "_object_bridge_identity",
        "sympy_bela._probes.object_bridge_identity",
        &[
            crate::op::pos("_captures", Ty::Any),
            crate::op::pos("argument", Ty::Any),
        ],
        Ty::Any,
        |_c, a| Ok(a.value(1)),
    )
    .borrow_objects();
    let c = ctx();
    let argument = Value::Expr(c.core.symbol("x"));
    let (object, _) = probe(vec![argument.clone()]);
    let replacement = super::callable::function(super::callable::Function {
        op: &REPLACEMENT,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "identity",
        qualname: "identity",
        module: "sympy_bela._probes",
    });
    super::attr::set(&c, &object, "_eval_derivative", replacement).unwrap();
    let result =
        crate::method_dispatch::call(&c, &object, "_eval_derivative", vec![argument.clone()])
            .unwrap();
    assert!(c.host.same_object(&result, &argument));
}

#[test]
fn a_native_node_uses_its_registered_derivative() {
    // SymPy's Derivative calls `_eval_derivative(s)` when the node has `s`
    // free (and is zero otherwise, before any hook, as here natively).
    let core = bela_core::Context::global();
    let (s, x) = (core.symbol("s"), core.symbol("x"));
    let (_obj, node) = probe(vec![Value::Expr(s.clone())]);
    let d = bela_core::diff::diff(&node, &s).unwrap();
    assert_eq!(d, node, "{d:?}");
    assert_eq!(bela_core::diff::diff(&node, &x).unwrap(), core.integer(0));
}

#[test]
fn a_native_node_uses_its_registered_substitution() {
    // SymPy: TransferFunction(s + 1, s, s).subs(s, x) is the same object;
    // other substitutions go on as usual.
    let core = bela_core::Context::global();
    let (s, y, x) = (core.symbol("s"), core.symbol("y"), core.symbol("x"));
    let (_obj, node) = probe(vec![Value::Expr(s.clone()), Value::Expr(y.clone())]);
    assert_eq!(core.subs(&node, &s, &x).unwrap(), node);
    let other = core.subs(&node, &y, &x).unwrap();
    assert_ne!(other, node);
    assert_eq!(other.args().get(1), Some(&x), "{other:?}");
}

#[test]
fn the_inherited_basic_constructor_rejects_keywords() {
    // SymPy: Orienter(foo=1) raises TypeError: Basic.__new__() got an
    // unexpected keyword argument 'foo'.
    let c = ctx();
    let spec = class::spec("sympy.vector.orienters.Orienter").unwrap();
    let err = base::construct(
        &c,
        &Value::ClassIdentity(spec.identity()),
        vec![],
        vec![("foo".into(), Value::int(1))],
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Basic.__new__() got an unexpected keyword argument 'foo'"
    );
    // A list argument is kept as it is (A7.3b).
    let items = Value::Shared(list::new(vec![Value::int(1)]).object());
    let obj = base::construct(
        &c,
        &Value::ClassIdentity(spec.identity()),
        vec![items.clone()],
        vec![],
    )
    .unwrap();
    let args = crate::object::attr::get(&c, &obj, "args").unwrap();
    let Value::Tuple(args) = args else {
        panic!("{args:?}")
    };
    assert!(c.host.same_object(&args[0], &items));
}

#[test]
fn function_classes_are_instances_of_their_metaclasses() {
    use bela_core::raw::FunctionRef;
    let c = ctx();
    let f = Value::Function(FunctionRef::Head(
        bela_core::function::FunctionHead::undefined("f", &[]).unwrap(),
    ));
    let sin = Value::Function(FunctionRef::Builtin(bela_core::Func::Sin));
    let undefined = Value::Class("UndefinedFunction".into());
    let function_class = Value::Class("sympy.core.function.FunctionClass".into());
    assert!(c.host.instance_of(&f, &undefined).unwrap());
    assert!(!c.host.instance_of(&sin, &undefined).unwrap());
    assert!(c.host.instance_of(&f, &function_class).unwrap());
    assert!(c.host.instance_of(&sin, &function_class).unwrap());
    // `f(t).func` (M5) is the class the source's printers test.
    let t = bela_core::Context::global().symbol("t");
    let head = bela_core::function::FunctionHead::undefined("f", &[]).unwrap();
    let applied = Value::Expr(bela_core::Context::global().apply(&head, &[t]).unwrap());
    let func = crate::object::attr::get(&c, &applied, "func").unwrap();
    assert!(c.host.instance_of(&func, &undefined).unwrap());
}

fn first(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(0))
}

static CAPTURED: Op = Op::function(
    "object_n_probe.captured",
    "sympy_bela._probes.captured",
    &[opt(
        "kind",
        Ty::Any,
        Lit::Captured("sympy_bela._probes", "ProbeKind"),
    )],
    Ty::Any,
    first,
);
static SHARED_DICT: Op = Op::function(
    "object_n_probe.shared_dict",
    "sympy_bela._probes.shared_dict",
    &[opt(
        "eqns",
        Ty::Any,
        Lit::SharedDict("sympy_bela._probes.shared_dict.eqns"),
    )],
    Ty::Any,
    first,
);
static SHARED_LIST: Op = Op::function(
    "object_n_probe.shared_list",
    "sympy_bela._probes.shared_list",
    &[opt(
        "items",
        Ty::Any,
        Lit::SharedList("sympy_bela._probes.shared_list.items"),
    )],
    Ty::Any,
    first,
);

fn default_of(op: &'static Op) -> Value {
    let c = ctx();
    let bound = crate::bind(op, vec![], std::iter::empty::<(&str, Value)>()).unwrap();
    op.run(&c, &bound).unwrap()
}

#[test]
fn defaults_are_made_once() {
    let c = ctx();
    // SymPy: SymbolicSystem(..).output_eqns is SymbolicSystem(..).output_eqns.
    let (a, b) = (default_of(&SHARED_DICT), default_of(&SHARED_DICT));
    assert!(dict::of(&a).is_some());
    assert!(c.host.same_object(&a, &b));
    let (a, b) = (default_of(&SHARED_LIST), default_of(&SHARED_LIST));
    assert!(list::of(&a).is_some());
    assert!(c.host.same_object(&a, &b));
    // A captured default is one value (natively the named default).
    let (a, b) = (default_of(&CAPTURED), default_of(&CAPTURED));
    assert!(matches!(a, Value::Builtin("ProbeKind")), "{a:?}");
    assert!(matches!(b, Value::Builtin("ProbeKind")), "{b:?}");
    assert_eq!(CAPTURED.text_signature(), "(kind=ProbeKind)");
    assert_eq!(SHARED_DICT.text_signature(), "(eqns={})");
}

#[test]
fn type_of_value_rebuilds_builtin_containers() {
    let c = ctx();
    let items = || Value::Tuple(vec![Value::int(1), Value::int(2)]);
    let like = |v: Value, args: Vec<Value>| construct::construct_like(&c, &v, args, vec![]);
    let repr = |v: Value| c.host.repr(&v).unwrap();
    let l = like(Value::List(vec![]), vec![items()]).unwrap();
    assert!(list::of(&l).is_some());
    assert_eq!(repr(l), "[1, 2]");
    assert_eq!(
        repr(like(Value::Tuple(vec![]), vec![items()]).unwrap()),
        "(1, 2)"
    );
    assert_eq!(
        repr(like(Value::str("a"), vec![Value::int(7)]).unwrap()),
        "'7'"
    );
    assert_eq!(repr(like(Value::str("a"), vec![]).unwrap()), "''");
    assert!(matches!(
        like(Value::Bytes(vec![].into()), vec![items()]).unwrap(),
        Value::Bytes(b) if &*b == [1u8, 2]
    ));
    let pairs = Value::List(vec![Value::Tuple(vec![Value::str("k"), Value::int(1)])]);
    let d = like(Value::Dict(vec![]), vec![pairs.clone()]).unwrap();
    assert_eq!(c.host.repr(&d).unwrap(), "{'k': 1}");
    // `defaultdict(items)`: the items are the factory (CPython's error).
    let dd = Value::Shared(dict::new_default(Value::None).object());
    let err = like(dd, vec![pairs]).unwrap_err();
    assert_eq!(err.to_string(), "first argument must be callable or None");
    let s = like(Value::Set(vec![]), vec![items()]).unwrap();
    assert_eq!(crate::object::iter::items(&c, &s).unwrap().len(), 2);
    // CPython's argument rules.
    let err = like(Value::List(vec![]), vec![items(), items()]).unwrap_err();
    assert_eq!(err.to_string(), "list expected at most 1 argument, got 2");
    let err = construct::construct_like(
        &c,
        &Value::Tuple(vec![]),
        vec![],
        vec![("x".into(), Value::int(1))],
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "tuple() takes no keyword arguments");
}

#[test]
fn setting_an_attribute_of_a_builtin_value_is_cpythons_error() {
    // CPython 3.14: setattr(None, 'name', 'x').
    let c = ctx();
    for (value, class) in [
        (Value::None, "NoneType"),
        (Value::int(1), "int"),
        (Value::Bool(true), "bool"),
        (Value::str("s"), "str"),
        (Value::Tuple(vec![]), "tuple"),
        (Value::Shared(list::new(vec![]).object()), "list"),
        (
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
            "dict",
        ),
    ] {
        let err = crate::object::attr::set(&c, &value, "name", Value::str("x")).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!(
                "'{class}' object has no attribute 'name' and no __dict__ for setting new attributes"
            )
        );
        assert_eq!(crate::exception_class(&err), Some("AttributeError"));
    }
}

static NE_FALSE: Op = Op::method(
    "NeProbe.__ne__",
    "sympy_bela._probes.NeProbe.__ne__",
    "NeProbe",
    &[
        crate::op::pos("self", Ty::Any),
        crate::op::pos("other", Ty::Any),
    ],
    Ty::Any,
    |_c: &Ctx<'_>, _a: &Args| -> Result<Value> { Ok(Value::Bool(false)) },
);
static NE_PROBE: class::ClassSpec = class::ClassSpec {
    key: "sympy_bela._probes.NeProbe",
    name: "NeProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[&NE_FALSE],
};

static PLAIN: class::ClassSpec = class::ClassSpec {
    key: "sympy_bela._probes.PlainNeProbe",
    name: "PlainNeProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};

#[test]
fn not_equal_calls_a_native_ne() {
    // `_NamedMixin` name: `name != name` is its `__ne__` (False),
    // not the inverse of identity equality.
    use crate::Host as _;
    let name = Value::Shared(crate::object::instance::new(&NE_PROBE, NE_PROBE.identity()).object());
    let ne = crate::NativeHost.rich_compare("!=", &name, &name).unwrap();
    assert!(matches!(ne, Value::Bool(false)), "{ne:?}");
    // Without `__ne__`: the inverse of `==` (identity here).
    let plain = Value::Shared(crate::object::instance::new(&PLAIN, PLAIN.identity()).object());
    let other = Value::Shared(crate::object::instance::new(&PLAIN, PLAIN.identity()).object());
    assert!(matches!(
        crate::NativeHost
            .rich_compare("!=", &plain, &plain)
            .unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        crate::NativeHost
            .rich_compare("!=", &plain, &other)
            .unwrap(),
        Value::Bool(true)
    ));
}

#[test]
fn a_primitive_expression_class_value_constructs_natively() {
    // `_native_invoke(Add, 1, 1, evaluate=False)` from C is SymPy's
    // `Add(1, 1, evaluate=False)`.
    let c = ctx();
    let op = crate::ops::find("_native_invoke").unwrap();
    let run = |class: &str, kw: Vec<(&str, Value)>| {
        let bound = crate::bind(
            op,
            vec![Value::Class(class.into()), Value::int(1), Value::int(1)],
            kw.into_iter(),
        )
        .unwrap();
        c.host.repr(&op.run(&c, &bound).unwrap()).unwrap()
    };
    assert_eq!(run("Add", vec![("evaluate", Value::Bool(false))]), "1 + 1");
    assert_eq!(run("Add", vec![]), "2");
    assert_eq!(run("Mul", vec![("evaluate", Value::Bool(false))]), "1*1");
}
