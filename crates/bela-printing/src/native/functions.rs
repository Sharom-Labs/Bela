//! Native function spellings: names and argument order of the native
//! constructors (`bessel_first_kind(x, order=n)`), shared by native `str`
//! and native `repr`. Engine argument order is not source order.
use bela_core::native_names::{Form, function};
use bela_core::{Expr, Func, Node, Special};

fn name(f: Func) -> &'static str {
    function(f).map_or(f.name(), |(native, _)| native)
}

/// One keyword argument of a native call.
pub enum Keyword<'a> {
    Expr(&'a Expr),
    /// The arguments of a parameter tuple, written as a list.
    List(&'a [Expr]),
    Pair(&'a Expr, &'a Expr),
    SplitLists(&'a [Expr], &'a [Expr]),
    Bool(bool),
    Text(&'static str),
}

/// A native call: `name(*positional, **keywords)`.
pub struct Spelling<'a> {
    pub name: &'static str,
    pub positional: Vec<&'a Expr>,
    pub keywords: Vec<(&'static str, Keyword<'a>)>,
}

fn call<'a>(
    name: &'static str,
    positional: Vec<&'a Expr>,
    keywords: Vec<(&'static str, Keyword<'a>)>,
) -> Option<Spelling<'a>> {
    Some(Spelling {
        name,
        positional,
        keywords,
    })
}

/// Whether `e` is NaN, the engine's marker for "undefined at zero" in a
/// native `heaviside(x)` without `at_zero=`.
pub fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// The native call that builds `f(*args)`, if native has one.
pub fn spelling(f: Func, args: &[Expr]) -> Option<Spelling<'_>> {
    use Keyword as K;
    match (f, args) {
        (Func::Log, [x, base]) => call("log", vec![x], vec![("base", K::Expr(base))]),
        (Func::Beta, [a, b]) => call(name(f), vec![a, b], vec![]),
        (Func::Zeta, [s]) => call(name(f), vec![s], vec![]),
        (Func::Zeta, [s, a]) => call(name(f), vec![s], vec![("a", K::Expr(a))]),
        (Func::Sinc, [x]) => call(name(f), vec![x], vec![("normalized", K::Bool(false))]),
        (Func::Heaviside, [x, y]) if is_nan(y) => call(name(f), vec![x], vec![]),
        (Func::Heaviside, [x, y]) => call(name(f), vec![x], vec![("at_zero", K::Expr(y))]),
        (Func::Atan2, [y, x]) => call(name(f), vec![], vec![("x", K::Expr(x)), ("y", K::Expr(y))]),
        (Func::LambertW, [x, b]) if b.is_zero() => call(name(f), vec![x], vec![]),
        (Func::LambertW, [x, b]) => call(name(f), vec![x], vec![("branch", K::Expr(b))]),
        (Func::AssocLegendre, [n, m, x]) => call(
            name(f),
            vec![x],
            vec![
                ("degree", K::Expr(n)),
                ("order", K::Expr(m)),
                ("condon_shortley_phase", K::Bool(true)),
            ],
        ),
        (Func::Lerchphi, [z, s, a]) => {
            call(name(f), vec![z], vec![("s", K::Expr(s)), ("a", K::Expr(a))])
        }
        (Func::Hyper, [upper, lower, z]) => call(
            name(f),
            vec![z],
            vec![
                ("upper", K::List(upper.args())),
                ("lower", K::List(lower.args())),
            ],
        ),
        (Func::Ynm, [n, m, theta, phi]) => call(
            name(f),
            vec![],
            vec![
                ("degree", K::Expr(n)),
                ("order", K::Expr(m)),
                ("polar", K::Expr(theta)),
                ("azimuth", K::Expr(phi)),
            ],
        ),
        (Func::Bernoulli, [n]) => call("bernoulli", vec![n], vec![("convention", K::Text("plus"))]),
        (Func::Bernoulli, [n, x]) => call(
            "bernoulli_polynomial",
            vec![x],
            vec![("degree", K::Expr(n))],
        ),
        (Func::EllipticK | Func::EllipticE, [m]) => {
            call(name(f), vec![], vec![("parameter", K::Expr(m))])
        }
        (Func::EllipticF | Func::EllipticE, [x, m]) => {
            call(name(f), vec![x], vec![("parameter", K::Expr(m))])
        }
        (Func::EllipticPi, [n, m]) => call(
            name(f),
            vec![],
            vec![("characteristic", K::Expr(n)), ("parameter", K::Expr(m))],
        ),
        (Func::EllipticPi, [n, phi, m]) => call(
            name(f),
            vec![phi],
            vec![("characteristic", K::Expr(n)), ("parameter", K::Expr(m))],
        ),
        (Func::JacobiSn | Func::JacobiCn | Func::JacobiDn | Func::JacobiAmplitude, [x, m]) => {
            call(name(f), vec![x], vec![("parameter", K::Expr(m))])
        }
        (Func::Frac | Func::TruncatedFrac, [x]) => {
            let mode = if f == Func::Frac { "floor" } else { "truncate" };
            call(
                "fractional_part",
                vec![x],
                vec![("rounding", K::Text(mode))],
            )
        }
        (Func::RisingFactorial | Func::FallingFactorial, [x, n]) => {
            call(name(f), vec![x, n], vec![])
        }
        (Func::Laguerre, [n, x]) => call(name(f), vec![x], vec![("degree", K::Expr(n))]),
        (Func::AssocLaguerre | Func::Gegenbauer, [n, a, x]) => call(
            name(f),
            vec![x],
            vec![("degree", K::Expr(n)), ("alpha", K::Expr(a))],
        ),
        (Func::Jacobi, [n, a, b, x]) => call(
            name(f),
            vec![x],
            vec![
                ("degree", K::Expr(n)),
                ("alpha", K::Expr(a)),
                ("beta", K::Expr(b)),
            ],
        ),
        (Func::Betainc | Func::BetaincRegularized, [a, b, zero, x]) if zero.is_zero() => call(
            name(f),
            vec![x],
            vec![("alpha", K::Expr(a)), ("beta", K::Expr(b))],
        ),
        (Func::Meijerg, [upper, lower, z]) => {
            use bela_core::Compound::{Tuple, TupleArg};
            let [an, ap] = upper.args() else { return None };
            let [bm, bq] = lower.args() else { return None };
            if ![upper, lower, an, ap, bm, bq]
                .iter()
                .all(|e| matches!(e.node(), Node::Compound(Tuple | TupleArg, _)))
            {
                return None;
            }
            call(
                name(f),
                vec![z],
                vec![
                    ("upper", K::SplitLists(an.args(), ap.args())),
                    ("lower", K::SplitLists(bm.args(), bq.args())),
                ],
            )
        }
        (Func::Appellf1, [a, b1, b2, c, x, y]) => call(
            name(f),
            vec![x, y],
            vec![
                ("upper", K::Expr(a)),
                ("upper_per_variable", K::Pair(b1, b2)),
                ("lower", K::Expr(c)),
            ],
        ),
        (Func::Marcumq, [m, a, b]) => call(
            name(f),
            vec![b],
            vec![("order", K::Expr(m)), ("noncentrality", K::Expr(a))],
        ),
        (Func::Mathieuc | Func::Mathieus, [a, q, x]) => call(
            name(f),
            vec![x],
            vec![("characteristic", K::Expr(a)), ("q", K::Expr(q))],
        ),
        (Func::KroneckerDelta, [i, j]) => call(name(f), vec![i, j], vec![]),
        (Func::LeviCivita | Func::Min | Func::Max, args) => {
            call(name(f), args.iter().collect(), vec![])
        }
        (f, [parameter, x]) if let Some((name, keyword)) = main_argument(f) => {
            call(name, vec![x], vec![(keyword, K::Expr(parameter))])
        }
        (f, [x]) if let Some(name) = unary(f) => call(name, vec![x], vec![]),
        _ => None,
    }
}

/// Native names of one-argument functions.
pub fn unary(f: Func) -> Option<&'static str> {
    use Func::*;
    match f {
        Log => Some("ln"),
        Sin | Cos | Tan | Cot | Sec | Csc | Asin | Acos | Atan | Acot | Asec | Acsc | Sinh
        | Cosh | Tanh | Coth | Sech | Csch | Asinh | Acosh | Atanh | Acoth | Asech | Acsch
        | Exp | Arg | DiracDelta | Gamma | LogGamma | Factorial2 | Airyai | Airybi | Fresnels
        | Fresnelc | LambertW | Erf | Ei | Si | Ci | LogIntegral => Some(name(f)),
        _ => None,
    }
}

/// Native names of functions that are displayed but have no native
/// constructor yet, so `repr` cannot use them; `str` can.
pub fn display_only(f: Func) -> Option<&'static str> {
    use Func::*;
    match f {
        Re | Im => match function(f)? {
            (_, Form::DirectWithDisplay(alias)) => Some(alias),
            _ => None,
        },
        _ => None,
    }
}

/// Functions of `(parameter, x)` in the engine, `name(x, keyword=parameter)`
/// in native.
pub fn main_argument(f: Func) -> Option<(&'static str, &'static str)> {
    match function(f)? {
        (name, Form::Parameter(keyword)) => Some((name, keyword)),
        _ => None,
    }
}
