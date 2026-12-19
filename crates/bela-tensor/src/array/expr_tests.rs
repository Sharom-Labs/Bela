use super::{Array, Storage, expr as native, ops};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr};
use std::collections::BTreeMap;

fn tuple(c: &Context, values: &[i64]) -> Expr {
    c.tuple(&values.iter().map(|n| c.integer(*n)).collect::<Vec<_>>())
        .unwrap()
}

#[test]
fn native_explicit_array_roundtrips() {
    let c = Context::new();
    let data = c.tuple(&[tuple(&c, &[1, 0]), tuple(&c, &[0, 2])]).unwrap();
    for sparse in [false, true] {
        let e = native::construct(&c, &data, None, sparse).unwrap();
        assert_eq!(crate::display::to_str(&e), "[[1, 0], [0, 2]]");
        let a = native::read(&e).unwrap();
        assert_eq!(a.shape, vec![2, 2]);
        assert_eq!(
            native::dense(&c, &a).unwrap(),
            vec![c.integer(1), c.zero(), c.zero(), c.integer(2)]
        );
        let repr = crate::display::srepr(&e);
        assert!(repr.starts_with(if sparse {
            "ImmutableSparseNDimArray(Dict("
        } else {
            "ImmutableDenseNDimArray(Tuple("
        }));
        assert_eq!(native::pack(&c, a).unwrap(), e);
    }
    let sparse = native::dict(&c, vec![(tuple(&c, &[0, 1]), c.integer(7))]).unwrap();
    let e = native::construct(&c, &sparse, Some(&tuple(&c, &[2, 2])), true).unwrap();
    assert_eq!(crate::display::to_str(&e), "[[0, 7], [0, 0]]");
    assert_eq!(
        crate::display::srepr(&e),
        "ImmutableSparseNDimArray(Dict(Tuple(Integer(1), Integer(7))), Tuple(Integer(2), Integer(2)))"
    );
}

#[test]
fn explicit_array_value_invariants() {
    let c = Context::new();
    let ragged = c.tuple(&[tuple(&c, &[1]), tuple(&c, &[2, 3])]).unwrap();
    assert!(native::construct(&c, &ragged, None, false).is_err());
    assert!(native::construct(&c, &tuple(&c, &[1, 2]), Some(&tuple(&c, &[2, 2])), false).is_err());
    assert!(native::construct(&c, &tuple(&c, &[1]), Some(&tuple(&c, &[-1])), false).is_err());
    for storage in [Storage::Dense(vec![]), Storage::Sparse(BTreeMap::new())] {
        let e = native::pack(
            &c,
            Array {
                shape: vec![2, 0],
                storage,
            },
        )
        .unwrap();
        assert!(crate::display::to_str(&e).ends_with("([], (2, 0))"));
    }
    assert!(
        native::pack(
            &c,
            Array {
                shape: vec![usize::MAX, 2],
                storage: Storage::Sparse(BTreeMap::new())
            }
        )
        .is_err()
    );
    assert!(
        native::pack(
            &c,
            Array {
                shape: vec![2],
                storage: Storage::Dense(vec![c.one()])
            }
        )
        .is_err()
    );
    assert!(
        native::pack(
            &c,
            Array {
                shape: vec![2],
                storage: Storage::Sparse(BTreeMap::from([(2, c.one())]))
            }
        )
        .is_err()
    );
}

#[test]
fn explicit_array_tensor_kernels() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = Array {
        shape: vec![2, 2],
        storage: Storage::Dense(vec![c.integer(1), c.integer(2), c.integer(3), c.integer(4)]),
    };
    let b = ops::permute(&c, &a, &[1, 0]).unwrap();
    assert_eq!(
        crate::display::to_str(&native::pack(&c, b).unwrap()),
        "[[1, 3], [2, 4]]"
    );
    let d = ops::contract(&c, &a, &[vec![0, 1]], true).unwrap();
    assert_eq!(
        crate::display::to_str(&native::pack(&c, d).unwrap()),
        "[1, 4]"
    );
    let t = ops::contract(&c, &a, &[vec![0, 1]], false).unwrap();
    assert!(t.shape.is_empty());
    assert_eq!(native::dense(&c, &t).unwrap(), vec![c.integer(5)]);
    assert!(ops::contract(&c, &a, &[vec![0, 0]], false).is_err());
    assert!(ops::contract(&c, &a, &[vec![0]], true).is_err());
    assert!(ops::permute(&c, &a, &[0, 0]).is_err());
    let a = Array {
        shape: vec![2],
        storage: Storage::Sparse(BTreeMap::from([(0, c.integer(2))])),
    };
    let p = ops::product(&c, &[a.clone(), a], true).unwrap();
    assert_eq!(p.shape, vec![2, 2]);
    assert!(matches!(&p.storage,Storage::Sparse(v) if v.len() == 1));
    assert_eq!(
        crate::display::to_str(&native::pack(&c, p).unwrap()),
        "[[4, 0], [0, 0]]"
    );
}

#[test]
fn explicit_array_derivative_axes() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let a = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![
            c.pow(&x, &c.integer(2)).unwrap(),
            c.mul([x.clone(), y.clone()]).unwrap(),
        ]),
    };
    let b = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![x, y]),
    };
    let source = native::pack(&c, a.clone()).unwrap();
    let dx = c
        .derivative(
            &source,
            &[(native::dense(&c, &b).unwrap()[0].clone(), c.one())],
            true,
        )
        .unwrap();
    assert_eq!(crate::display::to_str(&dx), "[2*x, y]");
    let d = ops::derive(&c, &a, &b, true).unwrap();
    assert_eq!(d.shape, vec![2, 2]);
    assert_eq!(
        crate::display::to_str(&native::pack(&c, d).unwrap()),
        "[[2*x, y], [0, x]]"
    );
    let bad = Array {
        shape: vec![2],
        storage: Storage::Sparse(BTreeMap::new()),
    };
    assert!(ops::derive(&c, &a, &bad, true).is_err());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn sparse_array_large_offsets_are_not_truncated() {
    let c = Context::new();
    let n = i64::MAX as usize;
    let a = Array {
        shape: vec![n],
        storage: Storage::Sparse(BTreeMap::from([(n - 1, c.one())])),
    };
    let b = Array {
        shape: vec![2],
        storage: Storage::Sparse(BTreeMap::from([(1, c.one())])),
    };
    let product = ops::product(&c, &[a, b], true).unwrap();
    let e = native::pack(&c, product).unwrap();
    let roundtrip = native::read(&e).unwrap();
    assert!(matches!(&roundtrip.storage,Storage::Sparse(v) if v.contains_key(&(2*(n-1)+1))));
}

/// An indexed object on an explicit array base (`crate::indexed` reads the
/// array through the element hook `install` registers).
#[test]
fn sparse_array_bases_support_concrete_and_symbolic_indices() {
    use crate::array::{Array, Storage, expr};
    use crate::indexed::{Kind, construct, kind};
    let at = |c: &Context, b: &Expr, indices: &[Expr]| {
        let mut args = vec![b.clone()];
        args.extend_from_slice(indices);
        construct(c, Kind::Indexed, args, vec![]).unwrap()
    };
    let c = Context::new();
    let array = expr::pack(
        &c,
        Array {
            shape: vec![2, 2],
            storage: Storage::Sparse(std::collections::BTreeMap::from([(3, c.integer(7))])),
        },
    )
    .unwrap();
    assert_eq!(
        construct(&c, Kind::Base, vec![array.clone()], vec![]).unwrap(),
        array
    );
    assert_eq!(
        at(&c, &array, &[c.integer(-1), c.integer(-1)]),
        c.integer(7)
    );
    assert_eq!(at(&c, &array, &[c.integer(0), c.integer(0)]), c.integer(0));
    let symbolic = at(&c, &array, &[c.symbol("x"), c.integer(0)]);
    assert_eq!(kind(&symbolic), Some(Kind::Indexed));
    assert_eq!(symbolic.args()[0], array);
    assert!(
        construct(
            &c,
            Kind::Indexed,
            vec![array, c.integer(5), c.integer(0)],
            vec![]
        )
        .is_err()
    );
}
