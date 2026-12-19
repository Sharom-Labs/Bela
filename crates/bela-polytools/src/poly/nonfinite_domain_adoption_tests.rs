use super::*;

#[test]
fn invalid_numeric_components_and_generators_infer_expression_domain() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut values = [
        Special::Infinity,
        Special::NegativeInfinity,
        Special::ComplexInfinity,
        Special::NaN,
    ]
    .map(|s| c.special(s))
    .to_vec();
    values.push(c.mul_(vec![
        c.special(Special::ImaginaryUnit),
        c.special(Special::Infinity),
    ]));
    for value in values {
        for composite in [None, Some(true), Some(false)] {
            for coefficients in [vec![value.clone()], vec![x.clone(), value.clone()]] {
                let (domain, converted) = c
                    .construct_domain_opt(&coefficients, false, composite)
                    .unwrap();
                assert!(matches!(domain, Dom::EX(_)));
                assert_eq!(
                    converted
                        .iter()
                        .map(|v| coef_to_expr(&c, v))
                        .collect::<Vec<_>>(),
                    coefficients
                );
            }
        }
    }
}
