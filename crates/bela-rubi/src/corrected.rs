//! Rules that differ from their source, each checked by differentiation. Every
//! test loads only the rule and the powers of `x`, so that no other rule can
//! find the answer.
use bela_core::assume::facts;
use bela_core::{Context, Expr};
use bela_language::{Session, Value};

use crate::shared::attach;
use crate::{RULES, Rubi};

/// The rules of the first section, for sums of powers of `x`.
fn with_powers(c: &Context, rule: &str) -> Session {
    let mut rules: Vec<&str> = RULES
        .lines()
        .skip_while(|l| !l.starts_with("(* section 1 "))
        .skip(1)
        .take_while(|l| !l.starts_with("(* section "))
        .collect();
    rules.push(rule);
    let mut session = Session::with_context(c.clone());
    attach(
        &mut session,
        &Rubi::load(c, &rules.join("\n")).unwrap(),
        None,
    );
    session
}

fn rule(parts: &[&str]) -> &'static str {
    let mut found = RULES
        .lines()
        .filter(|l| parts.iter().all(|p| l.contains(p)));
    let rule = found.next().unwrap();
    assert!(found.next().is_none());
    rule
}

/// A rule by its section and number, as in `just/rubi/corrections.toml`.
fn numbered(section: &str, number: usize) -> &'static str {
    let section = format!("/{section} ");
    RULES
        .lines()
        .skip_while(|l| !(l.starts_with("(* section ") && l.contains(&section)))
        .skip(1)
        .filter(|l| l.starts_with("SetDelayed[Int["))
        .nth(number - 1)
        .unwrap()
}

/// The derivative of what one use of the rule makes of the integral of `f`,
/// where the derivative of an integral that is left is its integrand. `None`
/// if the rule doesn't apply. The functions stay as they are in `f`.
fn derivative_of_one_step(c: &Context, rule: &str, f: &Expr, x: &Expr) -> Option<Expr> {
    let mut s = with_powers(c, rule);
    let inert = crate::inert::deactivate_all(c, f, x).unwrap();
    // The guards are evaluated inside of an integral only.
    crate::shared::enter(&mut s, &inert);
    let args = [Value::Expr(inert), Value::Expr(x.clone())];
    let answer = s.apply_definition_sources("Int", &args).unwrap()?;
    let (mut closed, mut left) = (vec![], vec![]);
    assert!(crate::leftover::collect(&mut s, &answer, &c.one(), &mut closed, &mut left).unwrap());
    let closed = crate::trig::activate(c, &c.add(closed).unwrap()).unwrap();
    let mut slope = vec![c.diff1(&closed, x).unwrap()];
    for (integral, factors) in left {
        let factor = crate::trig::activate(c, &c.add(factors).unwrap()).unwrap();
        assert_zero(c, &c.diff1(&factor, x).unwrap(), x);
        let integrand = match integral {
            // `Subst[Int[g, x], x, u]`
            Value::Call(_, args) if args.len() == 3 => {
                let Value::Call(_, inner) = &args[0] else {
                    panic!("not an integral");
                };
                let g = s.native_expression(&inner[0]).unwrap();
                let u = s.native_expression(&args[2]).unwrap();
                let u = crate::trig::activate(c, &u).unwrap();
                let there = c.xreplace1(&g, x, &u);
                c.mul(vec![there, c.diff1(&u, x).unwrap()]).unwrap()
            }
            Value::Call(_, args) => s.native_expression(&args[0]).unwrap(),
            _ => panic!("not an integral"),
        };
        slope.push(c.mul(vec![factor, integrand]).unwrap());
    }
    Some(crate::trig::activate(c, &c.add(slope).unwrap()).unwrap())
}

fn parse(c: &Context, e: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, e).unwrap()
}

fn assert_zero(c: &Context, e: &Expr, x: &Expr) {
    for at in ["7/10", "13/10"] {
        let there = c.xreplace1(e, x, &parse(c, at));
        let square = c.mul_(vec![there.clone(), c.conjugate_(&there)]);
        let square = c.evalf(&square, 15, &Default::default()).unwrap();
        let below = c.sub_(&square, &parse(c, "1.0e-20"));
        assert!(
            facts(&c.re_(&below)).negative() == Some(true),
            "{e} at {at}: {square}"
        );
    }
}

/// 1.2.1.1 #20, also where Rubi's own form has no value or none that is real.
#[test]
fn any_power_of_a_quadratic() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let rule = numbered("1.2.1.1", 20);
    for f in ["(2 + 3*x + 5*x**2)**p", "(2 - 7*x + 3*x**2)**p"] {
        let slope = derivative_of_one_step(&c, rule, &parse(&c, f), &x).unwrap();
        for p in ["-2", "-3", "4/7"] {
            let at = |e: &Expr| c.xreplace1(e, &c.symbol("p"), &parse(&c, p));
            let difference = c.sub(&at(&slope), &at(&parse(&c, f))).unwrap();
            assert_zero(&c, &difference, &x);
        }
    }
    crate::integrator::install();
    let f = parse(&c, "(2 + 3*x + 5*x**2)**p");
    let answer = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
    let there = c.xreplace1(&answer, &c.symbol("p"), &parse(&c, "-11/7"));
    let there = c.xreplace1(&there, &x, &parse(&c, "3/10"));
    let value = c.evalf(&there, 15, &Default::default()).unwrap();
    assert_eq!(facts(&value).real(), Some(true), "{answer}: {value}");
}

/// 4.5.9 #17 and #18, with a free factor of the cosine or sine that isn't 1.
#[test]
fn free_factors_of_powers_of_the_tangent() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    for (inert, f) in [
        (
            "Int[Times[Power[tan[",
            "tan(x)**3*(2 + 5*sec(x) + 7*sec(x)**2)**2",
        ),
        (
            "Int[Times[Power[cot[",
            "cot(x)**3*(2 + 5*csc(x) + 7*csc(x)**2)**2",
        ),
    ] {
        let inside = if inert.contains("tan") { "Cos" } else { "Sin" };
        let factor = format!("FreeFactors[{inside}[Plus[d,Times[e,x]]],x]");
        let text = rule(&[inert, &factor, "Power[f,Plus[m,Times[2,n,p],-1]]"]);
        let mut s = with_powers(&c, &text.replace(&factor, "3"));
        let f = parse(&c, f);
        let u = crate::trig::deactivate(&c, &f, &x).unwrap();
        let int = s.call_value("Int", vec![Value::Expr(u), Value::Expr(x.clone())]);
        let answer = s.evaluate_value(int).unwrap();
        let answer = crate::trig::activate(&c, &s.native_expression(&answer).unwrap()).unwrap();
        let slope = c.diff1(&answer, &x).unwrap();
        assert_zero(&c, &c.sub(&slope, &f).unwrap(), &x);
    }
}

/// 5.3.4 #116, which leaves an integral of the next power of the arccotangent.
#[test]
fn a_logarithm_times_powers_of_the_arccotangent() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let text = rule(&[
        "ArcCot[Times[Optional[Pattern[c,Blank[]]],Pattern[x,Blank[]]]]]],Optional[Pattern[p,Blank[]]]],Log[Plus[Pattern[f,Blank[]],",
        "EqQ[Plus[Times[Power[c,2],Power[f,2]],Power[g,2]],0]",
    ]);
    let mut s = with_powers(&c, text);
    let f = parse(&c, "(2 + 3*acot(5*x))*log(7 + 35*I*x)/(11 + 275*x**2)");
    // Only the rule: the driver prefers its own expansion to an open integral.
    // The guards are evaluated inside of an integral only.
    crate::shared::enter(&mut s, &f);
    let args = [Value::Expr(f.clone()), Value::Expr(x.clone())];
    let answer = s.apply_definition_sources("Int", &args).unwrap().unwrap();
    let (mut closed, mut left) = (vec![], vec![]);
    assert!(crate::leftover::collect(&mut s, &answer, &c.one(), &mut closed, &mut left).unwrap());
    let mut slope = vec![c.diff1(&c.add(closed).unwrap(), &x).unwrap()];
    assert!(!left.is_empty());
    for (integral, factors) in left {
        let Value::Call(_, args) = integral else {
            panic!("not an integral");
        };
        let inside = s.native_expression(&args[0]).unwrap();
        // The rule was used, and it takes the logarithm away.
        assert!(!inside.to_string().contains("log"), "{inside}");
        slope.push(c.mul(vec![c.add(factors).unwrap(), inside]).unwrap());
    }
    slope.push(c.mul(vec![c.integer(-1), f]).unwrap());
    assert_zero(&c, &c.add(slope).unwrap(), &x);
}

/// 4.1.9 #35 and #36, with a free factor that isn't 1. They need `n2 = 2 n`.
#[test]
fn free_factors_of_powers_of_the_cotangent() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    for (number, inside, f, other) in [
        (
            35,
            "Sin",
            "cot(x)**3*(2 + 5*sin(x)**2 + 7*sin(x)**4)",
            "cot(x)**3*(2 + 5*sin(x) + 7*sin(x)**2)",
        ),
        (
            36,
            "Cos",
            "tan(x)**3*(2 + 5*cos(x)**2 + 7*cos(x)**4)",
            "tan(x)**3*(2 + 5*cos(x) + 7*cos(x)**2)",
        ),
    ] {
        let factor = format!("FreeFactors[{inside}[Plus[d,Times[e,x]]],x]");
        let text = numbered("4.1.9", number);
        assert!(text.contains(&factor));
        let text = text.replace(&factor, "3");
        let f = parse(&c, f);
        let slope = derivative_of_one_step(&c, &text, &f, &x).unwrap();
        assert_zero(&c, &c.sub(&slope, &f).unwrap(), &x);
        assert!(derivative_of_one_step(&c, &text, &parse(&c, other), &x).is_none());
    }
}

/// 4.5.1.2 #40, where `a` isn't 1.
#[test]
fn powers_of_the_cosecant_and_one_plus_it() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    for f in [
        "(2 + 2*csc(x))**(1/3)*(-csc(x))**(1/3)",
        "(3 - 3*csc(x))**(1/3)*csc(x)**(1/4)",
    ] {
        let f = parse(&c, f);
        let slope = derivative_of_one_step(&c, numbered("4.5.1.2", 40), &f, &x).unwrap();
        assert_zero(&c, &c.sub(&slope, &f).unwrap(), &x);
    }
}

/// 4.7.1 #6, which had the left side of #5, for the secant.
#[test]
fn powers_of_the_cosecant_and_the_sine() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let rule = numbered("4.7.1", 6);
    let f = parse(&c, "cos(x)*csc(x)**(1/3)*sqrt(sin(x))");
    let slope = derivative_of_one_step(&c, rule, &f, &x).unwrap();
    assert_zero(&c, &c.sub(&slope, &f).unwrap(), &x);
    let secant = parse(&c, "sin(x)*sec(x)**(1/3)*sqrt(cos(x))");
    assert!(derivative_of_one_step(&c, rule, &secant, &x).is_none());
}

/// 4.7.4 #32 and #33 need `m + p = 1` and divide by `n + p + 1`.
#[test]
fn powers_of_the_sine_of_the_double_angle() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    for (number, one, other) in [(32, "cos", "sin"), (33, "sin", "cos")] {
        let rule = numbered("4.7.4", number);
        let double = "sqrt(sin(2*x))";
        let f = parse(&c, &format!("sqrt({one}(x))*({other}(x))**(1/3)*{double}"));
        let slope = derivative_of_one_step(&c, rule, &f, &x).unwrap();
        assert_zero(&c, &c.sub(&slope, &f).unwrap(), &x);
        for f in [
            format!("sqrt({one}(x))*{double}/{other}(x)**(3/2)"),
            format!("sqrt({one}(x))*({other}(x))**(1/3)/sin(2*x)**(3/2)"),
        ] {
            assert!(derivative_of_one_step(&c, rule, &parse(&c, &f), &x).is_none());
        }
    }
}
