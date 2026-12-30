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

/// A file with one value, the last of these nodes without classes.
fn file_of(nodes: &[Vec<u8>]) -> Vec<u8> {
    let mut end = Output::default();
    end.uint(0);
    end.uint(nodes.len() as u64 - 1);
    header::assemble([].iter().copied(), nodes.len(), &nodes.concat(), &end.0)
}

fn node(write: impl FnOnce(&mut Output)) -> Vec<u8> {
    let mut out = Output::default();
    write(&mut out);
    out.0
}

fn uints(numbers: &[u64]) -> Vec<u8> {
    node(|out| numbers.iter().for_each(|&n| out.uint(n)))
}

#[test]
fn a_count_beyond_the_end_takes_no_memory() {
    let c = Context::new();
    for n in [100, 1 << 40, u64::MAX] {
        let long = [
            uints(&[23, n]),
            uints(&[24, n]),
            uints(&[25, n]),
            uints(&[26, n]),
            uints(&[22, n]),
            uints(&[1, n]),
            uints(&[8, 0, n]),
            uints(&[8, 0, 0, n]),
            uints(&[12, 0, n, 1]),
            uints(&[12, 2, 2, 2, n]),
        ];
        for node in long {
            assert!(read(&c, &file_of(std::slice::from_ref(&node))).is_err());
        }
        let nodes = header::assemble([].iter().copied(), n as usize, &[16], &[0, 0]);
        assert!(read(&c, &nodes).is_err());
    }
}

#[test]
fn matrices_without_cells_have_a_largest_size() {
    let c = Context::new();
    let most = 1 << 24;
    for flavor in 0..4 {
        let file = |rows, columns| {
            let mut layout = vec![12, flavor, rows, columns];
            if flavor >= 2 {
                layout.push(0);
            }
            file_of(&[uints(&layout)])
        };
        assert!(read(&c, &file(most, 0)).is_ok());
        assert!(read(&c, &file(0, most)).is_ok());
        for (rows, columns) in [
            (most + 1, 0),
            (0, most + 1),
            (1 << 63, 0),
            (1 << 63, 2),
            (1 << 32, 1 << 32),
            (u64::MAX, u64::MAX),
        ] {
            let error = read(&c, &file(rows, columns));
            assert!(is_limit(error), "{flavor}: {rows} x {columns}");
        }
    }
}

#[test]
fn floats_have_a_largest_exponent_and_precision() {
    let c = Context::new();
    let float = |bits: u64, exponent: &num_bigint::BigInt| {
        file_of(&[node(|out| {
            out.uint(3);
            out.uint(bits);
            out.integer(&1.into());
            out.integer(exponent);
        })])
    };
    let one = num_bigint::BigInt::from(1);
    let too_large: num_bigint::BigInt = &one << 65_536u32;
    let largest: num_bigint::BigInt = &too_large - 1;
    for exponent in [largest.clone(), -&largest] {
        let file = float(53, &exponent);
        let value = read(&c, &file).unwrap();
        assert_eq!(write(&value).unwrap(), file);
    }
    assert!(is_limit(read(&c, &float(53, &too_large))));
    assert!(is_limit(read(&c, &float(53, &-too_large))));
    assert!(read(&c, &float(1 << 22, &one)).is_ok());
    assert!(is_limit(read(&c, &float((1 << 22) + 1, &one))));
    assert!(is_limit(read(&c, &float(u64::MAX, &one))));
}

/// Python hashes a shared tuple once for each time that it occurs.
#[test]
fn shared_tuples_in_keys_are_counted_written_out() {
    let c = Context::new();
    for (kind, collection) in [(23, 26), (27, 26), (23, 27), (23, 25)] {
        let file = |levels: u64| {
            let mut nodes = vec![uints(&[16])];
            nodes.extend((0..levels).map(|i| match kind {
                23 => uints(&[23, 2, i, i]),
                // The elements of a set are different.
                _ if i == 0 => uints(&[23, 1, 0]),
                _ if i % 2 == 1 => uints(&[27, 1, i]),
                _ => uints(&[23, 2, i, i]),
            }));
            nodes.push(match collection {
                25 => uints(&[25, 1, levels, 0]),
                _ => uints(&[collection, 1, levels]),
            });
            file_of(&nodes)
        };
        let small = read(&c, &file(20)).unwrap();
        assert!(write(&small).is_ok());
        assert!(is_limit(read(&c, &file(60))), "{kind} in {collection}");
        assert!(is_limit(read(&c, &file(900))), "{kind} in {collection}");
    }
    // The writer asks the same.
    let shared = |levels| {
        let tuple = (0..levels).fold(Value::None, |v, _| Value::Tuple([v.clone(), v].into()));
        Values::Single(Value::Set([tuple].into()))
    };
    assert!(write(&shared(20)).is_ok());
    assert!(is_limit(write(&shared(60))));
}

#[test]
fn a_set_holds_one_nan() {
    let nan = |bits| Value::Float(f64::NAN.to_bits() + bits);
    let set = |items: &[Value]| Values::Single(Value::Set(items.to_vec().into()));
    assert!(write(&set(&[nan(0), Value::None])).is_ok());
    let error = write(&set(&[nan(0), nan(1)])).unwrap_err().to_string();
    assert!(error.contains("several NaNs"), "{error}");
}
