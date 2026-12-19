//! `TensorflowPrinter` (`tensorflow.py`) and `TorchPrinter`
//! (`pytorch.py`): the `ArrayPrinter` printers of the machine learning
//! libraries, whose functions come from a table of classes (`mapping`).

use super::super::base;
use super::super::{Class, CodePrinter, PrintError, R};
use crate::display::precedence::MUL;
use crate::expr::{Expr, Func};
use crate::number::Number;
use crate::order::{class_name, sympy_args};
use bela_matrices as matrices;

pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> R<String> {
    match class {
        Class::Torch => torch(p, name, e),
        _ => tensorflow(p, name, e),
    }
}

/// The class's `mapping`: the function a class of expressions prints as.
fn mapping(class: Class, name: &str) -> Option<&'static str> {
    let tf = class == Class::Tensorflow;
    let pick = |t: &'static str, p: &'static str| Some(if tf { t } else { p });
    match name {
        "Abs" => pick("tensorflow.math.abs", "torch.abs"),
        "sign" => pick("tensorflow.math.sign", "torch.sign"),
        "ceiling" => pick("tensorflow.math.ceil", "torch.ceil"),
        "floor" => pick("tensorflow.math.floor", "torch.floor"),
        "log" => pick("tensorflow.math.log", "torch.log"),
        "exp" => pick("tensorflow.math.exp", "torch.exp"),
        "Sqrt" => pick("tensorflow.math.sqrt", "torch.sqrt"),
        "cos" => pick("tensorflow.math.cos", "torch.cos"),
        "acos" => pick("tensorflow.math.acos", "torch.acos"),
        "sin" => pick("tensorflow.math.sin", "torch.sin"),
        "asin" => pick("tensorflow.math.asin", "torch.asin"),
        "tan" => pick("tensorflow.math.tan", "torch.tan"),
        "atan" => pick("tensorflow.math.atan", "torch.atan"),
        "atan2" => pick("tensorflow.math.atan2", "torch.atan2"),
        "cosh" => pick("tensorflow.math.cosh", "torch.cosh"),
        "acosh" => pick("tensorflow.math.acosh", "torch.acosh"),
        "sinh" => pick("tensorflow.math.sinh", "torch.sinh"),
        "asinh" => pick("tensorflow.math.asinh", "torch.asinh"),
        "tanh" => pick("tensorflow.math.tanh", "torch.tanh"),
        "atanh" => pick("tensorflow.math.atanh", "torch.atanh"),
        "Pow" if !tf => Some("torch.pow"),
        "re" => pick("tensorflow.math.real", "torch.real"),
        "im" => pick("tensorflow.math.imag", "torch.imag"),
        "arg" => pick("tensorflow.math.angle", "torch.angle"),
        "erf" => pick("tensorflow.math.erf", "torch.erf"),
        "loggamma" => pick("tensorflow.math.lgamma", "torch.lgamma"),
        "Equality" => pick("tensorflow.math.equal", "torch.eq"),
        "Unequality" => pick("tensorflow.math.not_equal", "torch.ne"),
        "StrictGreaterThan" => pick("tensorflow.math.greater", "torch.gt"),
        "StrictLessThan" => pick("tensorflow.math.less", "torch.lt"),
        "LessThan" => pick("tensorflow.math.less_equal", "torch.le"),
        "GreaterThan" => pick("tensorflow.math.greater_equal", "torch.ge"),
        "And" => pick("tensorflow.math.logical_and", "torch.logical_and"),
        "Or" => pick("tensorflow.math.logical_or", "torch.logical_or"),
        "Not" => pick("tensorflow.math.logical_not", "torch.logical_not"),
        "Max" => pick("tensorflow.math.maximum", "torch.max"),
        "Min" => pick("tensorflow.math.minimum", "torch.min"),
        "MatAdd" => pick("tensorflow.math.add", "torch.add"),
        "HadamardProduct" => pick("tensorflow.math.multiply", "torch.mul"),
        "Trace" => pick("tensorflow.linalg.trace", "torch.trace"),
        "Determinant" => pick("tensorflow.linalg.det", "torch.det"),
        _ => None,
    }
}

/// `ArrayPrinter._expand_fold_binary_op(op, args)`: `op(op(a, b), c)`.
fn fold_binary(p: &mut CodePrinter, op: &str, args: &[String]) -> String {
    if args.len() == 1 {
        return args[0].clone();
    }
    let f = p.module_format(op);
    let inner = fold_binary(p, op, &args[..args.len() - 1]);
    format!("{f}({inner}, {})", args[args.len() - 1])
}

/// `_expand_fold_binary_op` of expressions.
fn fold_exprs(p: &mut CodePrinter, op: &str, args: &[Expr]) -> R<String> {
    if args.len() == 1 {
        return p.print(&args[0]);
    }
    let f = p.module_format(op);
    let inner = fold_exprs(p, op, &args[..args.len() - 1])?;
    let last = p.print(&args[args.len() - 1])?;
    Ok(format!("{f}({inner}, {last})"))
}

/// `_print_Function`, which also prints `Expr`, `Application`,
/// `MatrixExpr`, `Relational` and the logic and matrix functions: the
/// function of `mapping`, else `CodePrinter._print_Basic`.
fn function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let Some(op) = mapping(p.class, class_name(e)) else {
        return base::call(p, "Basic", e);
    };
    let children: Vec<String> = sympy_args(e).iter().map(|a| p.print(a)).collect::<R<_>>()?;
    if children.len() == 1 {
        let f = p.module_format(op);
        return Ok(format!("{f}({})", children[0]));
    }
    Ok(fold_binary(p, op, &children))
}

/// `Derivative.variables`: each variable repeated by its count.
fn variables(e: &Expr) -> R<Vec<Expr>> {
    let mut out = Vec::new();
    for pair in &e.args()[1..] {
        let (v, n) = (&pair.args()[0], &pair.args()[1]);
        let Some(Number::Integer(n)) = n.as_number() else {
            return Err(PrintError::Type(
                "\nCannot give expansion for symbolic count. If you just want a list of\n\
                 all variables of differentiation, use _wrt_variables."
                    .into(),
            ));
        };
        for _ in 0..n.to_i64().unwrap_or(0).max(0) {
            out.push(v.clone());
        }
    }
    Ok(out)
}

/// `version_tuple(version) < version_tuple(target)`.
fn version_lt(version: &str, target: &str) -> R<bool> {
    #[derive(PartialEq)]
    enum C {
        Int(u128),
        Str(String),
    }
    // `re.split(r'(\d+ | [a-z]+ | \.)')`, dropping the empty parts and
    // the dots.
    fn parts(v: &str) -> Vec<C> {
        let mut out = Vec::new();
        let mut rest = String::new();
        let mut chars = v.chars().peekable();
        let flush = |rest: &mut String, out: &mut Vec<C>| {
            if !rest.is_empty() {
                out.push(C::Str(std::mem::take(rest)));
            }
        };
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() || c.is_ascii_lowercase() {
                flush(&mut rest, &mut out);
                let digit = c.is_ascii_digit();
                let mut run = String::new();
                while let Some(&d) = chars.peek() {
                    if (digit && d.is_ascii_digit()) || (!digit && d.is_ascii_lowercase()) {
                        run.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push(match run.parse::<u128>() {
                    Ok(i) if digit => C::Int(i),
                    _ => C::Str(run),
                });
            } else if c == '.' {
                flush(&mut rest, &mut out);
                chars.next();
            } else {
                rest.push(c);
                chars.next();
            }
        }
        flush(&mut rest, &mut out);
        out
    }
    let (a, b) = (parts(version), parts(target));
    for (x, y) in a.iter().zip(&b) {
        if x == y {
            continue;
        }
        return match (x, y) {
            (C::Int(x), C::Int(y)) => Ok(x < y),
            (C::Str(x), C::Str(y)) => Ok(x < y),
            (C::Int(_), C::Str(_)) => Err(PrintError::Type(
                "'<' not supported between instances of 'int' and 'str'".into(),
            )),
            (C::Str(_), C::Int(_)) => Err(PrintError::Type(
                "'<' not supported between instances of 'str' and 'int'".into(),
            )),
        };
    }
    Ok(a.len() < b.len())
}

/// Whether the printer's version is given and older than `target`.
fn older_than(p: &CodePrinter, target: &str) -> R<bool> {
    match p.s.tensor.version.as_deref() {
        Some(v) if !v.is_empty() => version_lt(v, target),
        _ => Ok(false),
    }
}

/// `_print_Piecewise`: nested `where(cond, expr, rest)`.
fn piecewise(p: &mut CodePrinter, e: &Expr, func: &str) -> R<String> {
    let a = e.args();
    let (x, cond) = (&a[0].args()[0], &a[0].args()[1]);
    let f = p.module_format(func);
    let cond = p.print(cond)?;
    let x = p.print(x)?;
    if a.len() == 1 {
        return Ok(format!("{f}({cond}, {x}, 0)"));
    }
    let rest = e.context().func(Func::Piecewise, &a[1..])?;
    let rest = p.print(&rest)?;
    Ok(format!("{f}({cond}, {x}, {rest})"))
}

/// `_print_Pow`: `sqrt(base)` for a square root, else `pow(base, exp)`.
fn pow(p: &mut CodePrinter, e: &Expr, sqrt: &str, pow: &str) -> R<String> {
    let a = e.args();
    if super::is_rational(&a[1], 1, 2) {
        let f = p.module_format(sqrt);
        return Ok(format!("{f}({})", p.print(&a[0])?));
    }
    let f = p.module_format(pow);
    Ok(format!("{f}({}, {})", p.print(&a[0])?, p.print(&a[1])?))
}

/// `_print_MatMul`: the scalar factors times the folded matrix products.
fn mat_mul(p: &mut CodePrinter, e: &Expr, op: &str) -> R<String> {
    let args = sympy_args(e);
    let (mats, scalars): (Vec<Expr>, Vec<Expr>) = args.into_iter().partition(matrices::is_matrix);
    let product = fold_exprs(p, op, &mats)?;
    if scalars.is_empty() {
        return Ok(product);
    }
    let coeff = e.context().mul(scalars)?;
    Ok(format!("{}*{product}", p.parenthesize(&coeff, MUL)?))
}

/// `_print_MatPow`: `[base]*exp` folded.
fn mat_pow(p: &mut CodePrinter, e: &Expr, op: &str) -> R<String> {
    let a = e.args();
    let n = match a[1].as_number() {
        Some(Number::Integer(n)) => n.to_i64().unwrap_or(0).max(0) as usize,
        _ => {
            return Err(PrintError::Type(format!(
                "can't multiply sequence by non-int of type '{}'",
                class_name(&a[1])
            )));
        }
    };
    let bases = vec![a[0].clone(); n];
    if bases.is_empty() {
        // `args[-1]` of an empty list.
        return Err(PrintError::Index("list index out of range".into()));
    }
    fold_exprs(p, op, &bases)
}

/// The rows of an explicit matrix: `[[a, b], [c, d]]`.
fn matrix_data(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let m = matrices::immutable::to_matrix(e)?;
    let mut rows = Vec::with_capacity(m.rows);
    for i in 0..m.rows {
        let row: Vec<String> = (0..m.cols)
            .map(|j| p.print(m.get(i, j)))
            .collect::<R<_>>()?;
        rows.push(format!("[{}]", row.join(", ")));
    }
    Ok(format!("[{}]", rows.join(", ")))
}

/// The methods the printers share.
fn shared(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match name {
        "Function" | "Expr" | "Application" | "MatrixExpr" | "Relational" | "Not" | "And"
        | "Or" | "HadamardProduct" | "Trace" | "Determinant" => function(p, e),
        "conjugate" if p.class == Class::Tensorflow => function(p, e),
        _ => return None,
    })
}

fn tensorflow(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    if let Some(r) = shared(p, name, e) {
        return r;
    }
    let a = e.args();
    match name {
        "Inverse" => {
            let f = p.module_format("tensorflow.linalg.inv");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "Transpose" => {
            let f = if older_than(p, "1.14")? {
                p.module_format("tensorflow.matrix_transpose")
            } else {
                p.module_format("tensorflow.linalg.matrix_transpose")
            };
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "Derivative" => {
            let mut out = p.print(&a[0])?;
            for v in variables(e)? {
                let f = p.module_format("tensorflow.gradients");
                out = format!("{f}({out}, {})[0]", p.print(&v)?);
            }
            Ok(out)
        }
        "Piecewise" => {
            let f = if older_than(p, "1.0")? {
                "tensorflow.select"
            } else {
                "tensorflow.where"
            };
            piecewise(p, e, f)
        }
        "Pow" => pow(p, e, "tensorflow.math.sqrt", "tensorflow.math.pow"),
        "MatrixBase" => {
            let free = !e.context().free_symbols(e).is_empty();
            let f = p.module_format(if free {
                "tensorflow.Variable"
            } else {
                "tensorflow.constant"
            });
            Ok(format!("{f}({})", matrix_data(p, e)?))
        }
        "MatMul" => mat_mul(p, e, "tensorflow.linalg.matmul"),
        "MatPow" => mat_pow(p, e, "tensorflow.linalg.matmul"),
        "isnan" => Ok(format!("tensorflow.math.is_nan({})", p.print(&a[0])?)),
        "isinf" => Ok(format!("tensorflow.math.is_inf({})", p.print(&a[0])?)),
        _ => p.not_supported(e),
    }
}

/// `torch.autograd.grad(expr, var, create_graph=True)[0]`.
fn grad(p: &mut CodePrinter, out: String, v: &Expr) -> R<String> {
    Ok(format!(
        "torch.autograd.grad({out}, {}, create_graph=True)[0]",
        p.print(v)?
    ))
}

fn torch(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    if let Some(r) = shared(p, name, e) {
        return r;
    }
    let a = e.args();
    match name {
        "Inverse" => {
            let f = p.module_format("torch.linalg.inv");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "Transpose" => {
            let arg = &a[0];
            let (r, c) = matrices::shape(arg)?;
            if matrices::is_matrix(arg) && r == c {
                return Ok(format!("torch.transpose({}).t()", p.print(arg)?));
            }
            // `", ".join(range(2))[::-1]`.
            Ok(format!("{}.permute(1 ,0)", p.print(arg)?))
        }
        "Derivative" => {
            let vars = variables(e)?;
            let x = &a[0];
            match vars.len() {
                0 => p.print(x),
                1 => Ok(format!(
                    "torch.autograd.grad({}, {})[0]",
                    p.print(x)?,
                    p.print(&vars[0])?
                )),
                _ => {
                    // The orders grouped by variable, in order.
                    let mut groups: Vec<(Expr, usize)> = Vec::new();
                    for v in vars {
                        match groups.iter_mut().find(|(g, _)| *g == v) {
                            Some(g) => g.1 += 1,
                            None => groups.push((v, 1)),
                        }
                    }
                    let mut out = p.print(x)?;
                    for (v, n) in groups {
                        for _ in 0..n {
                            out = grad(p, out, &v)?;
                        }
                    }
                    Ok(out)
                }
            }
        }
        "Piecewise" => piecewise(p, e, "torch.where"),
        "Pow" => pow(p, e, "torch.sqrt", "torch.pow"),
        "MatMul" => mat_mul(p, e, "torch.matmul"),
        "MatPow" => mat_pow(p, e, "torch.mm"),
        "MatrixBase" => {
            let mut params = vec![matrix_data(p, e)?];
            params.push(format!("dtype={}", p.s.tensor.dtype));
            if p.s.tensor.requires_grad {
                params.push("requires_grad=True".into());
            }
            let f = p.module_format("torch.tensor");
            Ok(format!("{f}({})", params.join(", ")))
        }
        "isnan" => Ok(format!("torch.isnan({})", p.print(&a[0])?)),
        "isinf" => Ok(format!("torch.isinf({})", p.print(&a[0])?)),
        "Identity" => {
            let (r, c) = matrices::shape(e)?;
            let int = |x: &Expr| matches!(x.as_number(), Some(Number::Integer(_)));
            let f = p.module_format("torch.eye");
            if int(&r) && int(&c) {
                return Ok(format!("{f}({})", p.print(&r)?));
            }
            Ok(format!("{f}({}, {})", p.print(&r)?, p.print(&c)?))
        }
        "ZeroMatrix" | "OneMatrix" => {
            let f = p.module_format(if name == "ZeroMatrix" {
                "torch.zeros"
            } else {
                "torch.ones"
            });
            let (r, c) = matrices::shape(e)?;
            Ok(format!("{f}(({}, {}))", p.print(&r)?, p.print(&c)?))
        }
        "conjugate" => {
            let f = p.module_format("torch.conj");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "ImaginaryUnit" => Ok("1j".into()),
        "Heaviside" => {
            let args = sympy_args(e);
            let x = p.print(&args[0])?;
            let h0 = match args.get(1) {
                Some(h) => p.print(h)?,
                None => "0.5".into(),
            };
            let f = p.module_format("torch.heaviside");
            Ok(format!("{f}({x}, {h0})"))
        }
        "gamma" => {
            let f = p.module_format("torch.special.gamma");
            Ok(format!("{f}({})", p.print(&a[0])?))
        }
        "polygamma" => {
            let args = sympy_args(e);
            if !args[0].is_zero() {
                return Err(PrintError::NotImplemented(
                    "PyTorch only supports digamma (0th order polygamma)".into(),
                ));
            }
            let f = p.module_format("torch.special.digamma");
            Ok(format!("{f}({})", p.print(&args[1])?))
        }
        _ => p.not_supported(e),
    }
}
