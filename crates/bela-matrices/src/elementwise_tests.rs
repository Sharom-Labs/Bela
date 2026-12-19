//! `xthreaded` over explicit matrices through the open-head `elementwise`
//! protocol, as `apart` uses it (no polys -> matrices dependency).

use crate::error::Error;
use crate::expr::Context;
use crate::matrix_data::Matrix;

#[test]
fn explicit_threading_preserves_kind_and_visits_implicit_zeros() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(2, 2, vec![c.one(), c.zero(), c.int(2), c.zero()]);
    for sparse in [false, true] {
        let e = if sparse {
            crate::matrix_node::from_matrix_sparse(&c, &m)
        } else {
            crate::matrix_node::from_matrix(&c, &m)
        };
        let mut seen = vec![];
        let result = crate::ext::operations::elementwise(&c, &e, &mut |entry| {
            seen.push(entry.clone());
            Ok(c.add_(vec![entry.clone(), c.one()]))
        })
        .unwrap()
        .unwrap();
        assert_eq!(seen, m.data);
        assert_eq!(
            crate::expressions::class(&result),
            crate::expressions::class(&e)
        );
        assert_eq!(
            crate::matrix_node::to_matrix(&result).unwrap().data,
            vec![c.int(2), c.one(), c.int(3), c.one()]
        );
    }
}

#[test]
fn explicit_threading_stops_on_error_and_ignores_scalars() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(1, 3, vec![c.one(), c.int(2), c.int(3)]);
    let e = crate::matrix_node::from_matrix(&c, &m);
    let mut visits = 0;
    let result = crate::ext::operations::elementwise(&c, &e, &mut |entry| {
        visits += 1;
        if visits == 2 {
            Err(Error::Type("stop".into()))
        } else {
            Ok(entry.clone())
        }
    });
    assert!(matches!(result, Some(Err(Error::Type(m))) if m == "stop"));
    assert_eq!(visits, 2);
    assert!(
        crate::ext::operations::elementwise(&c, &c.one(), &mut |_| {
            panic!("a scalar must not be threaded")
        })
        .is_none()
    );
}
