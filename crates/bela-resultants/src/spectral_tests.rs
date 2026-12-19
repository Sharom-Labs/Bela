use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::JordanContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::RootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_polytools::roots::RootsOpts;

#[test]
fn distinct_cubic_radicals_are_not_merged_by_nonfinite_expansion() {
    bela_polys_factor::install();
    let c = Context::new();
    let y = c.symbol("y");
    let parameter = c
        .symbol_with(
            "c",
            &[
                (crate::assume::Fact::Complex, true),
                (crate::assume::Fact::Finite, true),
            ],
        )
        .unwrap();
    let matrix = crate::matrix_data::Matrix::new(
        3,
        3,
        vec![
            c.one(),
            c.int(2),
            c.r_pow_i(&c.special(crate::Special::E), -1),
            c.int(3),
            y.clone(),
            c.mul_(vec![c.neg_(&c.oo()), parameter, y]),
            c.rational(1, 100).unwrap(),
            c.int(-1),
            c.int(2),
        ],
    );
    let x = c.dummy(Some("lambda"), &[], None).unwrap();
    let polynomial = c.matrix_charpoly_poly(&matrix, &x).unwrap();
    let result = c.roots_raw(&polynomial, RootsOpts::default()).unwrap();
    assert_eq!(result.result.iter().map(|(_, m)| m).sum::<usize>(), 3);
    let expected = c.roots_merge(result);
    assert_eq!(expected.len(), 3);
    let (values, _) = c
        .matrix_eigenvals_tagged(&matrix, false, true, false, RootsOpts::default())
        .unwrap();
    let bela_matrix::Eigenvals::Dict(values) = values else {
        panic!("multiple=False must return a dictionary");
    };
    assert_eq!(values, expected);
    assert!(values.iter().all(|(_, multiplicity)| *multiplicity == 1));
}
