//! Public LaTeX helper policies, independent of a Python printer object.
use bela_core::{Error, Expr, Result};

use super::{kinds, symbols};

pub fn needs(name: &str, expression: &Expr, first: bool, last: bool) -> Result<bool> {
    Ok(match name {
        "brackets" => kinds::needs_brackets(expression),
        "function" => kinds::needs_function_brackets(expression),
        "mul" => kinds::needs_mul_brackets(expression, first, last),
        "add" => kinds::needs_add_brackets(expression),
        "mul_clean" => !expression.args().iter().any(kinds::is_function),
        "pow_clean" => !kinds::needs_brackets(&expression.args()[0]),
        _ => return Err(Error::InvalidArgument(format!("no test {name:?}"))),
    })
}

pub fn modify(name: &str, text: &str) -> Result<String> {
    let (_, prefix, suffix) = symbols::MODIFIERS
        .iter()
        .find(|entry| entry.0 == name)
        .ok_or_else(|| Error::Key(name.into()))?;
    Ok(format!("{prefix}{text}{suffix}"))
}

/// Host-container formatting, after the host has printed its children.
pub fn container(kind: &str, parts: &[String], separator: &str) -> String {
    match kind {
        "list" => format!(
            "\\left[ {}\\right]",
            parts.join(&format!("{separator} \\  "))
        ),
        "tuple" if parts.len() == 1 => format!("\\left( {}{separator}\\right)", parts[0]),
        "tuple" => format!(
            "\\left( {}\\right)",
            parts.join(&format!("{separator} \\  "))
        ),
        "dict" => format!("\\left\\{{ {}\\right\\}}", parts.join(", \\  ")),
        _ => format!(
            "\\left\\{{{}\\right\\}}",
            parts.join(&format!("{separator} "))
        ),
    }
}

pub fn environment(env: &str, cols: usize, rows: &[String]) -> String {
    let spec = if env == "array" {
        format!("{{{}}}", "c".repeat(cols))
    } else {
        String::new()
    };
    format!("\\begin{{{env}}}{spec}{}\\end{{{env}}}", rows.join("\\\\"))
}

pub fn special_function_class(name: &str) -> Option<&'static str> {
    Some(match name {
        "KroneckerDelta" | "DiracDelta" => r"\delta",
        "gamma" => r"\Gamma",
        "lowergamma" => r"\gamma",
        "beta" => r"\operatorname{B}",
        "Chi" => r"\operatorname{Chi}",
        _ => return None,
    })
}

pub fn has_foreign_classes(e: &Expr) -> bool {
    e.has_opaque() && bela_core::traverse::post_order(std::slice::from_ref(e)).iter().any(|node| {
        matches!(node.node(), bela_core::Node::Opaque(class, _) if !super::classes::CLASSES.contains(&class.name()))
    })
}
pub fn diagram_grid<E>(
    width: usize,
    height: usize,
    mut cell: impl FnMut(usize, usize) -> std::result::Result<Option<String>, E>,
) -> std::result::Result<String, E> {
    let mut text = format!("\\begin{{array}}{{{}}}\n", "c".repeat(width));
    for i in 0..height {
        for j in 0..width {
            if let Some(value) = cell(i, j)? {
                text += &value;
            }
            text += " ";
            if j + 1 != width {
                text += "& ";
            }
        }
        if i + 1 != height {
            text += "\\\\";
        }
        text += "\n";
    }
    text += "\\end{array}\n";
    Ok(text)
}
