use super::*;
use crate::expr::{Compound, Context, Func};

struct Log(Vec<String>);

impl SmtHost for Log {
    fn warn(&mut self, msg: &str) {
        self.0.push(msg.to_string());
    }
}

fn code(exprs: &[Expr], auto_declare: bool) -> (String, Vec<String>) {
    let c = Context::global();
    let opts = SmtOptions {
        auto_assert: true,
        auto_declare,
        settings: SmtlibSettings::new(c),
        symbol_table: SymbolTable::default(),
        prefix: Vec::new(),
        suffix: Vec::new(),
    };
    let mut log = Log(Vec::new());
    let s = smtlib_code(exprs, opts, None, &mut log).unwrap();
    (s, log.0)
}

#[test]
fn prints_relations_and_powers() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let eq = c.relational(Compound::Equality, &x, &y).unwrap();
    let (s, warns) = code(&[eq], false);
    assert_eq!(s, "(assert (= x y))");
    assert_eq!(warns.len(), 2);
    let p = c.pow(&x, &c.integer(3)).unwrap();
    let (s, warns) = code(&[p], true);
    assert_eq!(s, "(declare-const x Real)\n(pow x 3)");
    assert!(warns[1].starts_with("Non-Boolean expression `x**3`"));
}

#[test]
fn prints_numbers() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let r = c.rational(3, -7).unwrap();
    assert_eq!(code(&[r], true).0, "(/ -3 7)");
    assert_eq!(code(&[c.float(5.3)], true).0, "5.3");
    assert_eq!(code(&[c.float(3e-18)], true).0, "(* 3.0 (pow 10 -18))");
    let pi = c.special(crate::expr::Special::Pi);
    assert_eq!(code(&[pi], true).0, "3.14159265358979");
    let e = c.special(crate::expr::Special::E);
    assert_eq!(code(&[e], true).0, "(exp 1)");
}

#[test]
fn infers_boolean_symbols() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let not_y = c.func(Func::Sin, std::slice::from_ref(&y)).unwrap();
    let gt = c
        .relational(Compound::StrictGreaterThan, &not_y, &c.integer(0))
        .unwrap();
    let (s, warns) = code(&[x, gt], true);
    assert_eq!(
        s,
        "(declare-const x Bool)\n(declare-const y Real)\n(assert x)\n(assert (> (sin y) 0))"
    );
    assert_eq!(warns, ["Could not infer type of `y`. Defaulting to float."]);
}

#[test]
fn legal_names() {
    crate::test_support::install_subsystems();
    assert!(is_legal_name("x_1"));
    assert!(!is_legal_name("1x"));
    assert!(!is_legal_name("a-b"));
    assert!(!is_legal_name(""));
}

#[test]
fn formats_floats_as_decimals() {
    crate::test_support::install_subsystems();
    use super::code::decimal_str;
    for (s, d) in [
        ("1.50000000000000e+30", "1.50000000000000E+30"),
        ("3.00000000000000e-18", "3.00000000000000E-18"),
        ("5.30000000000000", "5.30000000000000"),
        ("0.0", "0.0"),
        ("1.00000000000000e-6", "0.00000100000000000000"),
        ("-2.5", "-2.5"),
        ("inf", "Infinity"),
        ("-inf", "-Infinity"),
    ] {
        assert_eq!(decimal_str(s), d);
    }
}
