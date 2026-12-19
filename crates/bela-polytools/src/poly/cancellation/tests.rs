use super::*;

#[test]
fn cancel_pair_coefficient_preserves_builtin_and_symbolic_one() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for (p, q) in [(c.zero(), x.clone()), (c.integer(2), x.clone())] {
        let ((coefficient, _, _), gens) = c.cancel_pair(&p, &q, &PolyOpts::default()).unwrap();
        assert_eq!(coefficient, CancelCoefficient::Int(1.into()));
        assert_eq!(gens, vec![x.clone()]);
    }
    for (p, q) in [(c.integer(2), c.integer(3)), (c.zero(), c.zero())] {
        let ((coefficient, num, den), gens) = c.cancel_pair(&p, &q, &PolyOpts::default()).unwrap();
        assert_eq!(coefficient, CancelCoefficient::Expr(c.one()));
        assert_eq!((num, den), (p.clone(), q.clone()));
        assert!(gens.is_empty());
        let ((coefficient, _, _), gens) = c
            .cancel_pair(&p, &q, &PolyOpts::with_gens(&[x.clone()]))
            .unwrap();
        assert_eq!(coefficient, CancelCoefficient::Int(1.into()));
        assert_eq!(gens, vec![x.clone()]);
    }
}
