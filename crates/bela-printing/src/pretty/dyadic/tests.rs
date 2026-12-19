use super::*;
use crate::Context;

#[test]
fn fractions_keep_their_baseline_and_later_terms_align() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = c.symbol("a");
    let term = |coefficient| DyadicPrettyTerm {
        coefficient,
        left: Pict::atom("n_x"),
        right: Pict::atom("n_y"),
    };
    let picture = dyadic_pretty(&[term(c.neg(&a).unwrap()), term(c.one())], false, |_| {
        Ok::<_, std::convert::Infallible>(Pict::form("a\n-\nb", 1, super::super::binding::DIV))
    })
    .unwrap();
    assert_eq!(picture.baseline, 1);
    assert_eq!(
        picture.joined(),
        "  a                  \n- - n_x|n_y + n_x|n_y\n  b                  "
    );
    let empty = dyadic_pretty::<std::convert::Infallible>(&[], false, |_| unreachable!()).unwrap();
    assert_eq!(empty.joined(), "0");
}
