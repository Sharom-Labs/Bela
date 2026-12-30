//! What comes back from a file, and what is refused.

use std::sync::Arc;

use bela_core::function::FunctionHead;
use bela_core::matrix_node;
use bela_core::{Compound, Context, Expr, Func, Node};
use bela_serialization::{Entries, Matrix, Value, Values, read, write};

fn file(value: Value) -> Vec<u8> {
    write(&Values::Single(value)).unwrap()
}

fn back(c: &Context, value: Value) -> Value {
    match read(c, &file(value)).unwrap() {
        Values::Single(value) => value,
        Values::Named(_) => panic!("a single value"),
    }
}

fn refusal(value: Value) -> String {
    match write(&Values::Single(value)) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("written"),
    }
}

fn tuple(c: &Context, items: Vec<Expr>) -> Expr {
    c.intern(Node::Compound(Compound::Tuple, items.into()))
}

#[test]
fn an_expression_comes_back_as_the_same_object() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let dummy = c.dummy(Some("t"), &[], None).unwrap();
    let sum = c.add([x.clone(), y.clone(), dummy]).unwrap();
    let held = c.add_unevaluated(vec![y, x]).unwrap();
    for e in [sum, held] {
        let Value::Expr(again) = back(&c, Value::Expr(e.clone())) else {
            panic!("an expression")
        };
        assert_eq!(again.id(), e.id());
    }
}

#[test]
fn one_object_stays_one_and_two_stay_two() {
    let c = Context::new();
    let list = Value::List(vec![Value::Expr(c.symbol("x"))].into());
    let Value::List(items) = &list else {
        unreachable!()
    };
    let twin = Value::List(items.to_vec().into());
    let Value::Tuple(all) = back(&c, Value::Tuple(vec![list.clone(), list, twin].into())) else {
        panic!("a tuple")
    };
    let address = |v: &Value| match v {
        Value::List(items) => items.address(),
        _ => panic!("a list"),
    };
    assert_eq!(address(&all[0]), address(&all[1]));
    assert_ne!(address(&all[0]), address(&all[2]));
}

/// Inside of tuples too, and when they are empty.
#[test]
fn empty_lists_are_told_apart() {
    let c = Context::new();
    let list = || Value::List(vec![].into());
    let tuple = |items: Vec<Value>| Value::Tuple(items.into());
    let shared = list();
    let all = back(
        &c,
        tuple(vec![
            tuple(vec![list()]),
            tuple(vec![list()]),
            tuple(vec![shared.clone()]),
            tuple(vec![shared, Value::None]),
        ]),
    );
    let Value::Tuple(all) = all else {
        panic!("a tuple")
    };
    let inner: Vec<usize> = all
        .iter()
        .map(|v| match v {
            Value::Tuple(items) => match &items[0] {
                Value::List(items) => items.address(),
                _ => panic!("a list"),
            },
            _ => panic!("a tuple"),
        })
        .collect();
    assert_ne!(inner[0], inner[1]);
    assert_ne!(inner[1], inner[2]);
    assert_eq!(inner[2], inner[3]);
}

#[test]
fn equal_sets_give_equal_files() {
    let c = Context::new();
    let items: Vec<Value> = ["x", "y", "z", "t"]
        .map(|n| Value::Expr(c.symbol(n)))
        .into();
    let backwards: Vec<Value> = items.iter().rev().cloned().collect();
    assert_eq!(
        file(Value::Set(items.into())),
        file(Value::Set(backwards.into()))
    );
}

#[test]
fn named_values_share_their_parts() {
    let c = Context::new();
    let x = Value::Expr(c.symbol("x"));
    let named = |names: [&str; 2]| {
        let values = names.map(|n| (n.to_string(), x.clone()));
        write(&Values::Named(values.into()))
    };
    let Values::Named(values) = read(&c, &named(["a", "b"]).unwrap()).unwrap() else {
        panic!("named values")
    };
    assert_eq!(values[1].0, "b");
    assert!(named(["a", "a"]).is_err());
    assert!(named(["a", ""]).is_err());
}

#[test]
fn mutable_and_immutable_matrices_are_told_apart() {
    let c = Context::new();
    let x = c.symbol("x");
    let sparse = Matrix {
        rows: 2,
        columns: 3,
        entries: Entries::Sparse(vec![(1, x.clone()), (5, c.int(7))]),
    };
    let Value::Matrix(m) = back(&c, Value::Matrix(Arc::new(sparse))) else {
        panic!("a mutable matrix")
    };
    assert!(matches!(&m.entries, Entries::Sparse(cells) if cells[1].0 == 5));
    let dense = bela_core::matrix_data::Matrix {
        rows: 1,
        cols: 2,
        data: vec![x, c.zero()],
    };
    for e in [
        matrix_node::from_matrix(&c, &dense),
        matrix_node::from_matrix_sparse(&c, &dense),
    ] {
        let Value::Expr(again) = back(&c, Value::Expr(e.clone())) else {
            panic!("an immutable matrix")
        };
        assert_eq!(again.id(), e.id());
    }
}

#[test]
fn what_cannot_be_stored_is_named_with_its_place() {
    let c = Context::new();
    let x = c.symbol("x");
    // A class that is not in the catalogue.
    let other = c.intern(Node::Compound(Compound::Set, [x.clone()].into()));
    let inside = tuple(&c, vec![x.clone(), tuple(&c, vec![other])]);
    let text = refusal(Value::List(vec![Value::None, Value::Expr(inside)].into()));
    assert_eq!(text, "cannot store a Set yet (at [1].args[1].args[0])");
    // An argument that the class cannot have.
    let bad = c.intern(Node::Compound(Compound::Lambda, [x.clone(), x].into()));
    assert!(refusal(Value::Expr(bad)).contains("Lambda with these arguments"));
}

#[test]
fn deep_and_shared_expressions_take_linear_time() {
    let c = Context::new();
    let x = c.symbol("x");
    let sin = |e: Expr| c.intern(Node::Func(Func::Sin, [e].into()));
    let deep = (0..100_000).fold(x.clone(), |e, _| sin(e));
    let f = FunctionHead::undefined("f", &[]).unwrap();
    let twice = |e: Expr| c.apply_unevaluated(&f, &[e.clone(), e]).unwrap();
    let shared = (0..10_000).fold(x, |e, _| twice(e));
    for e in [deep, shared] {
        let value = Value::FrozenSet(vec![Value::Expr(e.clone())].into());
        let Value::FrozenSet(items) = back(&c, value) else {
            panic!("a frozenset")
        };
        assert!(matches!(&items[0], Value::Expr(again) if again.id() == e.id()));
    }
}

#[test]
fn nested_integrals_come_back() {
    let c = Context::new();
    let x = c.symbol("x");
    let limits = tuple(&c, vec![x.clone()]);
    let nest = |n| {
        (0..n).fold(x.clone(), |e, _| {
            c.intern(Node::Compound(
                Compound::Integral,
                [e, limits.clone()].into(),
            ))
        })
    };
    back(&c, Value::Expr(nest(200)));
}

/// A process numbers its functions as it makes them. The name of a large point
/// must not depend on that.
#[test]
fn the_order_in_which_functions_are_made_does_not_matter() {
    let file = |names: [&str; 2]| {
        let c = Context::new();
        let functions = names.map(|n| FunctionHead::undefined(n, &[]).unwrap());
        let find = |name| functions.iter().find(|f| f.name() == name).unwrap();
        let x = c.symbol("x");
        let h = c
            .apply(&FunctionHead::undefined("h", &[]).unwrap(), &[x.clone()])
            .unwrap();
        let long = c.symbol(&"n".repeat(5000));
        let subs = ["made_a", "made_b"].map(|name| {
            let point = c.apply(find(name), &[long.clone()]).unwrap();
            c.subs_node(&h, std::slice::from_ref(&x), &[point]).unwrap()
        });
        write(&Values::Single(Value::Expr(c.add(subs).unwrap()))).unwrap()
    };
    assert!(file(["made_a", "made_b"]) == file(["made_b", "made_a"]));
}
