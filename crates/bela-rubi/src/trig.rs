//! Private inert trig atoms on the shared native expression graph.
//! These are not active `Func`s or ordinary undefined functions named `sin`.
use crate::Fail;
use bela_core::{Context, Expr, Func, Node, assume::Fact, function::FunctionHead};
use bela_language::term::Term;

const HEADS: [(&str, &str, Func); 6] = [
    ("sin", "Rubi`sin", Func::Sin),
    ("cos", "Rubi`cos", Func::Cos),
    ("tan", "Rubi`tan", Func::Tan),
    ("cot", "Rubi`cot", Func::Cot),
    ("sec", "Rubi`sec", Func::Sec),
    ("csc", "Rubi`csc", Func::Csc),
];

/// Exact circular-function membership, including Rubi's atom/head distinction.
/// This is not a predicate for expressions merely containing trig functions.
pub(crate) fn trig_q(u: &Expr) -> bool {
    match u.node() {
        Node::Symbol(name) => HEADS
            .iter()
            .any(|(_, _, active)| bela_language::functions::func_of(name.name()) == Some(*active)),
        Node::Func(function, _) => HEADS.iter().any(|(_, _, active)| active == function),
        _ => false,
    }
}

/// InertTrigQ accepts head symbols, not applications. Keep private package
/// identity and the directed sin/csc, cos/sec and tan/cot pairs exact.
pub(crate) fn inert_reciprocal_q(f: &Expr, g: &Expr) -> bool {
    let (Node::Symbol(f), Node::Symbol(g)) = (f.node(), g.node()) else {
        return false;
    };
    matches!(
        (f.name(), g.name()),
        ("Rubi`sin", "Rubi`csc") | ("Rubi`cos", "Rubi`sec") | ("Rubi`tan", "Rubi`cot")
    )
}

pub(crate) fn inert_trig_q(args: &[Expr]) -> bool {
    fn one(f: &Expr) -> bool {
        matches!(f.node(), Node::Symbol(name) if is_inert_head(name.name()))
    }
    fn pair(f: &Expr, g: &Expr) -> bool {
        (f == g && one(f)) || inert_reciprocal_q(f, g) || inert_reciprocal_q(g, f)
    }
    match args {
        [f] => one(f),
        [f, g] => pair(f, g),
        [f, g, h] => pair(f, g) && pair(g, h),
        _ => false,
    }
}

/// Rubi's package-local names must not capture a caller's `Function("sin")`.
/// Apply consistently to head symbols and to symbols used as head values.
pub(crate) fn qualify(mut t: Term) -> Term {
    // The parser has already allocated the tree. Only the six inert names
    // need new strings; keep the original storage for all other terms.
    fn visit(t: &mut Term) {
        match t {
            Term::Sym(name) => {
                if let Some((_, qualified, _)) = HEADS.iter().find(|(plain, _, _)| *plain == name) {
                    *name = (*qualified).into();
                }
            }
            Term::App(head, args) => {
                visit(head);
                for arg in args {
                    visit(arg);
                }
            }
            _ => (),
        }
    }
    visit(&mut t);
    t
}

pub(crate) fn contains_inert(u: &Expr) -> bool {
    matches!(u.node(), Node::Apply(head, _) if is_inert_head(head.name()))
        || u.args().iter().any(contains_inert)
}

pub(crate) fn is_inert_head(name: &str) -> bool {
    HEADS.iter().any(|(_, qualified, _)| *qualified == name)
}

pub(crate) fn inert(c: &Context, name: &str, arg: &Expr) -> Result<Expr, Fail> {
    if !is_inert_head(name) {
        return Err(Fail::Unsupported(format!("inert trig head {name}")));
    }
    if bela_core::assume::ask(arg, Fact::Commutative) != Some(true) {
        return Err(Fail::Unsupported(
            "inert trig requires a commutative scalar argument".into(),
        ));
    }
    let head = FunctionHead::undefined_with_nargs(name, &[(Fact::Commutative, true)], Some(&[1]))
        .map_err(Fail::Engine)?;
    c.apply_unevaluated(&head, std::slice::from_ref(arg))
        .map_err(Fail::Engine)
}

/// MIT Rubi's ActivateTrig: replace exactly six private heads recursively.
/// Do not rewrite ordinary named functions or manufacture branch identities.
pub(crate) fn activate(c: &Context, u: &Expr) -> Result<Expr, Fail> {
    let args = u
        .args()
        .iter()
        .map(|arg| activate(c, arg))
        .collect::<Result<Vec<_>, _>>()?;
    if let Node::Apply(head, _) = u.node()
        && let Some((_, _, active)) = HEADS.iter().find(|(_, name, _)| *name == head.name())
    {
        if args.len() != 1 {
            return Err(Fail::Unsupported("inert trig requires one argument".into()));
        }
        return c.func(*active, &args).map_err(Fail::Engine);
    }
    if args.as_slice() == u.args() {
        Ok(u.clone())
    } else {
        c.rebuild(u.node(), args).map_err(Fail::Engine)
    }
}

/// Rubi's `FunctionOfTrigOfLinearQ`: an algebraic function of active trig or
/// hyperbolic functions whose linear arguments have a common divisor, or a
/// power of a linear function times a power of `a + b*trig(e + f*x)`.
pub(crate) fn same_linear_argument(c: &Context, u: &Expr, x: &Expr) -> Result<bool, Fail> {
    use crate::eval::{free_of, poly_degree};
    fn function(u: &Expr, x: &Expr) -> bool {
        matches!(u.node(), Node::Func(f, args) if crate::trig_field::is_field_function(*f)
            && poly_degree(&args[0], x) == Some(1))
    }
    fn algebraic(u: &Expr, x: &Expr) -> bool {
        if free_of(u, x) || function(u, x) {
            return true;
        }
        match u.node() {
            Node::Add(args) | Node::Mul(args) => args.iter().all(|a| algebraic(a, x)),
            Node::Pow([base, exponent]) => free_of(exponent, x) && algebraic(base, x),
            _ => false,
        }
    }
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let power_of_linear = |f: &Expr| {
        let base = match f.node() {
            Node::Pow([base, exponent]) if free_of(exponent, x) => base,
            _ => f,
        };
        poly_degree(base, x) == Some(1)
    };
    let (powers, rest): (Vec<Expr>, Vec<Expr>) =
        factors.iter().cloned().partition(|f| power_of_linear(f));
    if powers.len() > 1
        || rest.iter().all(|f| free_of(f, x))
        || !rest.iter().all(|f| algebraic(f, x))
    {
        return Ok(false);
    }
    if powers.len() == 1 && rest.iter().filter(|f| !free_of(f, x)).count() != 1 {
        return Ok(false);
    }
    let rest = c.mul(rest).map_err(Fail::Engine)?;
    for hyperbolic in [false, true] {
        if crate::trig_field::common_argument(c, &rest, x, hyperbolic)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Exact representation fallback, not a FunctionOfTrigOfLinearQ predicate:
/// preserve every argument and replace only native circular function heads.
/// Polynomial prefactors and nonlinear arguments need not be pure functions
/// of a common affine trig argument. Keep variable-free coefficients active.
pub(crate) fn deactivate_heads(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if crate::eval::free_of(u, x) {
        return Ok(u.clone());
    }
    let args = u
        .args()
        .iter()
        .map(|arg| deactivate_heads(c, arg, x))
        .collect::<Result<Vec<_>, _>>()?;
    if let Node::Func(f, _) = u.node()
        && let Some((_, name, _)) = HEADS.iter().find(|(_, _, active)| active == f)
    {
        if args.len() != 1 {
            return Err(Fail::Unsupported(
                "circular trig requires one argument".into(),
            ));
        }
        return inert(c, name, &args[0]);
    }
    if args.as_slice() == u.args() {
        Ok(u.clone())
    } else {
        c.rebuild(u.node(), args).map_err(Fail::Engine)
    }
}

/// Inert heads throughout, in the form that the trig rules are stated for.
pub(crate) fn deactivate(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    let inert = crate::inert::deactivate_all(c, u, x)?;
    crate::inert::canonical(c, &inert, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inert_heads_retain_negative_arguments_and_do_not_capture_user_functions() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let negative = c.neg(&x).unwrap();
        let a = inert(&c, "Rubi`sin", &negative).unwrap();
        let b = c.neg(&inert(&c, "Rubi`sin", &x).unwrap()).unwrap();
        assert_ne!(a, b);
        assert_eq!(activate(&c, &a).unwrap(), activate(&c, &b).unwrap());
        assert_eq!(a.args(), &[negative]);
        let user = c
            .apply_unevaluated(&FunctionHead::undefined("sin", &[]).unwrap(), &[x])
            .unwrap();
        assert_eq!(activate(&c, &user).unwrap(), user);
    }

    #[test]
    fn activation_preserves_nested_power_structure_and_all_six_functions() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (_, name, active) in HEADS {
            let inert = inert(&c, name, &x).unwrap();
            let power = c.pow(&inert, &c.rational(1, 3).unwrap()).unwrap();
            let expected = c
                .pow(
                    &c.func(active, std::slice::from_ref(&x)).unwrap(),
                    &c.rational(1, 3).unwrap(),
                )
                .unwrap();
            assert_eq!(activate(&c, &power).unwrap(), expected);
        }
    }

    #[test]
    fn same_affine_argument_deactivation_round_trips_without_boolean_guesses() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let a = c.symbol("a");
        let b = c.symbol("b");
        let arg = c.add(vec![a, c.mul(vec![b, x.clone()]).unwrap()]).unwrap();
        let sin = c.func(Func::Sin, std::slice::from_ref(&arg)).unwrap();
        let cos = c.func(Func::Cos, &[arg]).unwrap();
        let u = c
            .mul(vec![c.pow(&sin, &c.rational(1, 3).unwrap()).unwrap(), cos])
            .unwrap();
        assert!(same_linear_argument(&c, &u, &x).unwrap());
        let inert = deactivate(&c, &u, &x).unwrap();
        assert!(contains_inert(&inert));
        assert_eq!(activate(&c, &inert).unwrap(), u);
        assert!(!same_linear_argument(&c, &inert, &x).unwrap());
        let distinct = c
            .mul(vec![
                sin,
                c.func(Func::Cos, std::slice::from_ref(&x)).unwrap(),
            ])
            .unwrap();
        assert!(!same_linear_argument(&c, &distinct, &x).unwrap());
        let hyperbolic = c.func(Func::Sinh, std::slice::from_ref(&x)).unwrap();
        assert!(same_linear_argument(&c, &hyperbolic, &x).unwrap());
    }

    #[test]
    fn exact_head_conversion_does_not_guess_the_affine_function_predicate() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let nonlinear = c
            .func(Func::Sin, &[c.pow(&x, &c.rational(2, 1).unwrap()).unwrap()])
            .unwrap();
        let weighted = c.mul(vec![x.clone(), nonlinear]).unwrap();
        assert!(!same_linear_argument(&c, &weighted, &x).unwrap());
        let inert = deactivate_heads(&c, &weighted, &x).unwrap();
        assert!(contains_inert(&inert));
        assert_eq!(activate(&c, &inert).unwrap(), weighted);
        let user = c
            .apply_unevaluated(
                &FunctionHead::undefined("sin", &[]).unwrap(),
                std::slice::from_ref(&x),
            )
            .unwrap();
        assert_eq!(deactivate_heads(&c, &user, &x).unwrap(), user);
        let coefficient = c.func(Func::Sin, &[c.symbol("a")]).unwrap();
        assert_eq!(deactivate_heads(&c, &coefficient, &x).unwrap(), coefficient);
    }

    #[test]
    fn exact_trig_membership_preserves_atoms_heads_and_package_identity() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let partners = [5, 4, 3, 2, 1, 0];
        let symbols: Vec<_> = HEADS.iter().map(|(_, name, _)| c.symbol(name)).collect();
        for (i, (_, name, function)) in HEADS.iter().enumerate() {
            let active = c.func(*function, std::slice::from_ref(&x)).unwrap();
            assert!(trig_q(&active));
            let active_name = match function {
                Func::Sin => "Sin",
                Func::Cos => "Cos",
                Func::Tan => "Tan",
                Func::Cot => "Cot",
                Func::Sec => "Sec",
                Func::Csc => "Csc",
                _ => unreachable!(),
            };
            assert!(trig_q(&c.symbol(active_name)));
            assert!(!trig_q(&symbols[i]));
            let inert = super::inert(&c, name, &x).unwrap();
            assert!(!trig_q(&inert));
            assert!(!inert_trig_q(&[inert]));
            assert!(inert_trig_q(&[symbols[i].clone()]));
            for (j, g) in symbols.iter().enumerate() {
                let related = i == j || partners[i] == j;
                assert_eq!(inert_trig_q(&[symbols[i].clone(), g.clone()]), related);
                assert_eq!(
                    inert_reciprocal_q(&symbols[i], g),
                    i < 3 && partners[i] == j
                );
                for (k, h) in symbols.iter().enumerate() {
                    assert_eq!(
                        inert_trig_q(&[symbols[i].clone(), g.clone(), h.clone()]),
                        related && (j == k || partners[j] == k)
                    );
                }
            }
        }
        for name in [
            "sin",
            "Global`sin",
            "Global`Sin",
            "Sinh",
            "Rubi`unknown",
            "x",
        ] {
            let symbol = c.symbol(name);
            assert!(!trig_q(&symbol));
            assert!(!inert_trig_q(std::slice::from_ref(&symbol)));
            assert!(!inert_trig_q(&[symbol.clone(), symbol]));
        }
        assert!(!trig_q(
            &c.func(Func::Sinh, std::slice::from_ref(&x)).unwrap()
        ));
        let sin = c.func(Func::Sin, &[x]).unwrap();
        assert!(!trig_q(&c.add(vec![c.one(), sin]).unwrap()));
        assert!(!inert_trig_q(&[]));
    }

    #[test]
    fn qualification_preserves_the_rubi_package_scope() {
        bela_engine::install_all();
        let term = bela_language::term::parse("List[sin,cos[x],Sin[x],f[sec[x]]]").unwrap();
        assert_eq!(
            qualify(term).to_string(),
            "List[Rubi`sin,Rubi`cos[x],Sin[x],f[Rubi`sec[x]]]"
        );
    }
}
