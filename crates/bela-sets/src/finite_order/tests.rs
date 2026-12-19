use super::*;
use crate::Context;
use crate::number::{Integer, Number};

/// The definition: some pair of numbers has equal values.
fn tie_by_pairs(args: &[Expr]) -> bool {
    let numbers: Vec<&Number> = args.iter().filter_map(Expr::as_number).collect();
    (0..numbers.len()).any(|i| (0..i).any(|j| numbers[i].cmp_value(numbers[j]).is_eq()))
}

#[test]
fn sorted_tie_check_agrees_with_every_pair() {
    // Integers, halves, and floats over a small range of values, so equal
    // values of different kinds (2, 2.0, 4/2 is 2) are common, plus a
    // symbol that takes no part.
    let c = Context::new();
    let x = c.symbol("x");
    let mut seed = 0x9e37_79b9_u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed >> 33
    };
    let mut ties = 0;
    for _ in 0..400 {
        let len = 1 + next() % 7;
        let mut args = vec![];
        for _ in 0..len {
            let v = (next() % 9) as i64 - 4;
            let e = match next() % 4 {
                0 => c.integer(v),
                1 => c.number(Number::rational(Integer::Small(v), Integer::Small(2)).unwrap()),
                2 => c.float(v as f64 / 2.0),
                _ => x.clone(),
            };
            if !args.contains(&e) {
                args.push(e);
            }
        }
        let expected = tie_by_pairs(&args);
        ties += usize::from(expected);
        assert_eq!(has_numeric_tie(&args), expected, "{args:?}");
    }
    assert!(ties > 20 && ties < 380, "{ties}");
}
