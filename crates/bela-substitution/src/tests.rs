use super::*;
use bela_polytools::poly::rational::PolyRationalContext as _;

/// The subsystems, with no rules, so that every integral comes here.
pub(crate) fn context() -> Context {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_integrals::rule_based::register(|_, _, _| None);
        bela_integrals::rule_based::register_extension(|_, _, _| None);
        bela_engine::install_all();
    });
    Context::new()
}

pub(crate) fn parse(c: &Context, s: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, s).unwrap()
}

/// `integrate(f, x)`, whose answers have passed the check, for an `f` with a
/// substitution. Without the check it could come from another method.
pub(crate) fn integrated(c: &Context, f: &str) -> Expr {
    let (f, x) = (parse(c, f), c.symbol("x"));
    assert!(antiderivative(c, &f, &x).is_some(), "no substitution: {f}");
    let found = bela_integrals::integrate(c, &f, std::slice::from_ref(&x)).unwrap();
    let nodes = bela_core::traverse::post_order(std::slice::from_ref(&found));
    assert!(!nodes.iter().any(bela_integrals::is_integral), "{f}");
    found
}

/// The integrand for `u = numerator/y`, `y = radicand**(1/index)`, and
/// `h(u) du`, written with a single root in the denominator.
fn integrand(c: &Context, numerator: &str, radicand: &str, index: i64, h: [&str; 2]) -> String {
    // `du = (index*N'*R - N*R')/(index*R*y) dx`, and `h` is a function of
    // `u**index`, which is rational.
    let x = c.symbol("x");
    let (n, r) = (parse(c, numerator), parse(c, radicand));
    let slope = |e: &Expr| bela_core::diff::diff(e, &x).unwrap();
    let (dn, dr) = (slope(&n), slope(&r));
    let v = format!("(({n})**{index}/({r}))");
    let [p, q] = h.map(|p| p.replace('v', &v));
    format!("({p})*({index}*({dn})*({r}) - ({n})*({dr}))/(({q})*({r})*({r})**(1/{index}))")
}

/// Whatever the parts are, the substitution is found and the answer is right.
#[test]
fn a_function_made_by_a_substitution_is_integrated() {
    let c = context();
    let mut state = 20_261_231u64;
    // From -most to most, without 0.
    let mut random = |most: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let n = (state >> 33) % (2 * most) + 1;
        if n > most {
            most as i64 - n as i64
        } else {
            n as i64
        }
    };
    for index in [2, 3, 4].into_iter().cycle().take(18) {
        let radicand = format!("x**4 + ({})*x + ({})", random(5), random(5));
        let numerator = format!("x + ({})", random(4));
        let h = [format!("{}", random(3)), format!("v + ({})", random(4) * 7)];
        let f = integrand(&c, &numerator, &radicand, index, [&h[0], &h[1]]);
        let f = c.together(&parse(&c, &f)).unwrap().to_string();
        integrated(&c, &f);
    }
}

/// Integrals that aren't elementary, or need another method, go on to it.
#[test]
fn no_substitution_for_one_root() {
    let c = context();
    let x = c.symbol("x");
    for f in [
        "1/sqrt(x**3 + 2*x + 5)",
        "x/sqrt(x**5 - 3)",
        "1/((x + 5)*sqrt(x**4 + 2*x))",
        "(x**4 + 3)**(1/3)",
        "1/(x**5 + 2*x + 1)**(1/4)",
        // Next to one that has a substitution: another sign.
        "(3*x**5 - 2)/(sqrt(x**5 - 1)*(x**5 - x**2 - 1))",
        // No root, two roots, one inside the other, and a function.
        "1/(x**2 + 1)",
        "sqrt(x**3 + 1)*sqrt(x**5 + 1)",
        "sqrt(x + sqrt(x**2 + 1))",
        "sin(x)*sqrt(x**3 + 1)",
        "sqrt(x**3 + y**x)",
    ] {
        assert!(by_one_root(&c, &parse(&c, f), &x).is_none(), "{f}");
    }
}

/// One integrand for each root.
#[test]
fn every_root_has_a_substitution() {
    let c = context();
    for (f, wanted) in [
        (
            "(3*x**5 + 2)/(sqrt(x**5 - 1)*(x**5 - x**2 - 1))",
            "log(x/sqrt(x**5 - 1) - 1) - log(x/sqrt(x**5 - 1) + 1)",
        ),
        // `u` is a constant over a root.
        ("x**2/(x**3 + 1)**(1/3)", "(x**3 + 1)**(2/3)/2"),
        (
            "(x**5 + 4)/(x**2*(x**5 - 1)**(3/4))",
            "4*(x**5 - 1)**(1/4)/x",
        ),
    ] {
        assert_eq!(integrated(&c, f), parse(&c, wanted), "{f}");
    }
    // A factor of the numerator cancels one of the radicand.
    integrated(&c, "(1 - 3*x)/((x + 1)*(x*(1 - x)*(1 - 3*x))**(2/3))");
}

#[test]
fn parameters_and_their_special_values() {
    let c = context();
    let found = integrated(&c, "(3*x**5 + 2)/(sqrt(x**5 - 1)*(x**5 - a*x**2 - 1))");
    assert_eq!(
        found,
        parse(
            &c,
            "Piecewise((sqrt(1/a)*log(x/sqrt(x**5 - 1) - sqrt(1/a)) \
             - sqrt(1/a)*log(x/sqrt(x**5 - 1) + sqrt(1/a)), Ne(a, 0)), \
             (-2*x/sqrt(x**5 - 1), True))"
        )
    );
}

/// A denominator that has no roots in radicals gives a sum over them.
#[test]
fn a_sum_over_roots() {
    let c = context();
    let f = integrand(&c, "x + 1", "x**4 + 3", 2, ["1", "v**3 + v + 7"]);
    assert!(integrated(&c, &f).to_string().contains("RootSum"));
}

/// The value of a definite integral has to come out right or not at all, also
/// where the antiderivative jumps by a constant between the limits.
#[test]
fn definite_integrals_across_a_jump() {
    let c = context();
    let x = c.symbol("x");
    for (f, from, to, wanted, jumps) in [
        (
            "(-2*x - 4)/(sqrt(x**2 - 2)*(2*x**2 + 2*x - 1))",
            "27/20",
            "29/20",
            "-0.259879433468763429 + 0.362476908323709006*I",
            true,
        ),
        (
            "(2*x**2 + 2*x - 1)/((2*x + 1)*sqrt(x**4 - x))",
            "-79/1000",
            "151/1000",
            "-0.626077721528719965 + 0.638360581647975035*I",
            false,
        ),
    ] {
        let [from, to, wanted] = [from, to, wanted].map(|s| parse(&c, s));
        let gap = |value: &Expr| -> f64 {
            let gap = c.add(vec![value.clone(), c.neg(&wanted).unwrap()]).unwrap();
            let gap = c.evalf(&gap, 15, &Default::default()).unwrap();
            let (re, im) = c.as_real_imag(&gap, true, None).unwrap();
            let part = |e: &Expr| e.as_number().unwrap().to_f64();
            part(&re).hypot(part(&im))
        };
        let found = integrated(&c, f);
        let at = |point: &Expr| c.subs(&found, &x, point).unwrap();
        let difference = c.add(vec![at(&to), c.neg(&at(&from)).unwrap()]).unwrap();
        assert_eq!(gap(&difference) > 0.1, jumps, "{found}");
        let limits = c.tuple(&[x.clone(), from, to]).unwrap();
        let value = bela_integrals::integrate(&c, &parse(&c, f), &[limits]).unwrap();
        if !value.to_string().contains("Integral") {
            assert!(gap(&value) < 1e-9, "{f}: {value}");
        }
    }
}
