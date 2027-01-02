//! SymPy's `MCodePrinter` (`mathematica_code`): Wolfram Language code.

use super::settings::{CodeSettings, Known};
use super::{Ask, CodePrinter, Item, R};
use crate::display::precedence::precedence;
use crate::expr::{Expr, Func, Node};
use crate::order::sympy_args;
use crate::rewrite::Target;

/// `mathematica.known_functions`: every entry prints whatever the
/// arguments.
pub const KNOWN: &[(&str, &str)] = &[
    ("exp", "Exp"),
    ("log", "Log"),
    ("sin", "Sin"),
    ("cos", "Cos"),
    ("tan", "Tan"),
    ("cot", "Cot"),
    ("sec", "Sec"),
    ("csc", "Csc"),
    ("asin", "ArcSin"),
    ("acos", "ArcCos"),
    ("atan", "ArcTan"),
    ("acot", "ArcCot"),
    ("asec", "ArcSec"),
    ("acsc", "ArcCsc"),
    ("sinh", "Sinh"),
    ("cosh", "Cosh"),
    ("tanh", "Tanh"),
    ("coth", "Coth"),
    ("sech", "Sech"),
    ("csch", "Csch"),
    ("asinh", "ArcSinh"),
    ("acosh", "ArcCosh"),
    ("atanh", "ArcTanh"),
    ("acoth", "ArcCoth"),
    ("asech", "ArcSech"),
    ("acsch", "ArcCsch"),
    ("sinc", "Sinc"),
    ("conjugate", "Conjugate"),
    ("Max", "Max"),
    ("Min", "Min"),
    ("erf", "Erf"),
    ("erf2", "Erf"),
    ("erfc", "Erfc"),
    ("erfi", "Erfi"),
    ("erfinv", "InverseErf"),
    ("erfcinv", "InverseErfc"),
    ("erf2inv", "InverseErf"),
    ("owens_t", "OwenT"),
    ("expint", "ExpIntegralE"),
    ("Ei", "ExpIntegralEi"),
    ("fresnelc", "FresnelC"),
    ("fresnels", "FresnelS"),
    ("gamma", "Gamma"),
    ("uppergamma", "Gamma"),
    ("polygamma", "PolyGamma"),
    ("loggamma", "LogGamma"),
    ("beta", "Beta"),
    ("Ci", "CosIntegral"),
    ("Si", "SinIntegral"),
    ("Chi", "CoshIntegral"),
    ("Shi", "SinhIntegral"),
    ("li", "LogIntegral"),
    ("factorial", "Factorial"),
    ("factorial2", "Factorial2"),
    ("subfactorial", "Subfactorial"),
    ("catalan", "CatalanNumber"),
    ("harmonic", "HarmonicNumber"),
    ("lucas", "LucasL"),
    ("RisingFactorial", "Pochhammer"),
    ("FallingFactorial", "FactorialPower"),
    ("laguerre", "LaguerreL"),
    ("assoc_laguerre", "LaguerreL"),
    ("hermite", "HermiteH"),
    ("jacobi", "JacobiP"),
    ("gegenbauer", "GegenbauerC"),
    ("chebyshevt", "ChebyshevT"),
    ("chebyshevu", "ChebyshevU"),
    ("legendre", "LegendreP"),
    ("assoc_legendre", "LegendreP"),
    ("mathieuc", "MathieuC"),
    ("mathieus", "MathieuS"),
    ("mathieucprime", "MathieuCPrime"),
    ("mathieusprime", "MathieuSPrime"),
    ("stieltjes", "StieltjesGamma"),
    ("elliptic_e", "EllipticE"),
    ("elliptic_f", "EllipticF"),
    ("elliptic_k", "EllipticK"),
    ("elliptic_pi", "EllipticPi"),
    ("zeta", "Zeta"),
    ("dirichlet_eta", "DirichletEta"),
    ("riemann_xi", "RiemannXi"),
    ("besseli", "BesselI"),
    ("besselj", "BesselJ"),
    ("besselk", "BesselK"),
    ("bessely", "BesselY"),
    ("hankel1", "HankelH1"),
    ("hankel2", "HankelH2"),
    ("airyai", "AiryAi"),
    ("airybi", "AiryBi"),
    ("airyaiprime", "AiryAiPrime"),
    ("airybiprime", "AiryBiPrime"),
    ("polylog", "PolyLog"),
    ("lerchphi", "HurwitzLerchPhi"),
    ("gcd", "GCD"),
    ("lcm", "LCM"),
    ("jn", "SphericalBesselJ"),
    ("yn", "SphericalBesselY"),
    ("hyper", "HypergeometricPFQ"),
    ("meijerg", "MeijerG"),
    ("appellf1", "AppellF1"),
    ("DiracDelta", "DiracDelta"),
    ("Heaviside", "HeavisideTheta"),
    ("KroneckerDelta", "KroneckerDelta"),
    ("sqrt", "Sqrt"),
];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.strict = true;
    s.precision = 15;
    s.known_functions = KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect();
    s.language = "Wolfram Language".into();
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Pow" => {
            let prec = precedence(e);
            Ok(format!(
                "{}^{}",
                p.parenthesize(&a[0], prec)?,
                p.parenthesize(&a[1], prec)?
            ))
        }
        "Mul" => {
            let prec = precedence(e);
            let (cpart, nc) = crate::order::args_cnc(e);
            let c = e.context();
            let commutative = c.mul(cpart)?;
            let mut res = super::base::mul(p, &commutative)?;
            if !nc.is_empty() {
                let parts: Vec<String> = nc
                    .iter()
                    .map(|x| p.parenthesize(x, prec))
                    .collect::<R<_>>()?;
                res.push('*');
                res.push_str(&parts.join("**"));
            }
            Ok(res)
        }
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{l} {} {r}", super::python::rel_op(e)))
        }
        "Zero" => Ok("0".into()),
        "One" => Ok("1".into()),
        "NegativeOne" => Ok("-1".into()),
        "Half" => Ok("1/2".into()),
        "ImaginaryUnit" => Ok("I".into()),
        "Infinity" => Ok("Infinity".into()),
        "NegativeInfinity" => Ok("-Infinity".into()),
        "ComplexInfinity" => Ok("ComplexInfinity".into()),
        "NaN" => Ok("Indeterminate".into()),
        "Exp1" => Ok("E".into()),
        "Pi" => Ok("Pi".into()),
        "GoldenRatio" => Ok("GoldenRatio".into()),
        "EulerGamma" => Ok("EulerGamma".into()),
        "Catalan" => Ok("Catalan".into()),
        "TribonacciConstant" => {
            let expanded = e.context().expand_func(e, true)?;
            p.parenthesize(&expanded, precedence(e))
        }
        "Tuple" => {
            let items: Vec<Item> = a.iter().cloned().map(Item::Expr).collect();
            list(p, &items)
        }
        "ImmutableDenseMatrix" => {
            let rows = super::python::tolist(e)?;
            p.nested_doprint(&rows)
        }
        // `_print_ImmutableSparseMatrix`: `SparseArray[{{i, j} -> v, ...},
        // {rows, cols}]` (one-based).
        "ImmutableSparseMatrix" => {
            let m = crate::matrix_node::to_matrix(e)?;
            let c = e.context();
            let mut rules = vec![];
            for i in 0..m.rows {
                for j in 0..m.cols {
                    let v = m.get(i, j);
                    if matches!(v.as_number(), Some(crate::Number::Integer(n)) if n.is_zero()) {
                        continue;
                    }
                    let pos = Item::PyTuple(vec![
                        Item::Expr(c.int(i as i64 + 1)),
                        Item::Expr(c.int(j as i64 + 1)),
                    ]);
                    rules.push(format!("{} -> {}", p.nested_doprint(&pos)?, p.print(v)?));
                }
            }
            let dims = Item::PyTuple(vec![
                Item::Expr(c.int(m.rows as i64)),
                Item::Expr(c.int(m.cols as i64)),
            ]);
            Ok(format!(
                "SparseArray[{{{}}}, {}]",
                rules.join(", "),
                p.nested_doprint(&dims)?
            ))
        }
        "ImmutableDenseNDimArray" => match super::python::array_parts(e) {
            Some((flat, shape)) => p.nested_doprint(&super::python::array_tolist(&flat, &shape)),
            None => p.not_supported(e),
        },
        "ImmutableSparseNDimArray" => sparse_array(p, e),
        "Function" | "MinMaxBase" => function(p, e),
        "LambertW" => {
            if a.len() == 1 {
                return Ok(format!("ProductLog[{}]", p.print(&a[0])?));
            }
            Ok(format!(
                "ProductLog[{}, {}]",
                p.print(&a[1])?,
                p.print(&a[0])?
            ))
        }
        "atan2" => Ok(format!("ArcTan[{}, {}]", p.print(&a[1])?, p.print(&a[0])?)),
        "Integral" => {
            let limits = &a[1..];
            let args: Vec<Item> = if limits.len() == 1 && limits[0].args().len() == 1 {
                vec![
                    Item::Expr(a[0].clone()),
                    Item::Expr(limits[0].args()[0].clone()),
                ]
            } else {
                a.iter().cloned().map(Item::Expr).collect()
            };
            let parts: Vec<String> = args.iter().map(|x| p.nested_doprint(x)).collect::<R<_>>()?;
            Ok(format!("Hold[Integrate[{}]]", parts.join(", ")))
        }
        "Sum" => {
            let parts: Vec<String> = a
                .iter()
                .map(|x| p.nested_doprint(&Item::Expr(x.clone())))
                .collect::<R<_>>()?;
            Ok(format!("Hold[Sum[{}]]", parts.join(", ")))
        }
        "Derivative" => {
            let mut items = vec![Item::Expr(a[0].clone())];
            for vc in &a[1..] {
                let (v, n) = (&vc.args()[0], &vc.args()[1]);
                items.push(if n.is_one() {
                    Item::Expr(v.clone())
                } else {
                    Item::Expr(vc.clone())
                });
            }
            let parts: Vec<String> = items
                .iter()
                .map(|x| p.nested_doprint(x))
                .collect::<R<_>>()?;
            Ok(format!("Hold[D[{}]]", parts.join(", ")))
        }
        _ => p.not_supported(e),
    }
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("list" | "tuple", Item::PyList(v) | Item::PyTuple(v) | Item::List(v)) => Some(list(p, v)),
        _ => None,
    }
}

/// `_print_ImmutableSparseNDimArray`: `SparseArray[{{i, j} -> v, ...},
/// {d1, d2}]`, with 1-based positions in the order of the flat keys.
fn sparse_array(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let shape: Option<Vec<i64>> = a.get(1).map(|s| {
        s.args()
            .iter()
            .filter_map(|d| match d.as_number() {
                Some(crate::number::Number::Integer(i)) => i.to_i64(),
                _ => None,
            })
            .collect()
    });
    let (Some(shape), Some(dict)) = (shape, a.first()) else {
        return p.not_supported(e);
    };
    let c = e.context();
    let mut entries: Vec<(i64, Expr)> = Vec::new();
    for kv in dict.args() {
        let kv = kv.args();
        let Some(crate::number::Number::Integer(k)) = kv[0].as_number() else {
            return p.not_supported(e);
        };
        entries.push((k.to_i64().unwrap_or(0), kv[1].clone()));
    }
    entries.sort_by_key(|(k, _)| *k);
    let mut rules = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        // `_get_tuple_index(key)`, then Mathematica's 1-based indexing.
        let mut rest = key;
        let mut index = vec![0; shape.len()];
        for (i, &d) in shape.iter().enumerate().rev() {
            index[i] = rest % d.max(1) + 1;
            rest /= d.max(1);
        }
        let pos = Item::PyTuple(index.into_iter().map(|i| Item::Expr(c.int(i))).collect());
        rules.push(format!(
            "{} -> {}",
            p.nested_doprint(&pos)?,
            p.nested_doprint(&Item::Expr(value))?
        ));
    }
    let dims = Item::PyTuple(shape.into_iter().map(|d| Item::Expr(c.int(d))).collect());
    Ok(format!(
        "SparseArray[{{{}}}, {}]",
        rules.join(", "),
        p.nested_doprint(&dims)?
    ))
}

/// `_print_list`: `{a, b}`, each element through `doprint`.
fn list(p: &mut CodePrinter, items: &[Item]) -> R<String> {
    let parts: Vec<String> = items
        .iter()
        .map(|x| p.nested_doprint(x))
        .collect::<R<_>>()?;
    Ok(format!("{{{}}}", parts.join(", ")))
}

/// `_print_Function`: `Name[args]`, the known name if a condition
/// holds, else a rewrite, else the function's own name.
fn function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = super::base::func_name(e);
    let args = sympy_args(e);
    match p.s.known(&name).cloned() {
        Some(Known::Name(f)) => {
            return named_function(p, e, &args, &f);
        }
        Some(Known::Conditional) => {
            if let Some(f) = p.call_hook(e, Ask::Choose(&name))? {
                return named_function(p, e, &args, &f);
            }
        }
        None => {
            if let Some((target, required)) = super::base::rewriteable_function(&name)
                && super::base::can_print(p, target)
                && required.iter().all(|f| super::base::can_print(p, f))
                && let Some(t) = Target::from_name(target)
            {
                let r = e.context().rewrite(e, t)?;
                return p.print(&r);
            }
        }
    }
    Ok(format!("{name}[{}]", p.print_args(&args, ", ")?))
}

fn named_function(p: &mut CodePrinter, e: &Expr, args: &[Expr], f: &str) -> R<String> {
    // A Heaviside zero value and a delta derivative order are not
    // additional coordinates of Wolfram's multivariate functions.
    if matches!(e.node(), Node::Func(Func::Heaviside, _)) && f == "HeavisideTheta" {
        let x = p.print(&args[0])?;
        let at_zero = match args.get(1) {
            Some(value) => p.print(value)?,
            None => "1/2".into(),
        };
        return Ok(format!("Piecewise[{{{{{at_zero}, {x} == 0}}}}, {f}[{x}]]"));
    }
    if matches!(e.node(), Node::Func(Func::DiracDelta, _)) && f == "DiracDelta" && args.len() == 2 {
        if args[1].is_zero() {
            return Ok(format!("{f}[{}]", p.print(&args[0])?));
        }
        return Ok(format!(
            "Derivative[{}][{f}][{}]",
            p.print(&args[1])?,
            p.print(&args[0])?
        ));
    }
    Ok(format!("{f}[{}]", p.print_args(args, ", ")?))
}
