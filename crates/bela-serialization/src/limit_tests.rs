//! Values at the limits of the format: writer and reader refuse the same.

use bela_core::{Compound, Context, Expr, Node};
use bela_polys::densebasic::dmp_from_dict;
use bela_polys::domain::{Coef, Dom};
use bela_polytools::poly::Poly;
use bela_polytools::poly::basic::PolyBasicContext as _;

use crate::error::Error;
use crate::header;
use crate::limits::{Budget, GENERATORS};
use crate::primitives::Output;
use crate::reader::read_within;
use crate::writer::write_within;
use crate::{Value, Values, read, write};

fn single(e: Expr) -> Values {
    Values::Single(Value::Expr(e))
}

fn is_limit<T>(result: crate::Result<T>) -> bool {
    matches!(result, Err(Error::Limit(_)))
}

fn symbols(c: &Context, n: usize) -> Vec<Expr> {
    (0..n).map(|i| c.symbol(&format!("x{i}"))).collect()
}

/// The product of `n` generators.
fn product(c: &Context, n: usize) -> Expr {
    let terms = [(vec![1; n], Coef::Int(1.into()))];
    let poly = Poly {
        rep: dmp_from_dict(&terms, n - 1, &Dom::ZZ),
        gens: symbols(c, n),
        dom: Dom::ZZ,
    };
    c.poly_node(&poly, false)
}

#[test]
fn a_polynomial_in_too_many_generators_is_refused() {
    let c = Context::new();
    let file = write(&single(product(&c, GENERATORS))).unwrap();
    assert!(read(&c, &file).is_ok());
    assert!(is_limit(write(&single(product(&c, GENERATORS + 1)))));

    // The same in a file: symbols, the domain ZZ, and the zero polynomial.
    let n = GENERATORS as u64 + 1;
    let mut nodes = Output::default();
    for i in 0..n {
        nodes.uint(4);
        nodes.string(&format!("x{i}"));
    }
    nodes.uint(14);
    nodes.uint(0);
    nodes.uint(13);
    nodes.flag(false);
    nodes.uint(n);
    (0..=n).for_each(|i| nodes.uint(i));
    nodes.uint(0);
    let mut end = Output::default();
    end.uint(0);
    end.uint(n + 1);
    let count = GENERATORS + 3;
    let file = header::assemble([].iter().copied(), count, &nodes.0, &end.0);
    assert!(is_limit(read(&c, &file)));
}

#[test]
fn nodes_walked_again_and_again_are_counted() {
    let c = Context::new();
    let compound = |k, args: Vec<Expr>| c.intern(Node::Compound(k, args.into()));
    let x = c.symbol("x");
    let limits = compound(Compound::Tuple, vec![x.clone()]);
    let point = compound(Compound::Tuple, vec![c.zero()]);
    let integral = |e| compound(Compound::Integral, vec![e, limits.clone()]);
    let integrals = (0..20).fold(x.clone(), |e, _| integral(e));
    let subs = |e| compound(Compound::Subs, vec![e, limits.clone(), point.clone()]);
    let nested = (0..8).fold(limits.clone(), |e, _| {
        subs(compound(Compound::Tuple, vec![e, x.clone()]))
    });
    for e in [integrals, nested] {
        let file = write(&single(e.clone())).unwrap();
        // The least number of nodes that is enough, for both sides.
        let enough = |n| write_within(&single(e.clone()), Budget::of(0, n)).is_ok();
        let least = (0..100_000).find(|n| enough(*n)).unwrap();
        assert!(least > 200, "{least}");
        assert!(read_within(&c, &file, Budget::of(0, least)).is_ok());
        assert!(is_limit(read_within(&c, &file, Budget::of(0, least - 1))));
        assert!(is_limit(write_within(&single(e), Budget::of(0, least - 1))));
    }
}

#[test]
fn more_than_eight_nested_substitutions_are_refused() {
    let c = Context::new();
    let x = c.symbol("x");
    let tuple = |e| c.intern(Node::Compound(Compound::Tuple, [e].into()));
    let nested = |n| {
        (0..n).fold(tuple(x.clone()), |e, _| {
            let args = [tuple(e), tuple(x.clone()), tuple(c.zero())];
            c.intern(Node::Compound(Compound::Subs, args.into()))
        })
    };
    assert!(write(&single(nested(8))).is_ok());
    let error = write(&single(nested(9))).unwrap_err().to_string();
    assert!(
        error.contains("more than 8 Subs inside each other"),
        "{error}"
    );
}

#[test]
fn containers_are_nested_within_a_limit() {
    let c = Context::new();
    let nested = |n: usize| {
        let list = (1..n).fold(Value::List([].into()), |v, i| match i % 2 {
            0 => Value::List([v].into()),
            _ => Value::Tuple([v].into()),
        });
        Values::Single(list)
    };
    let file = write(&nested(crate::CONTAINERS)).unwrap();
    assert!(read(&c, &file).is_ok());
    assert!(is_limit(write(&nested(crate::CONTAINERS + 1))));

    let count = 100_000;
    let mut nodes = Output::default();
    nodes.uint(24);
    nodes.uint(0);
    for i in 0..count - 1 {
        nodes.uint(23);
        nodes.uint(1);
        nodes.uint(i);
    }
    let mut end = Output::default();
    end.uint(0);
    end.uint(count - 1);
    let file = header::assemble([].iter().copied(), count as usize, &nodes.0, &end.0);
    assert!(is_limit(read(&c, &file)));
}
