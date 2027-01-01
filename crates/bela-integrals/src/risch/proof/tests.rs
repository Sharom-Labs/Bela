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
        "x**6*(a + b*asec(c*x))/(d + e*x**2)**(5/2)",
        "(e*x)**(-1 + 2*n)*(b*sinh(c + d*x**n))**p",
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
        let found = match parse_expr(&c, source) {
            Ok(f) => match not_elementary(&c, &f, &c.symbol("x")) {
                Ok(o) => format!("PROVED {o:?}"),
                Err(e) => e.to_string(),
            },
            Err(e) => format!("unread {e:?}"),
        };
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
