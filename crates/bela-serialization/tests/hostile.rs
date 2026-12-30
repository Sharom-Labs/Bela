//! Small files that were made to be deep or slow.

use std::time::{Duration, Instant};

use bela_core::function::FunctionHead;
use bela_core::{Compound, Context, Expr, Node};
use bela_serialization::{Value, Values, read, write};

fn compound(c: &Context, class: Compound, args: Vec<Expr>) -> Expr {
    c.intern(Node::Compound(class, args.into()))
}

fn tuple(c: &Context, args: Vec<Expr>) -> Expr {
    compound(c, Compound::Tuple, args)
}

/// Write `e` and read it, in another context, on a small stack.
fn there_and_back(make: impl FnOnce(&Context) -> Expr + Send + 'static) {
    let started = Instant::now();
    let work = move || {
        let file = write(&Values::Single(Value::Expr(make(&Context::new())))).unwrap();
        drop(read(&Context::new(), &file).unwrap());
    };
    let thread = std::thread::Builder::new().stack_size(1 << 20);
    thread.spawn(work).unwrap().join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn deep_wild_symbols_are_dropped_one_by_one() {
    there_and_back(|c| {
        (0..30_000).fold(c.symbol("x"), |e, _| {
            c.wild("w", &[], vec![e], vec![]).unwrap()
        })
    });
}

/// The name of a point goes into the points further inside.
#[test]
fn names_do_not_multiply() {
    there_and_back(|c| {
        let x = c.symbol("x");
        let f = FunctionHead::undefined_with_nargs("f", &[], None).unwrap();
        (0..7).fold(c.symbol("y"), |e, _| {
            let body = c.apply_unevaluated(&f, &[e.clone(), x.clone()]).unwrap();
            let (x, e) = (tuple(c, vec![x.clone()]), tuple(c, vec![e]));
            compound(c, Compound::Subs, vec![body, x, e])
        })
    });
}

#[test]
fn deep_sparse_matrices_are_quick() {
    there_and_back(|c| {
        (0..1000).fold(c.symbol("x"), |e, _| {
            let matrix = bela_core::matrix_data::Matrix {
                rows: 1,
                cols: 2,
                data: vec![e, c.symbol("x")],
            };
            bela_core::matrix_node::from_matrix_sparse(c, &matrix)
        })
    });
}

#[test]
fn many_facts_are_quick() {
    there_and_back(|c| {
        let own: Vec<_> = (0..40_000).map(|i| (format!("q{i}"), true)).collect();
        c.symbol_custom(Some("x"), &[], &own, None).unwrap()
    });
}

#[test]
fn a_shared_signature_is_checked_once() {
    there_and_back(|c| {
        let symbols = (0..5000).map(|i| c.symbol(&format!("x{i}"))).collect();
        let signature = tuple(c, symbols);
        let lambda = |i| compound(c, Compound::Lambda, vec![signature.clone(), c.int(i)]);
        tuple(c, (0..5000).map(lambda).collect())
    });
}

#[test]
fn a_shared_polynomial_is_checked_once() {
    there_and_back(|c| {
        let x = c.symbol("x");
        let power = |n| c.intern(Node::Pow([x.clone(), c.int(n)]));
        let terms: Vec<Expr> = (2..4000).map(power).collect();
        let sum = c.stored_assoc(false, terms, false, &mut 0).unwrap();
        let root = |i| compound(c, Compound::CRootOf, vec![sum.clone(), c.int(i)]);
        tuple(c, (0..3999).map(root).collect())
    });
}

#[test]
fn many_numbers_of_arguments_are_quick() {
    there_and_back(|c| {
        let nargs: Vec<usize> = (1..100_000).collect();
        let f = FunctionHead::undefined_with_nargs("f", &[], Some(&nargs)).unwrap();
        let applied = |i| c.apply_unevaluated(&f, &[c.int(i)]).unwrap();
        tuple(c, (0..20_000).map(applied).collect())
    });
}
