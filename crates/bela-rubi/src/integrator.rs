//! The rules as the first method of `integrate` (`bela_integrals::rule_based`).
use bela_core::hash::ExprMap;
use bela_core::{Context, Expr, Func, Node, interrupt};
use bela_integrals::rule_based::RuleAnswer;

use crate::Rubi;

/// The work one integral may take: evaluation steps, match attempts, and the
/// checkpoints of the algebra underneath. A count, not a time, so the same
/// integral has the same answer on every machine.
const WORK: usize = 600_000;
/// The same with the rules that extend Rubi: many of them only lower an exponent
/// by one, and there is a search for each of these steps.
const EXTENDED: usize = 2_500_000;

/// Register the rules with `integrate`. They are read at the first integral
/// that needs them, and those that extend Rubi at the first one that Rubi has no
/// answer for.
pub fn install() {
    bela_integrals::rule_based::register(antiderivative);
    bela_integrals::rule_based::register_extension(extended_antiderivative);
    bela_integrals::rule_based::register_whole_extension(whole_antiderivative);
}

/// The antiderivative of `f` by the rules, unchecked; `None` when they leave
/// an integral, run out of work, or need an answer that takes too much of it.
fn antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    by_rules(c, f, x, None, false)
}

/// The same with the rules that extend Rubi.
fn extended_antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    by_rules(c, f, x, Some(&Rubi::extension(c)?.ok()?), false)
}

/// The same with one of them for all of `f`.
fn whole_antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    by_rules(c, f, x, Some(&Rubi::extension(c)?.ok()?), true)
}

fn by_rules(
    c: &Context,
    f: &Expr,
    x: &Expr,
    extension: Option<&Rubi>,
    whole: bool,
) -> Option<RuleAnswer> {
    // Share only the compiled deck. Each call gets a new Rubi driver and
    // language session, and the rule assumptions and work scopes are local.
    let rubi = Rubi::shared(c)?.ok()?;
    let (f, x, names) = private_symbols(c, f, x)?;
    let work = extension.map_or(WORK, |_| EXTENDED);
    let ((found, exhausted), mut found_and_assumed) = crate::assumed::recording(|| {
        interrupt::with_work_limit(work, || {
            crate::identity::remembering(|| {
                let rules = || match extension {
                    Some(e) if whole => crate::shared::whole(&rubi, e, c, &f, &x),
                    _ => crate::shared::integrate(&rubi, extension, c, &f, &x),
                };
                let found = crate::signs::with_signs(c, &f, &x, rules);
                let found = found.map(|e| match extension {
                    Some(_) => crate::gathered::gathered(c, &e, &x).unwrap_or(e),
                    None => e,
                });
                found.ok().filter(|_| !crate::identity::undecided())
            })
        })
    });
    found_and_assumed.insert(0, found.filter(|_| !exhausted)?);
    if !names.is_empty() {
        found_and_assumed = bela_core::subs::xreplace(&found_and_assumed, &names).ok()?;
    }
    let primitive = with_complex_angles(c, &found_and_assumed.remove(0))?;
    Some(RuleAnswer {
        primitive,
        nonzero: found_and_assumed,
    })
}

/// `e` with a logarithm for every `atan2(y, x)` with a complex number: the
/// rules mean the angle of a rotation by `(x + I*y)/sqrt(x**2 + y**2)`, for
/// which `atan2` has a value only with real arguments.
fn with_complex_angles(c: &Context, e: &Expr) -> Option<Expr> {
    let i = c.imaginary_unit();
    let mut map: ExprMap<Expr> = ExprMap::default();
    for angle in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        let Node::Func(Func::Atan2, args) = angle.node() else {
            continue;
        };
        let (y, x) = (&args[0], &args[1]);
        if !args.iter().any(|a| bela_core::traverse::has(a, &i)) {
            continue;
        }
        let two = c.integer(2);
        let square = c
            .add(vec![c.pow(x, &two).ok()?, c.pow(y, &two).ok()?])
            .ok()?;
        let above = c
            .add(vec![x.clone(), c.mul(vec![i.clone(), y.clone()]).ok()?])
            .ok()?;
        let root = c
            .pow(&c.expand(&square).ok()?, &c.rational(1, 2).ok()?)
            .ok()?;
        let log = c.func(Func::Log, &[c.div(&above, &root).ok()?]).ok()?;
        map.insert(
            angle.clone(),
            c.mul(vec![c.integer(-1), i.clone(), log]).ok()?,
        );
    }
    if map.is_empty() {
        return Some(e.clone());
    }
    bela_core::subs::xreplace(std::slice::from_ref(e), &map)
        .ok()?
        .pop()
}

/// A symbol named like a word of the rule language (`E`, `D`, `Int`) would be
/// read as that word: replace it by a fresh symbol with the same assumptions.
/// Also returns the way back.
fn private_symbols(c: &Context, f: &Expr, x: &Expr) -> Option<(Expr, Expr, ExprMap<Expr>)> {
    let mut there: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    let mut symbols: Vec<Expr> = c.free_symbols(f).into_iter().collect();
    if !symbols.contains(x) {
        symbols.push(x.clone());
    }
    symbols.sort_by_cached_key(bela_core::order::sort_key);
    for s in symbols {
        let Node::Symbol(symbol) = s.node() else {
            return None;
        };
        let plain =
            symbol.name().chars().enumerate().all(|(i, ch)| {
                ch.is_ascii_lowercase() || i > 0 && (ch.is_ascii_digit() || ch == '_')
            });
        if plain {
            continue;
        }
        let fresh = c.dummy(Some(symbol.name()), symbol.given(), None).ok()?;
        there.insert(s.clone(), fresh.clone());
        back.insert(fresh, s);
    }
    if there.is_empty() {
        return Some((f.clone(), x.clone(), back));
    }
    let mut new = bela_core::subs::xreplace(&[f.clone(), x.clone()], &there).ok()?;
    let x = new.pop()?;
    Some((new.pop()?, x, back))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integration_uses_the_same_rules_on_a_pool_worker() -> bela_core::Result<()> {
        use bela_core::par;

        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let indefinite = |source| {
            (
                bela_parsing::sympy::parse_expr(&c, source).unwrap(),
                x.clone(),
            )
        };
        let period = bela_parsing::sympy::parse_expr(&c, "2*pi").unwrap();
        let finite = (
            bela_parsing::sympy::parse_expr(&c, "1/(2 + I*cos(x))").unwrap(),
            c.tuple(&[x.clone(), c.zero(), period])?,
        );
        let requests = [
            indefinite("sin(x)/(x + 1)"),
            indefinite("cos(x**2)"),
            finite,
        ];
        let integrate = |(f, limit): &(Expr, Expr)| {
            bela_integrals::integrate(&c, f, std::slice::from_ref(limit))
        };
        let previous = par::set_thread_override(Some(2));
        let regions = par::regions_run();
        let actual = par::try_map(
            &requests,
            || false,
            |request| {
                assert!(par::in_worker());
                // Leave considerably less stack than a pool thread normally
                // reserves. Rubi's recursive evaluator must grow it as needed.
                stacker::grow(128 * 1024, || integrate(request).ok())
            },
        );
        par::set_thread_override(previous);
        assert_eq!(par::regions_run() - regions, 1, "no nested region");
        let actual = actual?.expect("the requests must use the pool without scalar replay");
        let expected = requests
            .iter()
            .map(integrate)
            .collect::<bela_core::Result<Vec<_>>>()?;
        assert_eq!(actual, expected);
        assert!(actual.iter().all(|e| !e.to_string().contains("Integral")));

        // The compiled deck still refuses a non-default construction
        // profile. The worker must see the caller's flags, not defaults.
        use bela_core::build::memo::SPARSE_EXPONENTS;
        let sparse = SPARSE_EXPONENTS.replace(true);
        let previous = par::set_thread_override(Some(2));
        let checked = par::try_map(
            &requests,
            || false,
            |(_, x)| {
                assert!(SPARSE_EXPONENTS.get());
                assert!(Rubi::shared(&c).is_none());
                Some(x.clone())
            },
        );
        par::set_thread_override(previous);
        SPARSE_EXPONENTS.set(sparse);
        assert!(checked?.is_some(), "settings must be checked on the pool");
        Ok(())
    }

    /// `integrate` must reach the rules, and only for inputs meant for them.
    #[test]
    fn integrate_uses_the_rules() {
        bela_engine::install_all();
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        // No other method solves this one.
        let f = parse("sqrt(3 + sin(x))");
        assert!(antiderivative(&c, &f, &x).is_some());
        let result = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert!(!result.to_string().contains("Integral"), "{result}");
        // A sum over the roots of the denominator, which is a rule of its own.
        let f = parse("1/(a + b*sin(x)**6)");
        assert!(antiderivative(&c, &f, &x).is_some());
        // Rules that run out of work leave the integral to the other methods,
        // and nothing of the failure behind.
        let f = parse("x*exp(x)*sin(x)");
        let (found, _) = interrupt::with_work_limit(5, || antiderivative(&c, &f, &x));
        assert!(found.is_none());
        let result = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert!(!result.to_string().contains("Integral"), "{result}");
        // Symbols named like words of the rule language stay symbols.
        let f = parse("cos(D*x + Int)");
        let result = antiderivative(&c, &f, &x).unwrap();
        assert_eq!(bela_core::diff::diff(&result.primitive, &x).unwrap(), f);
    }

    /// The declared signs of coefficients choose the rule, those of exponents don't.
    #[test]
    fn declared_signs_give_shorter_answers() {
        use bela_core::assume::Fact;
        bela_engine::install_all();
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let signs: ExprMap<Expr> = [
            ("a", Fact::Positive),
            ("b", Fact::Positive),
            ("n", Fact::Positive),
        ]
        .map(|(name, fact)| {
            (
                c.symbol(name),
                c.symbol_with(name, &[(fact, true)]).unwrap(),
            )
        })
        .into_iter()
        .collect();
        let put = |e: &Expr| {
            let mut e = bela_core::subs::xreplace(std::slice::from_ref(e), &signs).unwrap();
            e.pop().unwrap()
        };
        let found = |f: &Expr| antiderivative(&c, f, &x).unwrap().primitive;
        let f = parse("1/sqrt(a - b*x**2)");
        assert_eq!(
            found(&put(&f)),
            put(&parse("asin(sqrt(b)*x/sqrt(a))/sqrt(b)"))
        );
        assert!(found(&f).to_string().contains("atan"));
        let f = parse("x**(n + 3)*sinh(x)");
        assert_eq!(found(&put(&f)), put(&found(&f)));
    }

    /// An antiderivative by the rules can jump by a multiple of `I*pi` at a pole:
    /// principal values keep to the other methods, and definite integrals take
    /// it only where a quadrature confirms the value.
    #[test]
    fn limits_do_not_trust_the_rules() {
        use bela_integrals::prelude::*;
        bela_engine::install_all();
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let whole = c.tuple(&[x.clone(), parse("-oo"), parse("oo")]).unwrap();
        let integral = c
            .limits_new(
                bela_core::Compound::Integral,
                &parse("x**2/(x**2 - 1)"),
                &[whole],
                1,
            )
            .unwrap();
        assert_eq!(c.integral_principal_value(&integral).unwrap(), parse("oo"));
        // By the rules only, and then the value agrees with a quadrature.
        let limits = c.tuple(&[x.clone(), c.zero(), c.one()]).unwrap();
        let f = parse("sqrt(3 + sin(x))");
        let result = bela_integrals::integrate(&c, &f, &[limits]).unwrap();
        assert!(!result.to_string().contains("Integral"), "{result}");
        let (value, _) = crate::eval::numeric(&c, &result).unwrap();
        assert!(
            (value - 1.85882306226006).abs() < 1e-12,
            "{result} = {value}"
        );
    }

    /// The parameter values that the other methods cover stay covered.
    #[test]
    fn special_parameter_values_are_kept() {
        bela_engine::install_all();
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for f in [
            "1/(a*sin(x) + b*cos(x))",
            "(a + b*x)**n",
            "sin(k*x)*sin(m*x)",
        ] {
            let f = parse(f);
            let result = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
            let text = result.to_string();
            assert!(text.contains("Piecewise"), "{f}: {text}");
            assert_eq!(text.matches("Piecewise").count(), 1, "{f}: {text}");
        }
    }

    /// `f` integrated, as text, and its value at `x = at` with the parameters
    /// `values`.
    fn integrated(f: &str, values: &[(&str, &str)]) -> (String, String) {
        bela_engine::install_all();
        install();
        let c = Context::new();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let x = c.symbol("x");
        let result = bela_integrals::integrate(&c, &parse(f), std::slice::from_ref(&x)).unwrap();
        let mut value = result.clone();
        for (s, v) in values {
            value = c.subs(&value, &parse(s), &parse(v)).unwrap();
        }
        let value = c.evalf(&value, 15, &Default::default()).unwrap();
        (result.to_string(), value.to_string())
    }

    /// The antiderivative of a real function is real where it can be.
    #[test]
    fn real_integrands_have_real_answers() {
        for (f, at) in [
            ("csch(x)", "2"),
            ("csch(x)", "-2"),
            ("1/sqrt(exp(x) + 1)", "1"),
            ("1/sqrt(3*x**2 + 4*x - 5)", "3"),
            ("1/(x*sqrt(x**4 + 1))", "-3"),
            ("1/(x*sqrt(1 - x**2))", "1/2"),
        ] {
            let (text, value) = integrated(f, &[("x", at)]);
            assert!(
                !value.contains('I') && !value.contains("zoo"),
                "{f}: {text} = {value}"
            );
        }
        // For a positive discriminant `atanh` is complex on the whole line.
        let values = [("a", "1/3"), ("b", "4"), ("c", "1/3"), ("x", "3")];
        let (text, value) = integrated("sqrt(a + b*x + c*x**2)", &values);
        assert!(
            !value.contains('I') && !value.contains("zoo"),
            "{text} = {value}"
        );
    }

    /// Where a guard of the rules or a parameter vanishes, the answer has a
    /// case that differentiates to the integrand there.
    #[test]
    fn degenerate_parameters_have_their_own_case() {
        bela_engine::install_all();
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (f, values) in [
            (
                "1/sqrt(a + b*x + c*x**2)",
                [("a", "1"), ("b", "2"), ("c", "1")],
            ),
            (
                "1/sqrt(a + b*x + c*x**2)",
                [("a", "3"), ("b", "2"), ("c", "0")],
            ),
            ("1/sqrt(a**2 - x**2)", [("a", "0"), ("b", "1"), ("c", "1")]),
            ("1/(a + b*sin(x))", [("a", "0"), ("b", "2"), ("c", "1")]),
            ("sqrt(a + b*x)/x**2", [("a", "2"), ("b", "0"), ("c", "1")]),
        ] {
            let f = parse(f);
            let mut result = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
            let mut wanted = f.clone();
            for (s, v) in values {
                // At once would divide by zero in the cases that don't apply.
                result = c.subs(&result, &parse(s), &parse(v)).unwrap();
                wanted = c.subs(&wanted, &parse(s), &parse(v)).unwrap();
            }
            let slope = bela_core::diff::diff(&result, &x).unwrap();
            let gap = c.add(vec![slope, c.neg(&wanted).unwrap()]).unwrap();
            let gap = c.subs(&gap, &x, &parse("7/5")).unwrap();
            let gap = c.evalf(&gap, 15, &Default::default()).unwrap().to_string();
            assert!(
                gap == "0" || gap.contains("e-"),
                "{f} at {values:?}: {result}: {gap}"
            );
        }
    }

    thread_local! {
        /// The looks for an interrupt left until one is found.
        static INTERRUPT_AFTER: std::cell::Cell<Option<usize>> =
            const { std::cell::Cell::new(None) };
    }

    #[derive(Debug)]
    struct Stopped;
    impl std::fmt::Display for Stopped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("stopped by the user")
        }
    }
    impl bela_core::foreign::ForeignException for Stopped {
        fn kind(&self) -> bela_core::foreign::ExceptionKind {
            bela_core::foreign::ExceptionKind::Other
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    /// An interrupt while the rules work ends `integrate` with the host's
    /// error: it is not taken for a rule that failed.
    #[test]
    fn an_interrupt_in_the_rules_ends_the_integral() {
        bela_engine::install_all();
        install();
        interrupt::install(|| match INTERRUPT_AFTER.get() {
            Some(0) => {
                // Once only: whoever swallows it would go on unhindered.
                INTERRUPT_AFTER.set(None);
                Err(bela_core::Error::Foreign(
                    bela_core::foreign::ForeignError::new(Stopped),
                ))
            }
            Some(n) => {
                INTERRUPT_AFTER.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        });
        let c = Context::new();
        let x = c.symbol("x");
        let f = bela_parsing::sympy::parse_expr(&c, "sqrt(a + b*x)*(c + d*x)**n/x").unwrap();
        for after in [0, 1, 3] {
            INTERRUPT_AFTER.set(Some(after));
            let result = bela_integrals::integrate(&c, &f, std::slice::from_ref(&x));
            assert!(
                matches!(result, Err(bela_core::Error::Foreign(_))),
                "after {after}: {result:?}"
            );
            assert_eq!(INTERRUPT_AFTER.get(), None);
        }
        assert!(bela_integrals::integrate(&c, &f, std::slice::from_ref(&x)).is_ok());
    }
}
