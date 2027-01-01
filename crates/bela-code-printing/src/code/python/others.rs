//! `MpmathPrinter`, `CmathPrinter`, `SymPyPrinter`, `LambdaPrinter` and
//! `NumExprPrinter`.

use super::super::{Class, CodePrinter, PrintError, R};
use super::{hprint_pow, rel_op};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::Number;
use crate::order::{SortKeys, sympy_args};
use crate::rewrite::Target;

/// The own methods of the printers of this module.
pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> R<String> {
    match class {
        Class::Mpmath => mpmath(p, name, e),
        Class::Cmath => cmath(p, name, e),
        Class::SymPy => match name {
            "Function" => sympy_function(p, e),
            _ => hprint_pow(p, e, "sympy.sqrt"),
        },
        Class::Lambda => lambda(p, name, e),
        Class::NumExpr => numexpr(p, name, e),
        Class::Interval => match name {
            // `"mpi('%s')" % super(PythonCodePrinter, self)._print_Integer(expr)`
            "Integer" | "Rational" | "Half" => Ok(format!("mpi('{}')", p.str_method(name, e)?)),
            // `super(MpmathPrinter, self)._print_Pow(expr, rational=True)`
            _ => {
                p.rational = true;
                p.str_method("Pow", e)
            }
        },
        _ => p.not_supported(e),
    }
}

fn mpmath(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "Float" => {
            let Some(Number::Float(f)) = e.as_number() else {
                return p.not_supported(e);
            };
            let m = f.mpf();
            let args = format!("({}, {}, {}, {})", m.sign, m.man, m.exp, m.bc);
            Ok(format!("{}({args})", p.module_format("mpmath.mpf")))
        }
        "Rational" | "Half" => {
            let (num, den) = match e.as_number() {
                Some(Number::Rational(r)) => (r.numer().to_string(), r.denom().to_string()),
                _ => (crate::display::to_str(e), "1".into()),
            };
            let f = p.module_format("mpmath.mpf");
            Ok(format!("{f}({num})/{f}({den})"))
        }
        "Pow" => hprint_pow(p, e, "mpmath.sqrt"),
        "log2" => {
            let f = p.module_format("mpmath.log");
            Ok(format!("{f}({})/{f}(2)", p.print(&e.args()[0])?))
        }
        "log1p" => {
            let f = p.module_format("mpmath.log1p");
            Ok(format!("{f}({})", p.print(&e.args()[0])?))
        }
        "lowergamma" | "uppergamma" => {
            let a = e.args();
            let f = p.module_format("mpmath.gammainc");
            let (s, x) = (p.print(&a[0])?, p.print(&a[1])?);
            if name == "lowergamma" {
                return Ok(format!("{f}({s}, 0, {x})"));
            }
            let inf = p.module_format("mpmath.inf");
            Ok(format!("{f}({s}, {x}, {inf})"))
        }
        "Integral" => {
            let a = e.args();
            let mut vars = Vec::new();
            let mut limits = Vec::new();
            for l in &a[1..] {
                let l = l.args();
                if l.len() != 3 {
                    return Err(PrintError::NotImplemented(
                        "Only definite integrals are supported".into(),
                    ));
                }
                vars.push(p.print(&l[0])?);
                limits.push(format!("({}, {})", p.print(&l[1])?, p.print(&l[2])?));
            }
            let quad = p.module_format("mpmath.quad");
            Ok(format!(
                "{quad}(lambda {}: {}, {})",
                vars.join(", "),
                p.print(&a[0])?,
                limits.join(", ")
            ))
        }
        _ => p.not_supported(e),
    }
}

/// `MpmathPrinter._print_Derivative_zeta(args, orders)`.
pub(super) fn derivative_zeta(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let obj_args = sympy_args(&e.args()[0]);
    let orders = super::super::base::derivative_orders(e);
    let f = p.module_format("mpmath.zeta");
    Ok(format!(
        "{f}({}, derivative={})",
        p.print(&obj_args[0])?,
        crate::display::to_str(&orders[0])
    ))
}

fn cmath(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "Pow" => hprint_pow(p, e, "cmath.sqrt"),
        "known_func" => cmath_known_func(p, e),
        "known_const" => cmath_known_const(p, e),
        "re" | "im" => {
            let part = if name == "re" { "real" } else { "imag" };
            Ok(format!("({}).{part}", p.print(&e.args()[0])?))
        }
        _ => p.not_supported(e),
    }
}

/// `CmathPrinter._print_known_func`: `cmath.<name>(args)`, as it is.
pub(super) fn cmath_known_func(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = crate::order::class_name(e).to_string();
    if super::tables::is_own_function(Class::Cmath, &name) {
        let args = p.print_args(&sympy_args(e), ", ")?;
        return Ok(format!("cmath.{name}({args})"));
    }
    super::super::base::print_function(p, e)
}

/// `CmathPrinter._print_known_const`: `_kc[class name]`, as it is.
pub(super) fn cmath_known_const(_p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = crate::order::class_name(e);
    super::tables::own_constants(Class::Cmath)
        .into_iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
        .ok_or_else(|| PrintError::Key(name.to_string()))
}

/// `SymPyPrinter._print_Function`: `<module>.<name>(args)`.
fn sympy_function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let (fqn, args) = match e.node() {
        Node::Func(f, _) => (format!("{}.{}", sympy_module(*f)?, f.name()), sympy_args(e)),
        Node::Apply(h, a) => (h.name().to_string(), a.to_vec()),
        _ => (crate::order::class_name(e).to_string(), sympy_args(e)),
    };
    let m = p.module_format(&fqn);
    Ok(format!("{m}({})", p.print_args(&args, ", ")?))
}

fn lambda(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "And" | "Or" => {
            let word = if name == "And" { " and " } else { " or " };
            let mut args = a.to_vec();
            let mut keys = SortKeys;
            crate::order::sort_by_key(&mut args, |x| keys.key(x));
            let parts: Vec<String> = args
                .iter()
                .map(|x| Ok(format!("({})", p.print(x)?)))
                .collect::<R<_>>()?;
            Ok(format!("({})", parts.join(word)))
        }
        "Not" => Ok(format!("(not ({}))", p.print(&a[0])?)),
        "BooleanTrue" => Ok("True".into()),
        "BooleanFalse" => Ok("False".into()),
        "ITE" => Ok(format!(
            "(({}) if ({}) else ({}))",
            p.print(&a[1])?,
            p.print(&a[0])?,
            p.print(&a[2])?
        )),
        "NumberSymbol" => Ok(crate::display::to_str(e)),
        "Pow" => {
            // `frac(x)` prints as `x % 1`, which binds weaker than a call.
            let is_remainder = |e: &Expr| matches!(e.node(), Node::Func(Func::Frac, _));
            let [base, exponent] = a else {
                return p.str_method("Pow", e);
            };
            if !is_remainder(base) && !is_remainder(exponent) {
                return p.str_method("Pow", e);
            }
            let level = crate::display::precedence::POW;
            let c = e.context();
            if exponent == &c.int(-1) {
                return Ok(format!("1/{}", p.parenthesize(base, level)?));
            }
            if [c.rational(1, 2)?, c.rational(-1, 2)?].contains(exponent) {
                return p.str_method("Pow", e);
            }
            Ok(format!(
                "{}**{}",
                p.parenthesize(base, level)?,
                p.parenthesize(exponent, level)?
            ))
        }
        _ => p.not_supported(e),
    }
}

/// `NumExprPrinter._numexpr_functions`.
fn numexpr_function(name: &str) -> Option<&'static str> {
    super::tables::NUMEXPR_FUNCTIONS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
}

fn numexpr(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "ImaginaryUnit" => Ok("1j".into()),
        "Piecewise" => {
            let mut ans = String::new();
            let mut open = 0;
            let mut last_true = false;
            for pair in e.args() {
                let x = p.print(&pair.args()[0])?;
                let c = p.print(&pair.args()[1])?;
                if c == "True" {
                    ans.push_str(&x);
                    last_true = true;
                    break;
                }
                ans.push_str(&format!("where({c}, {x}, "));
                open += 1;
            }
            if !last_true {
                ans.push_str("log(-1)");
            }
            Ok(ans + &")".repeat(open))
        }
        "ITE" => {
            let pw = e.context().rewrite(e, Target::Piecewise)?;
            p.print(&pw)
        }
        _ if super::super::mro::mro(e).contains(&"Application") || name == "Function" => {
            let f = super::super::base::func_name(e);
            match numexpr_function(&f) {
                Some(n) => Ok(format!("{n}({})", p.print_args(&sympy_args(e), ", ")?)),
                None => {
                    if p.hooked()
                        && let Some(s) = p.call_hook(e, super::super::Ask::ImplementedAny)?
                    {
                        return Ok(s);
                    }
                    Err(PrintError::Type(format!(
                        "numexpr does not support function '{f}'"
                    )))
                }
            }
        }
        _ => numexpr_blacklisted(crate::order::class_name(e)),
    }
}

/// `NumExprPrinter.blacklisted`.
pub(super) fn numexpr_blacklisted(name: &str) -> R<String> {
    let class = match name {
        "list" | "tuple" | "dict" => name,
        "Tuple" | "Dict" => name,
        _ => name,
    };
    Err(PrintError::Type(format!(
        "numexpr cannot be used with {class}"
    )))
}

/// The SymPy module that defines a built-in function (`f.__module__`).
fn sympy_module(f: Func) -> R<&'static str> {
    use Func::*;
    Ok(match f {
        JacobiSn | JacobiCn | JacobiDn | JacobiAmplitude | TruncatedFrac => {
            return Err(PrintError::Type(format!(
                "{} has no SymPy constructor",
                f.name()
            )));
        }
        Erf | Erfc | Erfi | Erf2 | Erfinv | Erfcinv | Erf2inv | Ei | Expint | LogIntegral
        | OwensT | OffsetLogIntegral | Si | Ci | Shi | Chi | Fresnels | Fresnelc | Erfs | Eis => {
            "sympy.functions.special.error_functions"
        }
        Lowergamma | Uppergamma => "sympy.functions.special.gamma_functions",
        Betainc | BetaincRegularized => "sympy.functions.special.beta_functions",
        Polylog | Lerchphi | DirichletEta | Stieltjes | RiemannXi => {
            "sympy.functions.special.zeta_functions"
        }
        Hyper | Meijerg | Appellf1 => "sympy.functions.special.hyper",
        Besselj | Bessely | Besseli | Besselk | Hankel1 | Hankel2 | Jn | Yn | Hn1 | Hn2
        | Airyai | Airybi | Airyaiprime | Airybiprime | Marcumq | BesseliTractable
        | BesselkTractable => "sympy.functions.special.bessel",
        EllipticK | EllipticF | EllipticE | EllipticPi => {
            "sympy.functions.special.elliptic_integrals"
        }
        ExpPolar | LambertW => "sympy.functions.elementary.exponential",
        PolarLift | PeriodicArgument | PrincipalBranch => "sympy.functions.elementary.complexes",
        Sinc => "sympy.functions.elementary.trigonometric",
        Sin | Cos | Tan | Cot | Sec | Csc | Asin | Acos | Atan | Acot | Asec | Acsc | Atan2 => {
            "sympy.functions.elementary.trigonometric"
        }
        Sinh | Cosh | Tanh | Coth | Sech | Csch | Asinh | Acosh | Atanh | Acoth | Asech | Acsch => {
            "sympy.functions.elementary.hyperbolic"
        }
        Exp | Log => "sympy.functions.elementary.exponential",
        Abs | Re | Im | Conjugate | Arg | Sign | Adjoint | Transpose => {
            "sympy.functions.elementary.complexes"
        }
        Heaviside | DiracDelta => "sympy.functions.special.delta_functions",
        Min | Max | Rem => "sympy.functions.elementary.miscellaneous",
        Subfactorial => "sympy.functions.combinatorial.factorials",
        Multigamma | Digamma | Trigamma => "sympy.functions.special.gamma_functions",
        Mathieus | Mathieuc | Mathieusprime | Mathieucprime => {
            "sympy.functions.special.mathieu_functions"
        }
        SingularityFunction => "sympy.functions.special.singularity_functions",
        LeviCivita => "sympy.functions.special.tensor_functions",
        Ynm | Znm => "sympy.functions.special.spherical_harmonics",
        Piecewise => "sympy.functions.elementary.piecewise",
        Floor | Ceiling | Frac => "sympy.functions.elementary.integers",
        Mod => "sympy.core.mod",
        Factorial | Factorial2 | Binomial | RisingFactorial | FallingFactorial => {
            "sympy.functions.combinatorial.factorials"
        }
        Catalan | Harmonic | Fibonacci | Lucas | Tribonacci | Bernoulli | Bell | Euler
        | Genocchi | Andre | Partition | Motzkin | Totient | ReducedTotient | Mobius | Primenu
        | Primeomega | Primepi | DivisorSigma | UdivisorSigma | LegendreSymbol | JacobiSymbol
        | KroneckerSymbol => "sympy.functions.combinatorial.numbers",
        KroneckerDelta => "sympy.functions.special.tensor_functions",
        Gamma | LogGamma | Polygamma => "sympy.functions.special.gamma_functions",
        Zeta => "sympy.functions.special.zeta_functions",
        Beta => "sympy.functions.special.beta_functions",
        Jacobi | Gegenbauer | ChebyshevT | ChebyshevU | ChebyshevTRoot | ChebyshevURoot
        | Legendre | AssocLegendre | Hermite | HermiteProb | Laguerre | AssocLaguerre => {
            "sympy.functions.special.polynomials"
        }
        Expm1 | Log1p | Exp2 | Log2 | Fma | Log10 | CSqrt | CCbrt | Hypot | Isnan | Isinf => {
            "sympy.codegen.cfunctions"
        }
        Logaddexp | Logaddexp2 | NpMinimum | NpMaximum => "sympy.codegen.numpy_nodes",
        Cosm1 | Powm1 => "sympy.codegen.scipy_nodes",
        FFunction | F95Function | Isign | Dsign | Cmplx | FKind | Merge => "sympy.codegen.fnodes",
        LaplaceTransform | InverseLaplaceTransform => "sympy.integrals.laplace",
        MellinTransform
        | InverseMellinTransform
        | FourierTransform
        | InverseFourierTransform
        | SineTransform
        | InverseSineTransform
        | CosineTransform
        | InverseCosineTransform
        | HankelTransform
        | InverseHankelTransform => "sympy.integrals.transforms",
    })
}

/// A relational's `rel_op` (re-exported for the NumPy printers).
pub(super) fn relational_op(e: &Expr) -> &'static str {
    match e.node() {
        Node::Compound(k, _) if k.is_relational() => rel_op(e),
        _ => "==",
    }
}

/// Whether `e` is an `ITE` or contains one.
pub(super) fn has_ite(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(Compound::ITE, _)))
}
