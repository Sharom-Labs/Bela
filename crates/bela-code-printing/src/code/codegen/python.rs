//! The Python printers' methods for the codegen classes
//! (`AbstractPythonCodePrinter`, `NumPyPrinter`, `NumExprPrinter`), and
//! the Octave and R printers'.

use super::super::python::numpy::module;
use super::super::{Class, CodePrinter, Item, R};
use super::{f, is_none, str_of};
use crate::display::precedence::precedence;
use crate::expr::{Context, Expr};
use bela_codegen::CodegenClass;
use bela_codegen::codegen_class;

pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match (class, name) {
        (Class::AbstractPython, _) => return abstract_python(p, name, e),
        (Class::NumPy, "MatrixSolve") => (|| {
            let m = p.module_format(&format!("{}.linalg.solve", module(p.class)));
            let (a, b) = (p.print(f(e, "matrix"))?, p.print(f(e, "vector"))?);
            Ok(format!("{m}({a}, {b})"))
        })(),
        (Class::NumPy, "amin" | "amax") => (|| {
            let m = p.module_format(&format!("{}.{name}", module(p.class)));
            let a = p.print(f(e, "array"))?;
            let axis = p.print(f(e, "axis"))?;
            Ok(format!("{m}({a}, axis={axis})"))
        })(),
        (Class::NumExpr, "NumExprEvaluate") => (|| {
            let ev = p.module_format("numexpr.evaluate");
            Ok(format!("{ev}('{}', truediv=True)", p.print(f(e, "expr"))?))
        })(),
        (Class::NumExpr, "Return") => {
            let r = &e.args()[0];
            if codegen_class(r) == Some(CodegenClass::NumExprEvaluate) {
                p.print(r).map(|s| format!("return {s}"))
            } else {
                p.numexpr_evaluate(&Item::Expr(r.clone()))
                    .map(|s| format!("return {s}"))
            }
        }
        (Class::Octave, "MatrixSolve") => (|| {
            let prec = precedence(e);
            let a = p.parenthesize(f(e, "matrix"), prec)?;
            let b = p.parenthesize(f(e, "vector"), prec)?;
            Ok(format!("{a} \\ {b}"))
        })(),
        (Class::R, "AugmentedAssignment") => (|| {
            let l = p.print(&e.args()[0])?;
            let op = codegen_class(e)
                .and_then(CodegenClass::op)
                .unwrap_or_default();
            let r = p.print(&e.args()[1])?;
            Ok(format!("{l} {op} {r};"))
        })(),
        (Class::R, "For") => (|| {
            let target = p.print(f(e, "target"))?;
            let (start, stop, step) = super::c::range_args(e)?;
            let body = p.print(f(e, "body"))?;
            let c = Context::global();
            let stop = c.sub(&stop, &c.one())?;
            let s = crate::display::to_str;
            Ok(format!(
                "for({target} in seq(from={}, to={}, by={}){{\n{body}\n}}",
                s(&start),
                s(&stop),
                s(&step)
            ))
        })(),
        _ => return None,
    })
}

/// `self._indent_codestring(code)`: each line indented by `self.tab`.
fn indent(code: &str) -> String {
    code.split('\n')
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of a body, each printed.
fn body_lines(p: &mut CodePrinter, body: &Expr) -> R<String> {
    let parts: R<Vec<String>> = body.args().iter().map(|a| p.print(a)).collect();
    Ok(parts?.join("\n"))
}

fn abstract_python(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match name {
        "FunctionDefinition" => (|| {
            let body = body_lines(p, f(e, "body"))?;
            let n = p.print(f(e, "name"))?;
            let mut params = vec![];
            for v in f(e, "parameters").args() {
                params.push(p.print(f(v, "symbol"))?);
            }
            Ok(format!(
                "def {n}({}):\n{}",
                params.join(", "),
                indent(&body)
            ))
        })(),
        "While" => (|| {
            let body = body_lines(p, f(e, "body"))?;
            let cond = p.print(f(e, "condition"))?;
            Ok(format!("while {cond}:\n{}", indent(&body)))
        })(),
        "Declaration" => (|| {
            let v = f(e, "variable");
            let s = p.print(f(v, "symbol"))?;
            let val = p.print(f(v, "value"))?;
            Ok(format!("{s} = {val}"))
        })(),
        "BreakToken" => Ok("break".into()),
        "Return" => p.print(&e.args()[0]).map(|s| format!("return {s}")),
        "Raise" => p.print(&e.args()[0]).map(|s| format!("raise {s}")),
        "RuntimeError_" => p.print(&e.args()[0]).map(|s| format!("RuntimeError({s})")),
        "Print" => (|| {
            let mut args = p.print_args(f(e, "print_args").args(), ", ")?;
            let fs = f(e, "format_string");
            if !is_none(fs) {
                args = format!("{} % ({args}), end=\"\"", p.print(fs)?);
            }
            let file = f(e, "file");
            if !is_none(file) {
                args += &format!(", file={}", p.print(file)?);
            }
            Ok(format!("print({args})"))
        })(),
        "Stream" => {
            let n = str_of(f(e, "name"));
            match n.as_str() {
                "stdout" => Ok(p.module_format("sys.stdout")),
                "stderr" => Ok(p.module_format("sys.stderr")),
                _ => p.print(f(e, "name")),
            }
        }
        "NoneToken" => Ok("None".into()),
        _ => return None,
    })
}
