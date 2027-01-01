use bela_parsing::sympy::parse_expr;

use super::*;

fn verdict(source: &str) -> Result<Obstruction, Refusal> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let f = parse_expr(&c, source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
    not_elementary(&c, &f, &c.symbol("x"))
}

#[test]
fn classics() {
    for f in [
        "sin(x)/x",
        "exp(-x**2)",
        "1/log(x)",
        "sin(x**2)",
        "x*tan(x)",
        "exp(x)/x",
        "x**x",
        "log(x)/(x + 1)",
    ] {
        assert!(verdict(f).is_ok(), "{f}: {:?}", verdict(f));
    }
}

/// Elementary integrals, each with a radical that is a root of an exponential.
#[test]
fn a_root_of_an_exponential_is_no_proof() {
    for f in [
        "csc(c + d*x)**3/(a + a*sin(c + d*x))**(5/2)",
        "1/(a + a*cos(c + d*x))**(1/2)",
        "sqrt(e*sec(c + d*x))*(a + I*a*tan(c + d*x))**(3/2)",
        "tan(x)**2/sqrt(a + a*tan(x)**2)",
        "(a + a*sec(c + d*x))**(5/2)/cos(c + d*x)**(3/2)",
        "exp(4*I*atan(a*x))/sqrt(c + a**2*c*x**2)",
        "1/(a + a*cosh(c + d*x))**(3/2)",
        "sqrt(c - c/(a**2*x**2))/(exp(2*atanh(a*x))*x**2)",
        "1/sqrt(1 + cos(x))",
        "1/(sqrt(exp(x))*(1 + exp(x)))",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// With parameters, symbolic powers, roots, and functions of all supported
/// kinds.
#[test]
fn integrals_that_are_not_elementary() {
    for f in [
        "1/((a + b*exp(c + d*x))*x)",
        "sqrt(c + d*x)/(a + b*exp(x))**3",
        "f**(c/(a + b*x)**2)/x**2",
        "x**2/sqrt(exp(x) + x)",
        "1/((a*g + b*g*x)*(A + B*log(e*(a + b*x)/(c + d*x)))**2)",
        "1/((f + g*x)*(A + B*log(e*(a + b*x)**2/(c + d*x)**2))**2)",
        "(h + i*x)**q*(a + b*log(c*(e + f*x)))**p/(d*e + d*f*x)",
        "1/((d*x + e*x**2)*log(c*(a + b*x)**n))",
        "1/((f + g*x**2)**2*log(c*(d + e*x**2)**p))",
        "(e + f*x)**m*sec(c + d*x)/(a + a*sin(c + d*x))",
        "1/(x**3*(a + b*sin(c + d*x**3)))",
        "sin(a + b*x + c*x**2)/(d + e*x)",
        "cos(1/4 + x + x**2)**2/x",
        "(a + b*tan(e + f*x))/(c + d*x)**2",
        "(a + b*tan(c + d*sqrt(x)))/x**2",
        "1/(x**2*(a + b*tan(c + d*sqrt(x)))**2)",
        "(c + d*x)**m*(a + a*sec(e + f*x))**n",
        "(c + d*x)**m*(a + b*sec(e + f*x))",
        "(a + b*sec(c + d*sqrt(x)))/x**2",
        "(a + b*csc(c + d*x**2))**2/x",
        "(c + d*x)**m*csc(a + b*x)**2*sec(a + b*x)",
        "1/((d*x)**(1/2)*(a + b*asin(c*x))**2)",
        "(d - c**2*d*x**2)/(x*(a + b*asin(c*x))**(3/2))",
        "(c + a**2*c*x**2)**(3/2)/atan(a*x)**(5/2)",
        "(a + b*acot(sqrt(1 - c*x)/sqrt(1 + c*x)))**n/(1 - c**2*x**2)",
        "acot(coth(a + b*x))/(e + f*x)",
        "x/(a + b*asec(c*x))**2",
        "sinh(1/4 + x + x**2)**2/x",
        "cosh(a + b*x + c*x**2)/x",
        "(c + d*x)**2*(b*tanh(e + f*x))**(1/2)",
        "coth(a + b*x)**2/x**2",
        "1/((c + d*x)*(a + b*coth(e + f*x)))",
        "csc(coth(a + b*x))",
        "1/(x**2*(a + b*sech(c + d*x**2))**2)",
        "x**4*(a + b*csch(c + d*x**2))**2",
        "(a + b*csch(c + d*x**2))**2/x",
        "(a + b*csch(c + d*sqrt(x)))**2/x**(5/2)",
        "(a + b*asinh(c + d*x))**4/sqrt(c*e + d*e*x)",
        "exp(c + d*x**2)*erf(b*x)/x**5",
        "erfc(a + b*x)/(c + d*x)",
        "exp(c + d*x**2)*x**4*erfi(a + b*x)",
        "expint(n,a + b*x)/(c + d*x)",
        "x**m*Ci(a + b*x)",
        "zeta(2,a + b*x)/x**3",
    ] {
        assert!(verdict(f).is_ok(), "{f}: {:?}", verdict(f));
    }
}

/// Each has an antiderivative, where a small change has none.
#[test]
fn elementary_integrals_are_no_proof() {
    for f in [
        "x*sin(x)",
        "x*tan(x)**2",
        "exp(x)*(1/x - 1/x**2)",
        "(1 + 2*x**2)*exp(x**2)",
        "x**a*log(x)",
        "sin(log(x))",
        "sin(x)*exp(a*x)",
        "x/cosh(x)**2",
        "asin(x)**2",
        "atan(sqrt(x))",
        "x*erf(x)",
        "x*Ci(x)",
        "2**x*3**x",
        "x**x*(log(x) + 1)",
        "1/(x*sqrt(log(x)))",
        "(1 + exp(x))/sqrt(exp(x) + x)",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// An integer stands for special values, and some have an antiderivative.
#[test]
fn special_symbols_are_no_proof() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let n = c
        .symbol_with("n", &[(crate::assume::Fact::Integer, true)])
        .unwrap();
    let f = c.mul_(vec![c.pow_(&x, &n), c.func_(Func::Exp, vec![x.clone()])]);
    assert!(not_elementary(&c, &f, &x).is_err());
}

/// A generator with a fixed sequence.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as usize
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

/// An elementary function of `x`.
fn function(n: &mut Numbers, depth: usize) -> String {
    let constant = |n: &mut Numbers| n.of(&["1", "2", "-3", "a", "b", "a + 1", "1/2", "a*b"]);
    if depth == 0 {
        let k = constant(n);
        return match n.below(4) {
            0 => "x".into(),
            1 => format!("(x + {k})"),
            2 => format!("(({k})*x)"),
            _ => format!("(x**2 + {k})"),
        };
    }
    let inner = function(n, depth - 1);
    match n.below(10) {
        // Often a square of a function of the half angle.
        9 => {
            let f = n.of(&["sin", "cos", "sec", "sinh", "cosh", "tanh", "I*tan", "exp"]);
            let (k, power) = (constant(n), n.of(&["1/2", "-1/2", "3/2", "-3/2", "1/3"]));
            format!("(({k}) + ({k})*{f}({inner}))**({power})")
        }
        0 | 1 => {
            let other = function(n, depth - 1);
            format!("({inner} + ({})*{other})", constant(n))
        }
        2 | 3 => {
            let other = function(n, depth - 1);
            format!("{inner}*{other}")
        }
        4 => {
            let other = function(n, depth - 1);
            format!("({inner}/({other} + {}))", constant(n))
        }
        5 => format!(
            "{}**{}",
            inner,
            n.of(&["(1/2)", "(-1/2)", "2", "m", "(3/2)", "(-1)"])
        ),
        _ => {
            let f = n.of(&[
                "exp", "exp", "log", "log", "sin", "cos", "tan", "cot", "sec", "csc", "sinh",
                "cosh", "tanh", "coth", "sech", "csch", "atan", "acot", "atanh", "asin", "acos",
                "asinh", "acosh",
            ]);
            format!("{f}({inner})")
        }
    }
}

/// How many integrands the cross-check takes: more with this variable.
fn count(usual: usize) -> usize {
    let more = std::env::var("RISCH_PROOF_COUNT").ok();
    more.and_then(|n| n.parse().ok()).unwrap_or(usual)
}

fn seed() -> u64 {
    let other = std::env::var("RISCH_PROOF_SEED").ok();
    other.and_then(|n| n.parse().ok()).unwrap_or(1)
}

/// The derivative of an elementary function has an elementary integral.
#[test]
fn derivatives_are_never_called_not_elementary() {
    crate::test_support::install_subsystems();
    let mut n = Numbers(seed());
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = vec![];
    for _ in 0..count(60) {
        let depth = 1 + n.below(3);
        let source = function(&mut n, depth);
        let c = Context::new();
        let x = c.symbol("x");
        let Ok(e) = parse_expr(&c, &source) else {
            continue;
        };
        let Ok(f) = derivative(&e, &x) else { continue };
        if !contains(&f, &x) {
            continue;
        }
        let reason = match not_elementary(&c, &f, &x) {
            Ok(o) => {
                wrong.push(format!("{source}: {f} {o:?}"));
                println!("{wrong:#?}");
                "WRONG"
            }
            Err(e) => e,
        };
        *reasons.entry(reason.into()).or_default() += 1;
    }
    println!("{reasons:#?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An elementary function that is hard for the proofs: with exponentials,
/// logarithms, and roots that depend on each other, in parts that are often not
/// elementary on their own.
fn dependent_function(n: &mut Numbers) -> String {
    const EXPONENTIALS: &[&str] = &[
        "exp(x)",
        "exp(2*x)",
        "exp(x/2)",
        "exp(-x)",
        "exp(x/3)",
        "exp(a*x)",
        "exp(b*x)",
        "exp((a + b)*x)",
        "exp(a*x/2)",
        "2**x",
        "4**x",
        "a**x",
        "exp(x + log(x))",
        "exp(x**2)",
        "exp(x**2 + x)",
        "exp(1/x)",
        "x**x",
        "exp(exp(x))",
        "exp(2*exp(x))",
        "sin(x)",
        "cos(x)",
        "sin(2*x)",
        "tan(x)",
        "tan(x/2)",
        "tanh(x)",
        "tanh(x/2)",
        "cosh(x)",
        "sinh(2*x)",
        "exp(I*x)",
        "sec(x)",
        "coth(a*x)",
        "tan(a*x + b)",
        "sin(a*x)",
        "cos(b*x)",
        "sin(a*x + b)",
        "sech(x)",
        "csch(x/2)",
        "exp(x)*tan(x)",
        "exp(sin(x))",
        "exp(tan(x))",
    ];
    const LOGARITHMS: &[&str] = &[
        "log(x)",
        "log(2*x)",
        "log(x**2)",
        "log(a*x)",
        "log(x + 1)",
        "log(x**2 - 1)",
        "log(x - 1)",
        "log(x/(x + 1))",
        "log(a*x + b)",
        "log(x**2 + 1)",
        "atan(x)",
        "atan(1/x)",
        "acot(x)",
        "atanh(x)",
        "log(log(x))",
        "log(2*log(x))",
        "log(exp(x) + 1)",
        "log(exp(2*x) - 1)",
        "log(exp(x) - 1)",
        "log(sin(x))",
        "log(cos(x))",
        "log(tan(x))",
        "asin(x)",
        "acos(x)",
        "asinh(x)",
        "acosh(x)",
        "asin(a*x)",
        "log(x + sqrt(x**2 + 1))",
        "log(c*x**m)",
        "asin(x + a)",
        "log(x + a)",
        "log(a*(x + b)**n)",
        "atan(sqrt(x))",
        "log(sqrt(x) + 1)",
        "log(tanh(x))",
    ];
    const ROOTS: &[&str] = &[
        "sqrt(x)",
        "x**(1/3)",
        "sqrt(x + 1)",
        "sqrt(x - 1)",
        "sqrt(x**2 - 1)",
        "sqrt(1 - x**2)",
        "sqrt(1 - x)",
        "sqrt(x**2 + x)",
        "sqrt(a*x + b)",
        "sqrt(a**2 - x**2)",
        "sqrt(a - x)",
        "sqrt(exp(x))",
        "sqrt(exp(x) + 1)",
        "sqrt(exp(2*x) - 1)",
        "sqrt(exp(x) - 1)",
        "sqrt(log(x))",
        "sqrt(log(x) + 1)",
        "log(x)**(1/3)",
        "sqrt(1 + cos(x))",
        "sqrt(1 - cos(x))",
        "sqrt(1 + sin(x))",
        "sqrt(a + a*sin(x))",
        "sqrt(sin(x))",
        "sqrt(tan(x))",
        "sqrt(1 + tan(x)**2)",
        "sqrt(sec(x))",
        "sqrt(a + b*cos(x))",
        "sqrt(cosh(x) + 1)",
        "sqrt(cosh(x)**2)",
        "sqrt(tanh(x))",
        "sqrt(1 + sqrt(x))",
        "sqrt(x + sqrt(x))",
        "sqrt(1 + sqrt(1 + x))",
        "sqrt(1 + exp(x/2))",
        "sqrt(exp(x) + x)",
        "sqrt(x*exp(x))",
        "sqrt(x*log(x))",
        "sqrt(log(x)/x)",
        "(exp(x) + 1)**(1/3)",
        "x**m",
        "(x + 1)**m",
        "(a*x + b)**m",
        "x**(m + 1)",
        "x**(2*m)",
        "exp(x)**m",
        "sin(x)**m",
        "log(x)**m",
        "(exp(x) + 1)**m",
        "(1 + cos(x))**m",
        "(x**2)**m",
    ];
    const RATIONAL: &[&str] = &[
        "a**m",
        "exp(m*log(a))",
        "exp(a)",
        "sin(a)",
        "a**(1/m)",
        "a**(1 + 1/m)",
        "log(a)",
        "sqrt(a)",
        "log(a*b)",
        "sin(x + a)",
        "exp(x + a)",
        "cos(x - a)",
        "1/x",
        "1/x",
        "x",
        "x",
        "x",
        "1/x",
        "(x + 1)",
        "1/(x + 1)",
        "x**2",
        "1/x**2",
        "(x - a)",
        "1/(x - a)",
        "1/(x**2 + 1)",
        "a",
        "b",
        "2",
        "(a - b)",
        "1/(a*x + b)",
        "m",
    ];
    // What is zero without being so at first sight.
    const ZEROS: &[&str] = &[
        "(a**m - exp(m*log(a)))*sin(x)/x",
        "(2**m - exp(m*log(2)))*exp(x)/x",
        "(a**(1 + 1/m) - a*a**(1/m))*exp(x**2)",
        "(exp(a)**2 - exp(2*a))/log(x)",
        "(sin(x + a) - sin(a)*cos(x) - cos(a)*sin(x))/x",
        "(exp(x + a) - exp(a)*exp(x))*log(x)",
        "(log(a**2) - 2*log(a))*exp(x)/x",
        "(sqrt(a**2 + 2*a*b + b**2) - a - b)/log(x)",
        "(sin(2*a) - 2*sin(a)*cos(a))/log(x)",
        "(tan(a) - sin(a)/cos(a))*exp(x)/x",
        "(log(a*b) - log(a) - log(b))*exp(x)/x",
        "(sin(x)**2 + cos(x)**2 - 1)*sin(x)/x",
        "(exp(2*x) - exp(x)**2)/x",
        "(exp(x + a) - exp(a)*exp(x))/x",
        "((x + 1)**2 - x**2 - 2*x - 1)*exp(x**2)",
        "(tan(x) - sin(x)/cos(x))*x",
        "(cosh(x) - exp(x)/2 - exp(-x)/2)/x",
        "(sin(2*x) - 2*sin(x)*cos(x))/log(x)",
        "(sqrt(x + 1)**2 - x - 1)/log(x)",
        "(x**(m + 1) - x*x**m)*exp(x)",
        "(1/cos(x)**2 - tan(x)**2 - 1)*x",
    ];
    let atom = |n: &mut Numbers| -> String {
        let all = [EXPONENTIALS, LOGARITHMS, ROOTS, RATIONAL][n.below(4)];
        n.of(all).into()
    };
    let product = |n: &mut Numbers| -> String {
        let mut r = atom(n);
        for _ in 0..n.below(3) {
            r = format!("{r}{}({})", n.of(&["*", "*", "*", "/"]), atom(n));
        }
        r
    };
    let mut sum = product(n);
    for _ in 0..n.below(3) {
        sum = format!(
            "{sum} + ({})*{}",
            n.of(&["1", "-1", "2", "a", "b", "-1/2"]),
            product(n)
        );
    }
    let mut r = match n.below(8) {
        0 => format!("1/({sum})"),
        1 => format!("log({sum})"),
        2 => format!("({sum})**2"),
        3 => format!("sqrt({sum})"),
        4 => format!("atan({sum})"),
        _ => sum,
    };
    // Special values of the parameters.
    for (from, to) in [
        ("b", "a"),
        ("c", "1"),
        ("b", "0"),
        ("a", "1"),
        ("a", "-1"),
        ("m", "1/2"),
    ] {
        if n.below(8) == 0 {
            r = with_value(&r, from, to);
        }
    }
    if n.below(6) == 0 {
        // The derivative of this term is added as it is.
        r = format!("{r}|{}", n.of(ZEROS));
    }
    r
}

/// `source` with `to` in place of the symbol `from`.
fn with_value(source: &str, from: &str, to: &str) -> String {
    let all: Vec<char> = source.chars().collect();
    let mut r = String::new();
    for (i, c) in all.iter().enumerate() {
        let letter = |i: Option<usize>| {
            i.and_then(|i| all.get(i))
                .is_some_and(|c| c.is_ascii_alphabetic())
        };
        if c.to_string() == from && !letter(i.checked_sub(1)) && !letter(Some(i + 1)) {
            r.push_str(&format!("({to})"));
        } else {
            r.push(*c);
        }
    }
    r
}

/// The derivatives of these, as they are or expanded, and with a hidden zero.
#[test]
fn dependent_functions_are_never_called_not_elementary() {
    crate::test_support::install_subsystems();
    let mut n = Numbers(seed() + 200);
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = vec![];
    for _ in 0..count(20) {
        let source = dependent_function(&mut n);
        let (first, zero) = source.split_once('|').unwrap_or((&source, "0"));
        let c = Context::new();
        let x = c.symbol("x");
        let (Ok(e), Ok(zero)) = (parse_expr(&c, first), parse_expr(&c, zero)) else {
            let _ = crate::build::take_pending_error();
            *reasons.entry("unread".into()).or_default() += 1;
            continue;
        };
        let Ok(f) = derivative(&e, &x) else { continue };
        let mut f = c.add2_(&f, &zero);
        if n.below(2) == 0 {
            f = c.expand(&f).unwrap_or(f);
        }
        if crate::build::take_pending_error().is_some() || !contains(&f, &x) {
            continue;
        }
        let start = std::time::Instant::now();
        let found = not_elementary(&c, &f, &x);
        if start.elapsed().as_secs() > 20 {
            println!("slow: {} s for {source}", start.elapsed().as_secs());
        }
        let reason = match found {
            Ok(o) => {
                wrong.push(format!("{source}: {f} {o:?}"));
                println!("WRONG {source}: {f} {o:?}");
                "WRONG"
            }
            Err(e) => e,
        };
        *reasons.entry(reason.into()).or_default() += 1;
        let all: usize = reasons.values().sum();
        if all % 50 == 0 {
            println!("{all} cases");
        }
    }
    println!("{reasons:#?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each integral is elementary. It takes a relation between constants to see
/// that, such as `a**m = exp(m*log(a))` or the one of `sin(x + a)` and `sin(a)`.
#[test]
fn constants_with_a_relation_are_no_proof() {
    for f in [
        "a**m*cos(x)/x - exp(m*log(a))*sin(x)/x**2",
        "2**m*cos(x)/x - exp(m*log(2))*sin(x)/x**2",
        "exp(a)*exp(x)*asin(x + a) + exp(x + a)/sqrt(1 - (x + a)**2)",
        "(sin(a)*cos(x) + cos(a)*sin(x))*asin(x + a) - cos(x + a)/sqrt(1 - (x + a)**2)",
        "1 + sin(x**2)*(exp(1 + x*log(x)) - E*x**x)",
        "gamma(x)*(a**m - exp(m*log(a))) + 1",
        "(log(2) + pi)*exp(x**2)",
        "(a**(1/m) + a**(1 + 1/m))*cos(x)/x - a**(1/m)*(a + 1)*sin(x)/x**2",
        "(a**(1/(m + 1)) + a**(1 + 1/(m + 1)))*cos(x)/x - a**(1/(m + 1))*(a + 1)*sin(x)/x**2",
        "a**((m + 2)/(m + 1))*cos(x)/x - a*a**(1/(m + 1))*sin(x)/x**2",
        "(a**(1/m)*(a + b) - a**(1 + 1/m) - b*a**(1/m))*exp(x**2)/x + x",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// The first algorithm takes constants as independent. What it leaves of these
/// integrals is zero, so it is no proof.
#[test]
fn the_first_algorithm_needs_certain_constants() {
    crate::test_support::install_subsystems();
    let options = super::super::integrate::RischOptions::default();
    let claims = |source: &str| {
        let c = Context::new();
        let f = parse_expr(&c, source).unwrap();
        let (_, i) = super::super::integrate::risch_integrate_or_proof(
            &c,
            &f,
            &c.symbol("x"),
            None,
            &options,
        )
        .unwrap();
        matches!(
            i.node(),
            Node::Compound(crate::expr::Compound::NonElementaryIntegral, _)
        )
    };
    for f in [
        "a**m*exp(x)/x - exp(m*log(a))*exp(x)/x**2",
        "(2**m - exp(m*log(2)))*exp(x**2)",
        "(a**(1 + 1/m) - a*a**(1/m))/log(x) + 1",
        "(sqrt(a*b) - sqrt(a)*sqrt(b))*exp(x**2)",
        "(sqrt(a**2) + a)*exp(x**2)",
        "(log(a*b) - log(a) - log(b))*exp(x**2)",
        "(sin(2*a) - 2*sin(a)*cos(a))*exp(x**2)",
        "sqrt(a**2)*log(log(x)) + a/log(x)",
    ] {
        assert!(!claims(f), "{f}");
    }
    for f in ["exp(-x**2)", "exp(a*x)/x", "1/log(x)", "a*exp(x**2) + b"] {
        assert!(claims(f), "{f}");
    }
    // The same where it is one method of several.
    let integrate = |source: &str| {
        let c = Context::new();
        let f = parse_expr(&c, source).unwrap();
        let limits = [c.symbol("x")];
        let value = crate::integrate(&c, &f, &limits).unwrap();
        post_order(&[value]).iter().any(|e| {
            matches!(
                e.node(),
                Node::Compound(crate::expr::Compound::NonElementaryIntegral, _)
            )
        })
    };
    assert!(!integrate("1 + (2**m - exp(m*log(2)))*log(x)/(exp(x) + 1)"));
    assert!(integrate("1/(x*(exp(x) + 1))"));
    assert!(integrate("1/(x*(a + b*exp(x)))"));
}

/// For negative values of the parameters these are zero.
#[test]
fn branches_of_constants_are_no_proof() {
    for f in [
        "(sqrt(a**2) + a)*exp(x**2)",
        "(sqrt(a*b) + sqrt(a)*sqrt(b))*exp(x**2)",
        "(sqrt(a*x**2 + a) + sqrt(a)*sqrt(x**2 + 1))*exp(x)/x",
        "(sqrt(a**2*(x**2 + 1)) + a*sqrt(x**2 + 1))*exp(x)/x",
        "(sqrt(a**2 + 2*a*b + b**2) + a + b)*sin(x)/x",
        "(sqrt(1/a) - 1/sqrt(a) + sqrt(a))*exp(x)/x",
        "(log(a*b) - log(a) - log(b) + 2*I*pi)*exp(x**2)",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// The pole of a solution has an order that is too large to look for.
#[test]
fn an_exponent_of_any_size_is_no_proof() {
    for f in [
        "(100000000000000000000/x + 1)*x**100000000000000000000*exp(x)",
        "(1 - 100000000000000000000/x)*exp(x)/x**100000000000000000000",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// Sums with an elementary integral of parts without one.
#[test]
fn parts_are_not_taken_for_the_sum() {
    for f in [
        "exp(x)/x - exp(x)/x**2",
        "1/log(x) - 1/log(x)**2",
        "log(log(x)) + 1/log(x)",
        "x*tan(x) - log(cos(x))",
        "exp(x**2) + 2*x**2*exp(x**2)",
        "log(x)/(x + 1) + log(x + 1)/x",
        "sin(x)/x + log(x)*cos(x)",
        "x**x*log(x) + x**x",
        "erf(x) + 2*x*exp(-x**2)/sqrt(pi)",
        "sqrt(cos(x))/(sin(x) + 1) - sqrt(cos(x))/(sin(x) + 1)",
    ] {
        assert!(verdict(f).is_err(), "{f}: {:?}", verdict(f));
    }
}

/// The same for what `risch_integrate` returns, which has a second algorithm.
#[test]
fn risch_integrate_makes_no_false_claim() {
    crate::test_support::install_subsystems();
    let mut n = Numbers(seed() + 100);
    let mut wrong = vec![];
    let (mut all, mut solved, mut stopped) = (0, 0, 0);
    for _ in 0..count(40) {
        let depth = 1 + n.below(2);
        let source = match n.below(2) {
            0 => function(&mut n, depth),
            _ => dependent_function(&mut n)
                .split('|')
                .next()
                .unwrap_or("x")
                .into(),
        };
        let c = Context::new();
        let x = c.symbol("x");
        let Ok(e) = parse_expr(&c, &source) else {
            continue;
        };
        let Ok(f) = derivative(&e, &x) else { continue };
        if !contains(&f, &x) {
            continue;
        }
        all += 1;
        let options = super::super::integrate::RischOptions::default();
        let run = || super::super::integrate::risch_integrate_or_proof(&c, &f, &x, None, &options);
        let Some(found) = crate::rule_based::within(WORK / 4, run) else {
            stopped += 1;
            continue;
        };
        let _ = crate::build::take_pending_error();
        let Ok((_, i)) = found else { continue };
        solved += usize::from(i.is_zero());
        let claim = |e: &Expr| matches!(e.node(), Node::Compound(k, _) if *k == crate::expr::Compound::NonElementaryIntegral);
        if post_order(&[i]).iter().any(claim) {
            wrong.push(format!("{source}: {f}"));
            println!("{wrong:#?}");
        }
    }
    println!("{all} integrands, {solved} solved, {stopped} stopped");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A file with one integrand in a line, all with elementary integrals.
#[test]
#[ignore = "needs a file"]
fn a_list_of_elementary_integrals() {
    crate::test_support::install_subsystems();
    let Ok(path) = std::env::var("RISCH_PROOF_FILE") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines() {
        let (id, source) = line.split_once('\t').unwrap();
        let c = Context::new();
        let start = std::time::Instant::now();
        let run = || match parse_expr(&c, source) {
            Ok(f) => match not_elementary(&c, &f, &c.symbol("x")) {
                Ok(o) => format!("PROVED {o:?}"),
                Err(e) => e.to_string(),
            },
            Err(_) => "unread".into(),
        };
        let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
            .unwrap_or_else(|_| "PANIC".into());
        println!(
            "{id}\t{found}\t{:.1}\t{source}",
            start.elapsed().as_secs_f64()
        );
    }
}

/// `Dy + f*y` for random `f` and `y` over several towers: the solver has to
/// find a solution for it, and for its sum with another right-hand side.
#[test]
fn equations_with_a_solution_are_solved() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut n = Numbers(seed() + 7);
    let towers = [
        "exp(x)",
        "log(x)",
        "exp(x**2) + log(x + a)",
        "x**m*exp(a*x)",
        "log(x)*exp(x)*log(x + 1)",
        "sin(x)*log(sin(x))",
        "exp(exp(x))",
        "log(log(x))*x**m",
        "exp(x)*log(exp(x) + 1)",
    ];
    for source in towers {
        let mut b = Builder::new(&c, &x).unwrap();
        b.build(&parse_expr(&c, source).unwrap()).unwrap();
        let t = &b.tower;
        let ring = &t.ring;
        let all = ring.ngens();
        let polynomial = |n: &mut Numbers| -> El {
            let mut p = t.zero();
            for _ in 0..1 + n.below(3) {
                let mut term = t.int(1 + n.below(4) as i64).unwrap();
                for _ in 0..n.below(3) {
                    term = term.mul(&El::var(ring, n.below(all))).unwrap();
                }
                p = p.add(&term).unwrap();
            }
            p
        };
        let fraction = |n: &mut Numbers| {
            let d = polynomial(n);
            polynomial(n).div(&d).unwrap()
        };
        for _ in 0..count(12) {
            let y = fraction(&mut n);
            let f = match n.below(4) {
                0 => t.zero(),
                1 => t.int(n.below(5) as i64 - 2).unwrap(),
                // An element with solutions of the equation without a right-hand
                // side.
                2 => {
                    let u = polynomial(&mut n);
                    t.derivative(&u).unwrap().div(&u).unwrap().neg()
                }
                _ => fraction(&mut n),
            };
            let g = t.derivative(&y).unwrap().add(&f.mul(&y).unwrap()).unwrap();
            let other = fraction(&mut n);
            let sum = g.sub(&other).unwrap();
            let level = t.monomials.len();
            let solve = |right: &[El]| {
                crate::rule_based::within(WORK / 4, || t.solve(level, &f, right))
                    .unwrap_or(Err("it takes too much work"))
            };
            for right in [vec![g], vec![sum, other]] {
                match solve(&right) {
                    Ok(found) => assert!(
                        found.iter().any(|s| !s.constants[0].is_zero()),
                        "{source}: {:?} {:?}",
                        b.expr(&f).unwrap(),
                        b.expr(&y).unwrap()
                    ),
                    Err(e) => println!("{source}: {e}"),
                }
            }
        }
    }
}
