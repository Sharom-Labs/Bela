//! `NumPyPrinter` and the printers derived from it (`SciPyPrinter`,
//! `CuPyPrinter`, `JaxPrinter`), with the `ArrayPrinter` mixin.
#[allow(unused_imports)]
use bela_special::prelude::*;

use super::super::{Class, CodePrinter, Item, Known, PrintError, R};
use super::others::{has_ite, relational_op};
use super::{hprint_pow, tolist};
use crate::expr::{Context, Expr};
use crate::number::Number;
use crate::order::sympy_args;
use crate::rewrite::Target;
use bela_matrices as matrices;

/// The array module the printer writes (`self._module`).
pub fn module(class: Class) -> &'static str {
    match class {
        Class::CuPy => "cupy",
        Class::Jax => "jax.numpy",
        _ => "numpy",
    }
}

pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> R<String> {
    match class {
        Class::SciPy => scipy(p, name, e),
        Class::Jax => jax(p, name, e),
        _ => numpy(p, name, e),
    }
}

/// `{module}.{name}`, through `_module_format`.
fn np(p: &mut CodePrinter, name: &str) -> String {
    let m = module(p.class);
    p.module_format(&format!("{m}.{name}"))
}

fn numpy(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "NegativeInfinity" => {
            let inf = Context::global().special(crate::expr::Special::Infinity);
            Ok(format!("-{}", p.print(&inf)?))
        }
        "MatMul" => {
            let (scalars, mats): (Vec<Expr>, Vec<Expr>) =
                a.iter().cloned().partition(|x| !matrices::is_matrix(x));
            let c = e.context();
            let coeff = c.mul(scalars)?;
            let items: Vec<Expr> = if coeff.is_one() {
                a.to_vec()
            } else {
                mats.into_iter().chain([coeff]).collect()
            };
            let parts: Vec<String> = items.iter().map(|x| p.print(x)).collect::<R<_>>()?;
            Ok(format!("({})", parts.join(").dot(")))
        }
        "MatPow" => {
            let f = np(p, "linalg.matrix_power");
            Ok(format!("{f}({}, {})", p.print(&a[0])?, p.print(&a[1])?))
        }
        "DotProduct" => {
            // numpy.dot multiplies matrices: make it 1 x n by n x 1.
            let ctx = e.context();
            let t = |m: &Expr| -> R<Expr> {
                let tr = matrices::expressions::transpose::transpose(&ctx, m);
                Ok(matrices::expressions::transpose::transpose_doit(&tr)?)
            };
            let (mut a1, mut a2) = (a[0].clone(), a[1].clone());
            if !matrices::expressions::shape(&a1)?.0.is_one() {
                a1 = t(&a1)?;
            }
            if !matrices::expressions::shape(&a2)?.1.is_one() {
                a2 = t(&a2)?;
            }
            let f = np(p, "dot");
            Ok(format!("{f}({}, {})", p.print(&a1)?, p.print(&a2)?))
        }
        // Pinned master's `_print_conjugate` (the adopted scalar-conjugation
        // correction): the array function, not the inherited `.conjugate()`.
        "conjugate" => {
            let f = np(p, "conjugate");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "Inverse" => {
            let f = np(p, "linalg.inv");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "ZeroMatrix" | "OneMatrix" => {
            let f = np(
                p,
                if name == "ZeroMatrix" {
                    "zeros"
                } else {
                    "ones"
                },
            );
            Ok(format!("{f}({})", print_shape(p, e)?))
        }
        // `fromfunction(lambda a, b: body, shape)` of the matrix's Lambda.
        "FunctionMatrix"
            if let crate::expr::Node::Compound(crate::expr::Compound::Lambda, l) = a[2].node() =>
        {
            let f = np(p, "fromfunction");
            let params: Vec<String> = l[0].args().iter().map(|x| p.print(x)).collect::<R<_>>()?;
            let body = p.print(&l[1])?;
            Ok(format!(
                "{f}(lambda {}: {body}, {})",
                params.join(", "),
                print_shape(p, e)?
            ))
        }
        "HadamardProduct" | "KroneckerProduct" => {
            let f = np(
                p,
                if name == "HadamardProduct" {
                    "multiply"
                } else {
                    "kron"
                },
            );
            let mut s = String::new();
            for x in &a[..a.len() - 1] {
                s.push_str(&format!("{f}({}, ", p.print(x)?));
            }
            s.push_str(&p.print(&a[a.len() - 1])?);
            Ok(s + &")".repeat(a.len() - 1))
        }
        "Adjoint" => {
            let conj = np(p, "conjugate");
            let tr = np(p, "transpose");
            Ok(format!("{conj}({tr}({}))", p.print(&a[0])?))
        }
        "DiagonalOf" => {
            let diag = np(p, "diag");
            let v = format!("{diag}({})", p.print(&a[0])?);
            let reshape = np(p, "reshape");
            Ok(format!("{reshape}({v}, (-1, 1))"))
        }
        "DiagMatrix" => {
            let f = np(p, "diagflat");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "DiagonalMatrix" => {
            let mul = np(p, "multiply");
            let arg = p.print(&a[0])?;
            let eye = np(p, "eye");
            let (r, c) = matrices::shape(e)?;
            Ok(format!(
                "{mul}({arg}, {eye}({}, {}))",
                p.print(&r)?,
                p.print(&c)?
            ))
        }
        "Piecewise" => {
            let mut exprs = Vec::new();
            let mut conds = Vec::new();
            for pair in a {
                exprs.push(p.print(&pair.args()[0])?);
            }
            for pair in a {
                let c = &pair.args()[1];
                conds.push(if has_ite(c) {
                    let s = c.context().simplify_logic(c, None, true, false, None)?;
                    p.print(&s)?
                } else {
                    p.print(c)?
                });
            }
            let select = np(p, "select");
            let nan = p.print(&Context::global().nan())?;
            Ok(format!(
                "{select}([{}], [{}], default={nan})",
                conds.join(","),
                exprs.join(",")
            ))
        }
        "Relational" => {
            let op = match relational_op(e) {
                "==" => "equal",
                "!=" => "not_equal",
                "<" => "less",
                "<=" => "less_equal",
                ">" => "greater",
                _ => "greater_equal",
            };
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            let f = np(p, op);
            Ok(format!("{f}({l}, {r})"))
        }
        "And" | "Or" => {
            let f = np(
                p,
                if name == "And" {
                    "logical_and"
                } else {
                    "logical_or"
                },
            );
            Ok(format!("{f}.reduce(({}))", p.print_args(a, ",")?))
        }
        "Not" => {
            let f = np(p, "logical_not");
            Ok(format!("{f}({})", p.print_args(a, ",")?))
        }
        "Pow" => {
            use crate::assume::{Fact, ask};
            let x = &a[1];
            if ask(x, Fact::Integer) == Some(true) && ask(x, Fact::Negative) == Some(true) {
                let c = e.context();
                let xf = c
                    .evalf(x, 15, &Default::default())
                    .unwrap_or_else(|_| x.clone());
                let pw = c.raw_pow(&a[0], &xf);
                return hprint_pow(p, &pw, &format!("{}.sqrt", module(p.class)));
            }
            hprint_pow(p, e, &format!("{}.sqrt", module(p.class)))
        }
        "Min" | "minimum" | "Max" | "maximum" => {
            let op = if matches!(name, "Min" | "minimum") {
                "minimum"
            } else {
                "maximum"
            };
            let op = np(p, op);
            min_max(p, &op, &sympy_args(e))
        }
        "arg" | "im" | "re" => {
            let f = np(
                p,
                match name {
                    "arg" => "angle",
                    "im" => "imag",
                    _ => "real",
                },
            );
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "Mod" => {
            let f = np(p, "mod");
            Ok(format!("{f}({})", p.print_args(a, ", ")?))
        }
        "MatrixBase" => matrix_base(p, e),
        // `_print_seq`: a tuple, with a trailing comma.
        "seq" => Ok(format!("({},)", p.print_args(a, ", ")?)),
        "NDimArray" => {
            let Some((flat, shape)) = super::array_parts(e) else {
                return p.not_supported(e);
            };
            let f = np(p, "array");
            if shape.is_empty() {
                return Ok(format!("{f}({})", p.print(&flat[0])?));
            }
            if shape.contains(&0) {
                let zeros = np(p, "zeros");
                let dims: Vec<Item> = a[1].args().iter().cloned().map(Item::Expr).collect();
                return Ok(format!("{zeros}({})", p.print_item(&Item::PyTuple(dims))?));
            }
            let rows = super::array_tolist(&flat, &shape);
            Ok(format!("{f}({})", p.print_item(&rows)?))
        }
        "sinc" => {
            let c = e.context();
            let x = c.mul([
                a[0].clone(),
                c.pow(&c.special(crate::expr::Special::Pi), &c.int(-1))?,
            ])?;
            let f = np(p, "sinc");
            Ok(format!("{f}({})", p.print(&x)?))
        }
        "Identity" => {
            let (n, _) = matrices::shape(e)?;
            if !matches!(n.as_number(), Some(Number::Integer(_))) {
                return Err(PrintError::NotImplemented(
                    "Symbolic matrix dimensions are not yet supported for identity matrices".into(),
                ));
            }
            let f = np(p, "eye");
            Ok(format!("{f}({})", p.print(&n)?))
        }
        "BlockMatrix" => {
            let f = np(p, "block");
            let rows = tolist(&a[0])?;
            Ok(format!("{f}({})", p.print_item(&rows)?))
        }
        _ => p.not_supported(e),
    }
}

/// `NumPyPrinter._helper_minimum_maximum`.
fn min_max(p: &mut CodePrinter, op: &str, args: &[Expr]) -> R<String> {
    if args.is_empty() {
        return Err(PrintError::NotImplemented(format!(
            "Need at least one argument for {op}"
        )));
    }
    if args.len() == 1 {
        return p.print(&args[0]);
    }
    let reduce = p.module_format("functools.reduce");
    Ok(format!("{reduce}({op}, [{}])", p.print_args(args, ", ")?))
}

/// `self._print(expr.shape)`: the dimensions as a tuple.
fn print_shape(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let (r, c) = matrices::shape(e)?;
    Ok(format!("({}, {})", p.print(&r)?, p.print(&c)?))
}

/// `NumPyPrinter._print_MatrixBase`.
fn matrix_base(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let (r, c) = matrices::shape(e)?;
    if r.is_zero() || c.is_zero() {
        let f = np(p, "zeros");
        return Ok(format!("{f}({})", print_shape(p, e)?));
    }
    let name = crate::order::class_name(e).to_string();
    let func = match p.s.known(&name) {
        Some(Known::Name(f)) => f.clone(),
        _ => np(p, "array"),
    };
    let rows = tolist(e)?;
    Ok(format!("{func}({})", p.print_item(&rows)?))
}

fn jax(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "And" | "Or" => {
            let f = np(p, if name == "And" { "all" } else { "any" });
            let m = p.module_format(module(p.class));
            Ok(format!(
                "{f}({m}.asarray([{}]), axis=0)",
                p.print_args(e.args(), ",")?
            ))
        }
        _ => numpy(p, name, e),
    }
}

/// `{name}`, through `_module_format`.
fn sp(p: &mut CodePrinter, name: &str) -> String {
    p.module_format(name)
}

fn scipy(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "ImmutableSparseMatrix" | "SparseRepMatrix" => {
            let m = crate::matrix_node::to_matrix(e).ok();
            let Some(m) = m else {
                return p.not_supported(e);
            };
            let (mut i, mut j, mut data) = (Vec::new(), Vec::new(), Vec::new());
            for r in 0..m.rows {
                for c in 0..m.cols {
                    let v = m.get(r, c);
                    if !v.is_zero() {
                        i.push(r.to_string());
                        j.push(c.to_string());
                        data.push(crate::display::to_str(v));
                    }
                }
            }
            let f = sp(p, "scipy.sparse.coo_matrix");
            Ok(format!(
                "{f}(([{}], ([{}], [{}])), shape=({}, {}))",
                data.join(", "),
                i.join(", "),
                j.join(", "),
                m.rows,
                m.cols
            ))
        }
        "assoc_legendre" => {
            let f = sp(p, "scipy.special.lpmv");
            let (n, m, x) = (p.print(&a[0])?, p.print(&a[1])?, p.print(&a[2])?);
            Ok(format!("{f}({m}, {n}, {x})"))
        }
        "Integral" => {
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
                limits.push((p.print(&l[1])?, p.print(&l[2])?));
            }
            let (module_str, limit_str) = if limits.len() == 1 {
                (
                    sp(p, "scipy.integrate.quad"),
                    format!("{}, {}", limits[0].0, limits[0].1),
                )
            } else {
                let ls: Vec<String> = limits.iter().map(|(x, y)| format!("({x}, {y})")).collect();
                (
                    sp(p, "scipy.integrate.nquad"),
                    format!("({})", ls.join(", ")),
                )
            };
            Ok(format!(
                "{module_str}(lambda {}: {}, {limit_str})[0]",
                vars.join(", "),
                p.print(&a[0])?
            ))
        }
        // scipy's bernoulli and harmonic are inconsistent with SymPy's:
        // `_eval_rewrite_as_zeta`.
        "bernoulli" | "harmonic" => {
            let c = e.context();
            let r = if name == "harmonic" {
                let one = c.one();
                c.harmonic_as_zeta(&a[0], a.get(1).unwrap_or(&one))?
            } else {
                c.rewrite(e, Target::Zeta)?
            };
            if r == *e {
                return p.not_supported(e);
            }
            p.print(&r)
        }
        "lowergamma" | "uppergamma" => {
            let g = sp(p, "scipy.special.gamma");
            let inc = sp(
                p,
                if name == "lowergamma" {
                    "scipy.special.gammainc"
                } else {
                    "scipy.special.gammaincc"
                },
            );
            let (s, x) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{g}({s})*{inc}({s}, {x})"))
        }
        "betainc" | "betainc_regularized" => {
            let betainc = sp(p, "scipy.special.betainc");
            let args: Vec<String> = a.iter().map(|x| p.print(x)).collect::<R<_>>()?;
            if name == "betainc_regularized" {
                return Ok(format!(
                    "{betainc}({}, {}, {}) - {betainc}({}, {}, {})",
                    args[0], args[1], args[3], args[0], args[1], args[2]
                ));
            }
            let beta = sp(p, "scipy.special.beta");
            Ok(format!(
                // SymPy's line continuation leaves the indentation in.
                "({betainc}({0}, {1}, {3}) - {betainc}({0}, {1}, {2}))             * {beta}({0}, {1})",
                args[0], args[1], args[2], args[3]
            ))
        }
        // The tuple-valued functions: `sici`, `fresnel` and `airy`.
        "Si" | "Ci" | "fresnels" | "fresnelc" | "airyai" | "airyaiprime" | "airybi"
        | "airybiprime" => {
            let (f, i) = match name {
                "Si" => ("sici", 0),
                "Ci" => ("sici", 1),
                "fresnels" => ("fresnel", 0),
                "fresnelc" => ("fresnel", 1),
                "airyai" => ("airy", 0),
                "airyaiprime" => ("airy", 1),
                "airybi" => ("airy", 2),
                _ => ("airy", 3),
            };
            let f = sp(p, &format!("scipy.special.{f}"));
            Ok(format!("{f}({})[{i}]", p.print(&a[0])?))
        }
        _ => numpy(p, name, e),
    }
}
