//! The parts of `lambdify`'s code generation (SymPy's `_EvaluatorPrinter`
//! and `lambdastr`) that work on native expressions: safe identifiers,
//! the names of the dummy arguments, `Subs` extraction and the generated
//! function's text.

use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::hash::ExprMap;
use crate::traverse::post_order;

/// Python's keywords (`keyword.kwlist`).
pub const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// `_is_safe_ident(s)`: `s.isidentifier() and not keyword.iskeyword(s)`.
pub fn is_safe_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
        && !KEYWORDS.contains(&s)
}

/// `uniquely_named_symbol(name, expr, modify=lambda s: '_' + s).name`:
/// `name` with underscores prepended until no symbol or undefined
/// function of `expr` has it.
pub fn unique_name(name: &str, expr: &Expr) -> String {
    let mut names: Vec<String> = Vec::new();
    for n in post_order(std::slice::from_ref(expr)) {
        match n.node() {
            Node::Symbol(s) => names.push(s.name().to_string()),
            Node::Apply(h, _) if h.is_undefined() => names.push(h.name().to_string()),
            _ => {}
        }
    }
    let mut x = name.to_string();
    while names.contains(&x) {
        x = format!("_{x}");
    }
    x
}

/// `_handle_Subs`: every `Subs` replaced (innermost first) by its
/// expression with fresh dummies for the variables, the dummies and their
/// values appended to `out`.
pub fn handle_subs(e: &Expr, out: &mut Vec<(Expr, Expr)>) -> Result<Expr> {
    let ctx = e.context();
    let mut done: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let args: Vec<Expr> = n.args().iter().map(|a| done[a].clone()).collect();
        let mut new = if args.iter().zip(n.args()).any(|(a, b)| a != b) {
            ctx.rebuild(n.node(), args.clone())?
        } else {
            n.clone()
        };
        if let Node::Compound(Compound::Subs, a) = new.node() {
            let (ex, vars, points) = (a[0].clone(), a[1].args().to_vec(), a[2].args().to_vec());
            let mut safe: ExprMap<Expr> = ExprMap::default();
            for (v, p) in vars.iter().zip(points) {
                let d = ctx.dummy(None, &[], None)?;
                safe.insert(v.clone(), d.clone());
                out.push((d, p));
            }
            let r = crate::subs::xreplace(&[ex], &safe)?.remove(0);
            if r != new {
                new = r;
            }
        }
        done.insert(n.clone(), new);
    }
    Ok(done[e].clone())
}

/// The generated function's source: `def funcname(args):` and the body
/// lines, indented, ending with a newline.
pub fn function_source(funcname: &str, funcargs: &[String], body: &[String]) -> String {
    let mut lines = vec![format!("def {funcname}({}):", funcargs.join(", "))];
    lines.extend(body.iter().map(|l| format!("    {l}")));
    lines.join("\n") + "\n"
}

/// The unpacking line of a nested argument: `[a, [b, c]] = arg`.
pub fn unpacking(lhs: &str, arg: &str) -> String {
    format!("{lhs} = {arg}")
}

/// The `return` line: an expression spanning lines is parenthesized.
pub fn return_line(expr: &str) -> String {
    if expr.contains('\n') {
        format!("return ({expr})")
    } else {
        format!("return {expr}")
    }
}

#[cfg(test)]
#[path = "lambdify/tests.rs"]
mod tests;

/// Canonical module translation/default metadata; importing is an adapter job.
pub mod modules;

/// Early-exit postorder node count for lambdify's docstring limit.
pub fn too_large(e: &Expr, limit: i64, count: &mut i64) -> bool {
    for a in bela_core::order::sympy_args(e) {
        if too_large(&a, limit, count) {
            return true;
        }
    }
    *count += 1;
    *count > limit
}
/// Compose the already runtime-wrapped docstring pieces, byte for byte.
pub fn docstring(sig: &str, expr: &str, source: &str, imports: &[String]) -> String {
    format!(
        "Created with lambdify. Signature:\n\n{sig}\n\nExpression:\n\n{expr}\n\nSource code:\n\n{source}\n\nImported modules:\n\n{}",
        imports.join("\n")
    )
}

#[cfg(test)]
#[path = "lambdify/limits_and_docstring_tests.rs"]
mod pr4_tests;
