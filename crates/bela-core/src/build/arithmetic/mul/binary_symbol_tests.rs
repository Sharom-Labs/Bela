use super::*;
use crate::assume::Fact;

#[test]
fn binary_symbol_fast_path_matches_full_flattening() {
    let c = Context::new();
    let mut symbols = vec![c.symbol("x"), c.symbol("y")];
    for fact in Fact::ALL {
        for value in [false, true] {
            if let Ok(symbol) = c.symbol_with("x", &[(fact, value)]) {
                if !symbol.maybe_nc() {
                    symbols.push(symbol);
                }
            }
        }
    }
    for a in &symbols {
        for b in &symbols {
            let args = vec![a.clone(), b.clone()];
            let expected = c.mul_flatten(args.clone(), true);
            assert_eq!(c.mul_(args), expected, "{a:?} * {b:?}");
        }
    }
    assert_eq!(
        c.mul_(vec![symbols[0].clone(), symbols[0].clone()]),
        c.pow_(&symbols[0], &c.int(2))
    );
}
