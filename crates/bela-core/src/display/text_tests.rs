use super::*;
use crate::expr::{Context, Func};

/// `depth` levels of an expression with its argument twice, from `x`.
fn nested(c: &Context, x: &Expr, y: &Expr, depth: usize) -> Expr {
    (0..depth).fold(x.clone(), |e, _| {
        let shifted = c.add_(vec![e.clone(), y.clone()]);
        c.mul_(vec![
            c.func_(Func::Sin, vec![e]),
            c.func_(Func::Cos, vec![shifted]),
        ])
    })
}

#[test]
fn texts_compare_as_written_out() {
    let c = Context::new();
    let names = ["x", "y", "a_10", "a_9"].map(|name| c.symbol(name));
    let mut all = vec![];
    for x in &names {
        for y in &names {
            for depth in [1, 8, 9] {
                let e = nested(&c, x, y, depth);
                all.push(c.neg_(&e));
                all.push(c.add_(vec![e.clone(), x.clone()]));
                all.push(c.pow_(&e, y));
                all.push(e);
            }
        }
    }
    let texts: Vec<_> = all.iter().map(|e| (to_text(e), to_str(e))).collect();
    let kept = texts.iter().filter(|(t, _)| t.as_plain().is_none()).count();
    assert!(kept > texts.len() / 2, "{kept}");
    for (s, plain_s) in &texts {
        for (t, plain_t) in &texts {
            assert_eq!(s.cmp(t), plain_s.cmp(plain_t));
        }
    }
}

#[test]
fn equal_texts_of_different_nodes_compare_without_writing_them_out() {
    let c = Context::new();
    let y = c.symbol("y");
    let dummy = || c.dummy(Some("t"), &[], None).unwrap();
    let [e, f] = [dummy(), dummy()].map(|t| nested(&c, &t, &y, 80));
    assert_ne!(e, f);
    assert_eq!(to_text(&e), to_text(&f));
}

#[test]
fn a_line_and_its_digits() {
    let long = |s: &str| Part::Shared(Arc::new(Text(vec![Part::Plain(s.into())])));
    let plain = |s: &str| Part::Plain(s.into());
    let mut t = Text(vec![
        plain("a"),
        long("b1"),
        long("23"),
        plain("4\nc"),
        long("5"),
    ]);
    t = t.first_line();
    assert_eq!(t.split_digits(), "1234");
    assert_eq!(t, Text(vec![plain("ab")]));
    let mut t = Text(vec![plain("a"), long("b\n7"), plain("8")]).first_line();
    assert_eq!(t.split_digits(), "");
    assert_eq!(t, Text(vec![plain("ab")]));
}

#[test]
fn an_excerpt_is_the_whole_text_unless_it_is_long() {
    let c = Context::new();
    let [x, y] = ["x", "y"].map(|s| c.symbol(s));
    let small = nested(&c, &x, &y, 4);
    assert_eq!(Excerpt(&small).to_string(), to_str(&small));
    let deep = Excerpt(&nested(&c, &x, &y, 80)).to_string();
    assert!(deep.ends_with("...") && deep.len() < 100 * EXCERPT);
}
