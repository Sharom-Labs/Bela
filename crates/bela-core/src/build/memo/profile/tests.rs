use super::{Profile, current, enable_test_rule, native, sympy, with};
use crate::Func;
use crate::expr::{Context, Expr};

#[test]
fn scopes_nest_and_restore() {
    assert_eq!(current(), Profile::SymPy);
    {
        let _native = native();
        assert_eq!(current(), Profile::Native);
        {
            let _host = sympy();
            assert_eq!(current(), Profile::SymPy);
            let _again = native();
            assert_eq!(current(), Profile::Native);
        }
        assert_eq!(current(), Profile::Native);
    }
    assert_eq!(current(), Profile::SymPy);
}

#[test]
fn a_panic_inside_a_scope_restores_the_profile() {
    let caught = std::panic::catch_unwind(|| {
        let _native = native();
        panic!("inside the native profile");
    });
    assert!(caught.is_err());
    assert_eq!(current(), Profile::SymPy);
}

#[test]
fn an_error_inside_a_scope_restores_the_profile() {
    fn fails() -> crate::Result<()> {
        let _native = native();
        Err(crate::Error::Type("inside the native profile".into()))?;
        unreachable!()
    }
    assert!(fails().is_err());
    assert_eq!(current(), Profile::SymPy);
}

/// Build `make()` under each profile in turn (`order`), with the test rule
/// enabled at `site`: each build must give its own profile's value, never
/// the other profile's memoized one.
fn isolated<T: PartialEq + std::fmt::Debug>(
    site: &'static str,
    order: [Profile; 3],
    make: impl Fn() -> T,
) {
    let _rule = enable_test_rule(site);
    let built: Vec<(Profile, T)> = order.iter().map(|&p| (p, with(p, &make))).collect();
    let sympy: Vec<&T> = built
        .iter()
        .filter(|(p, _)| *p == Profile::SymPy)
        .map(|(_, v)| v)
        .collect();
    let native: Vec<&T> = built
        .iter()
        .filter(|(p, _)| *p == Profile::Native)
        .map(|(_, v)| v)
        .collect();
    assert!(sympy.windows(2).all(|w| w[0] == w[1]), "{site}: {built:?}");
    assert!(native.windows(2).all(|w| w[0] == w[1]), "{site}: {built:?}");
    assert_ne!(sympy[0], native[0], "{site}: the test rule did not fire");
}

const SYMPY_FIRST: [Profile; 3] = [Profile::SymPy, Profile::Native, Profile::SymPy];
const NATIVE_FIRST: [Profile; 3] = [Profile::Native, Profile::SymPy, Profile::Native];

type MemoSite<'a> = (&'static str, Box<dyn Fn() -> Expr + 'a>);

/// Each construction memo: the site name and an expression that is built
/// through it (from a fresh context, so nothing is memoized yet).
fn sites(c: &Context) -> Vec<MemoSite<'_>> {
    let x = c.symbol("x");
    let y = c.symbol("y");
    vec![
        (
            "assoc",
            Box::new(move || c.add_(vec![x.clone(), y.clone()])),
        ),
        (
            "ctor",
            Box::new(move || c.func_(Func::Sin, vec![c.symbol("x")])),
        ),
        (
            "func",
            Box::new(move || c.func_(Func::Log, vec![c.symbol("x")])),
        ),
        (
            "cos_pi",
            Box::new(move || {
                let arg = c.mul_(vec![c.rational(1, 5).unwrap(), c.pi()]);
                c.func_(Func::Cos, vec![arg])
            }),
        ),
        (
            "root_pow",
            Box::new(move || c.pow_(&c.int(12), &c.rational(1, 3).unwrap())),
        ),
    ]
}

#[test]
fn construction_memos_keep_profiles_apart() {
    for order in [SYMPY_FIRST, NATIVE_FIRST] {
        let c = Context::new();
        for (site, make) in sites(&c) {
            isolated(site, order, make);
        }
    }
}

#[test]
fn value_memos_keep_profiles_apart() {
    for order in [SYMPY_FIRST, NATIVE_FIRST] {
        let c = Context::new();
        let x = c.symbol("x");
        let e = c.func_(Func::Exp, vec![c.mul_(vec![c.imaginary_unit(), x])]);
        isolated("real_imag", order, || c.as_real_imag(&e, true, None));
        let three = c.int(3);
        isolated("is_ge", order, || c.is_ge(&c.pi(), &three));
    }
}
