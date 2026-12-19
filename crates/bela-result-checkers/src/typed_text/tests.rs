use super::*;
#[test]
fn typed_text_mutation_audit() {
    let c = Context::new();
    let x = c.symbol("x");
    let expr = c.pow(&x, &c.int(2)).unwrap() + c.one();
    let mut rejected = 0;
    for (syntax, good, mutants) in [
        (
            ArithmeticText::Plain,
            "x**2 + 1",
            [
                "x**3 + 1",
                "x**2 - 1",
                "y**2 + 1",
                "(x + 1)**2",
                "x**2 + 1;0",
                "x**2 + 1/0",
                "x**2**1 + 1",
                "x.x**2 + 1",
            ],
        ),
        (
            ArithmeticText::Latex,
            "x^{2} + 1",
            [
                "x^{3} + 1",
                "x^{2} - 1",
                "y^{2} + 1",
                "(x + 1)^{2}",
                "x^{2} + 1%",
                "x^{2} + 1\\relax",
                "x^{2}^{1} + 1",
                "x^{2} + 1}",
            ],
        ),
    ] {
        let proves = |s| {
            matches!(
                check_arithmetic_text(&c, s, syntax, &expr),
                Verdict::ProvenByExactCheck { .. }
            )
        };
        assert!(proves(good));
        for s in mutants {
            assert!(!proves(s), "{s}");
            rejected += 1;
        }
    }
    assert!(matches!(
        check_arithmetic_text(&c, "2/3", ArithmeticText::Plain, &c.rational(2, 3).unwrap()),
        Verdict::ProvenByExactCheck { .. }
    ));
    let sum = &x + c.one();
    for (syntax, expected, mutants) in [
        (
            ArithmeticText::Caret,
            &expr,
            [
                "x^2 + 1",
                "x**2 + 1",
                "x.^2 + 1",
                "x^2 + 1;",
                "x^2 + 2",
                "x^2^1 + 1",
                "x^2--1",
            ],
        ),
        (
            ArithmeticText::Infix,
            &sum,
            [
                "x + 1",
                "x--1",
                "x+-1",
                "x + 1 /* */",
                "x + 2",
                "(x + 1)^1",
                "x + 01",
            ],
        ),
        (
            ArithmeticText::FixedFortran,
            &expr,
            [
                "      x**2 + 1",
                "     1x**2 + 1",
                "x**2 + 1",
                "      x**2 + 1 !",
                "      x**2 + 2",
                "      x^2 + 1",
                "      x**2 + 1\n      + 1",
            ],
        ),
    ] {
        let proves = |s| {
            matches!(
                check_arithmetic_text(&c, s, syntax, expected),
                Verdict::ProvenByExactCheck { .. }
            )
        };
        assert!(proves(mutants[0]));
        for s in &mutants[1..] {
            assert!(!proves(s), "{s}");
            rejected += 1;
        }
    }
    assert_eq!(rejected, 34);
    println!("typed text mutation audit: {rejected}/34 rejected");
}
