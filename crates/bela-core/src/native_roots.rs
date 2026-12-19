//! Native root math shared by direct constructors and held text.
use std::sync::OnceLock;

use crate::assume::{Fact, ask};
use crate::defined_function::DefinedFunction;
use crate::function::{FunctionDef, FunctionHead};
use crate::{Compound, Context, Error, Expr, Func, Integer, Node, Number, Result, Special};

/// The real n-th root for odd n as a definition: x**(1/n) for x >= 0 and
/// -(-x)**(1/n) below. Differentiating it gives the real root's
/// derivative branch by branch (x**(1/n - 1)/n and its mirror), with no
/// unevaluated derivatives of sign or of real and imaginary parts.
fn real_root_definition(c: &Context, x: &Expr, n: &Expr) -> Result<Expr> {
    let exponent = c.div(&c.one(), n)?;
    let upper = c.pow(x, &exponent)?;
    let mirrored = c.mul([c.integer(-1), x.clone()])?;
    let lower = c.mul([c.integer(-1), c.pow(&mirrored, &exponent)?])?;
    let nonnegative = c.relational(Compound::GreaterThan, x, &c.zero())?;
    Ok(c.piecewise(
        vec![(upper, nonnegative), (lower, c.special(Special::True))],
        true,
    ))
}

/// A real-root head: its definition, plus the facts the definition's two
/// branches cannot show one at a time. The real odd root maps the extended
/// reals onto themselves and keeps sign, zero and finiteness.
struct RealRoot(FunctionHead);

impl RealRoot {
    fn definition(&self) -> &DefinedFunction {
        self.0
            .defined_function()
            .expect("a real-root head wraps a defined function")
    }
}

impl FunctionDef for RealRoot {
    fn is_native(&self) -> bool {
        true
    }
    fn defined(&self) -> Option<&DefinedFunction> {
        Some(self.definition())
    }
    fn eval(&self, c: &Context, args: &[Expr]) -> Option<Expr> {
        self.definition().eval(c, args)
    }
    fn fact(&self, args: &[Expr], fact: Fact) -> Option<bool> {
        let shared = matches!(
            fact,
            Fact::ExtendedReal
                | Fact::Real
                | Fact::Finite
                | Fact::Infinite
                | Fact::Zero
                | Fact::Nonzero
                | Fact::Positive
                | Fact::Negative
                | Fact::Nonnegative
                | Fact::Nonpositive
                | Fact::ExtendedNonzero
                | Fact::ExtendedPositive
                | Fact::ExtendedNegative
                | Fact::ExtendedNonnegative
                | Fact::ExtendedNonpositive
        );
        if shared && ask(&args[0], Fact::ExtendedReal) == Some(true) {
            return ask(&args[0], fact);
        }
        self.definition().fact(args, fact)
    }
    fn fdiff(&self, c: &Context, args: &[Expr], i: usize) -> Option<Expr> {
        self.definition().fdiff(c, args, i)
    }
    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        self.definition().evalf(e, prec)
    }
}

/// The engine heads `cube_root(x)` and `real_root(x, n)`: defined
/// functions, kept by name (so derivatives and display stay in terms of
/// the real root) and unfolded by the operations that need their meaning
/// (numerics, code generation, series and limits).
fn root_head(cube: bool) -> &'static FunctionHead {
    static HEADS: OnceLock<[FunctionHead; 2]> = OnceLock::new();
    let head = |name: &str, nargs: usize, build| {
        let definition = FunctionHead::defined(name, nargs, build, None, 0)?;
        FunctionHead::new(name, Some(&[nargs]), &[], Box::new(RealRoot(definition)))
    };
    let heads = HEADS.get_or_init(|| {
        [
            head("cube_root", 1, |c, a| {
                real_root_definition(c, &a[0], &c.integer(3))
            })
            .expect("a one-argument defined function"),
            head("real_root", 2, |c, a| real_root_definition(c, &a[0], &a[1]))
                .expect("a two-argument defined function"),
        ]
    });
    &heads[usize::from(!cube)]
}

/// The real root for odd n, held as `cube_root(x)` (n = 3) or
/// `real_root(x, n)`; exact rational values evaluate (`cube_root(-8)` is
/// -2). A non-real x raises; when realness is unknown the root is defined
/// only where x is real (a one-branch Piecewise, the native form of a
/// domain restriction).
fn real_root(core: &Context, function: &str, x: Expr, n: impl Into<Integer>) -> Result<Expr> {
    let real = ask(&x, Fact::ExtendedReal);
    if real == Some(false) {
        return Err(Error::InvalidArgument(format!(
            "{function}(): {x} is not real; {function} is the real root, use root(x, n) \
             for the principal complex root"
        )));
    }
    let n: Integer = n.into();
    if n.is_one() {
        return Ok(x);
    }
    let body = if n == Integer::from(3i64) {
        core.apply(root_head(true), std::slice::from_ref(&x))?
    } else {
        core.apply(root_head(false), &[x.clone(), core.integer(n)])?
    };
    if real == Some(true) {
        return Ok(body);
    }
    let imaginary = core.func(Func::Im, &[x])?;
    let guard = core.relational(Compound::Equality, &imaginary, &core.zero())?;
    core.func(Func::Piecewise, &[core.expr_cond_pair_new(&body, &guard)?])
}

/// Native constructor variants; the real odd roots do not use the principal
/// power used by the general root.
#[derive(Clone, Copy)]
pub enum NativeRoot {
    Principal,
    Real,
    Cube,
}

impl NativeRoot {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "root" => Self::Principal,
            "real_root" => Self::Real,
            "cube_root" => Self::Cube,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Principal => "root",
            Self::Real => "real_root",
            Self::Cube => "cube_root",
        }
    }

    pub fn arity(self) -> usize {
        match self {
            Self::Cube => 1,
            Self::Principal | Self::Real => 2,
        }
    }

    /// The common direct and explicit-release constructor.
    pub fn evaluate(self, c: &Context, args: &[Expr]) -> Result<Expr> {
        c.check_all(args)?;
        match (self, args) {
            (Self::Principal, [x, n]) => {
                if n.is_zero() {
                    return Err(Error::InvalidArgument("root(): n must be nonzero".into()));
                }
                let exponent = c.div(&c.one(), n)?;
                c.pow(x, &exponent)
            }
            (Self::Real, [x, n]) => match n.as_number() {
                Some(Number::Integer(k)) if !k.is_even() => {
                    real_root(c, self.name(), x.clone(), k.clone())
                }
                _ => Err(Error::InvalidArgument(format!(
                    "real_root(): n must be an odd integer, got {n}; for even n use \
                     root(x, n), the principal root"
                ))),
            },
            (Self::Cube, [x]) => real_root(c, self.name(), x.clone(), 3),
            _ => Err(Error::FunctionArity {
                name: self.name().into(),
                expected: vec![self.arity()],
                got: args.len(),
            }),
        }
    }

    fn held_head(self) -> &'static FunctionHead {
        static HEADS: OnceLock<[FunctionHead; 3]> = OnceLock::new();
        let heads = HEADS.get_or_init(|| {
            [Self::Principal, Self::Real, Self::Cube].map(|root| {
                FunctionHead::new(
                    root.name(),
                    Some(&[root.arity()]),
                    &[],
                    Box::new(HeldRoot(root)),
                )
                .expect("a native root constructor head")
            })
        });
        &heads[self as usize]
    }

    /// Build syntax only. Domain checks and simplification wait for `doit`.
    pub fn hold(self, c: &Context, args: &[Expr]) -> Result<Expr> {
        c.apply_unevaluated(self.held_head(), args)
    }

    /// Recognize the engine's own root heads, not a user function with the
    /// same name. `exact` still checks every argument for symbolic inputs.
    pub fn is_root_application(e: &Expr) -> bool {
        let Node::Apply(head, _) = e.node() else {
            return false;
        };
        match Self::from_name(head.name()) {
            Some(root) if head == root.held_head() => true,
            Some(Self::Cube) => head == root_head(true),
            Some(Self::Real) => head == root_head(false),
            _ => false,
        }
    }
}

struct HeldRoot(NativeRoot);

impl FunctionDef for HeldRoot {
    fn is_native(&self) -> bool {
        true
    }

    fn doit(&self, c: &Context, args: &[Expr]) -> Option<Result<Expr>> {
        Some(self.0.evaluate(c, args))
    }
}
