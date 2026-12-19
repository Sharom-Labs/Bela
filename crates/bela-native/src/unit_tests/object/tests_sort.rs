//! Native sorted and list.sort protocol tests (contract A6.8, G25).

use crate::Value;
use crate::object::{attr, list, sort};

use super::tests::ctx;

#[test]
fn native_sorted_and_list_sort_follow_the_source() {
    let c = ctx();
    let ints = |xs: &[i64]| Value::List(xs.iter().map(|&x| Value::int(x)).collect());
    let as_ints = |v: &Value| -> Vec<i64> {
        list::items(&list::of(v).unwrap())
            .unwrap()
            .iter()
            .map(|x| {
                c.host
                    .index_integer(x)
                    .unwrap()
                    .to_big()
                    .try_into()
                    .unwrap()
            })
            .collect()
    };
    let out = sort::sorted(&c, &ints(&[3, 1, 2]), None, Some(Value::Bool(true))).unwrap();
    assert_eq!(as_ints(&out), [3, 2, 1]);
    // Tuples: `==` until the first unequal pair, then `<` on it (stable).
    let pairs = Value::List(vec![
        Value::Tuple(vec![Value::int(2), Value::str("b")]),
        Value::Tuple(vec![Value::int(1), Value::str("z")]),
        Value::Tuple(vec![Value::int(2), Value::str("a")]),
    ]);
    let out = sort::sorted(&c, &pairs, None, None).unwrap();
    let firsts = list::items(&list::of(&out).unwrap()).unwrap();
    assert!(matches!(&firsts[0], Value::Tuple(t) if c.host.repr(&t[1]).unwrap() == "'z'"));
    assert!(matches!(&firsts[1], Value::Tuple(t) if c.host.repr(&t[1]).unwrap() == "'a'"));
    // l.sort(): in place, keyword-only, CPython's messages.
    let l = Value::Shared(list::new(vec![Value::int(2), Value::int(0), Value::int(1)]).object());
    attr::call(&c, &l, "sort", vec![]).unwrap();
    assert_eq!(as_ints(&l), [0, 1, 2]);
    attr::call_kw(
        &c,
        &l,
        "sort",
        vec![],
        vec![("reverse".into(), Value::int(1))],
    )
    .unwrap();
    assert_eq!(as_ints(&l), [2, 1, 0]);
    let e = attr::call(&c, &l, "sort", vec![Value::None]).unwrap_err();
    assert!(
        e.to_string()
            .contains("sort() takes no positional arguments"),
        "{e}"
    );
    let e = attr::call_kw(&c, &l, "sort", vec![], vec![("x".into(), Value::None)]).unwrap_err();
    assert!(
        e.to_string().contains("unexpected keyword argument 'x'"),
        "{e}"
    );
    let mixed = Value::List(vec![Value::int(1), Value::str("a")]);
    let e = sort::sorted(&c, &mixed, None, None).unwrap_err();
    assert!(e.to_string().contains("'<' not supported"), "{e}");
}

#[test]
fn type_descriptors_of_a_native_class_keep_cpythons_errors() {
    // Registry probe: `Registry.__setattr__(r, '__dict__', [])`
    // reaches `setattr(type(r), '__dict__', [])`.
    use crate::object::{base, class};
    let c = ctx();
    let spec = class::spec("sympy_bela._probes.TupleProbe").unwrap();
    let set = |name: &str, v: Value| base::class_set(&c, base::Base::Native(spec), name, v);
    let e = set("__dict__", Value::List(vec![])).unwrap_err();
    assert!(
        e.to_string()
            .contains("attribute '__dict__' of 'type' objects is not writable")
    );
    let e = set("__flags__", Value::int(1)).unwrap_err();
    assert!(e.to_string().contains("readonly attribute"), "{e}");
    let e = set("__name__", Value::int(1)).unwrap_err();
    assert!(
        e.to_string()
            .contains("can only assign string to TupleProbe.__name__, not 'int'"),
        "{e}"
    );
    let e = set("__bases__", Value::int(1)).unwrap_err();
    assert!(
        e.to_string()
            .contains("can only assign tuple to TupleProbe.__bases__, not int"),
        "{e}"
    );
    let e = base::class_del(&c, base::Base::Native(spec), "__module__").unwrap_err();
    assert!(
        e.to_string()
            .contains("cannot delete '__module__' attribute of immutable type 'TupleProbe'"),
        "{e}"
    );
    // An ordinary name still lands in the class namespace.
    set("probe_attr", Value::int(5)).unwrap();
    assert!(matches!(
        base::class_get(&c, base::Base::Native(spec), "probe_attr").unwrap(),
        Value::Int(_)
    ));
    base::class_del(&c, base::Base::Native(spec), "probe_attr").unwrap();
}
