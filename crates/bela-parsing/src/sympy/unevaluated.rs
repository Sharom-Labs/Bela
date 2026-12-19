//! Constructor policy for Python-AST front ends parsing `evaluate=False`.
//! The front end transports AST nodes; operator/function choices live here.

pub const OPERATORS: &[(&str, &str)] = &[
    ("Add", "Add"),
    ("Mult", "Mul"),
    ("Pow", "Pow"),
    ("Sub", "Add"),
    ("Div", "Mul"),
    ("BitOr", "Or"),
    ("BitAnd", "And"),
    ("BitXor", "Xor"),
];

pub const RELATIONAL_OPERATORS: &[(&str, &str)] = &[
    ("NotEq", "Ne"),
    ("Lt", "Lt"),
    ("LtE", "Le"),
    ("Gt", "Gt"),
    ("GtE", "Ge"),
    ("Eq", "Eq"),
];

pub const FUNCTIONS: &[&str] = &[
    "Abs",
    "im",
    "re",
    "sign",
    "arg",
    "conjugate",
    "acos",
    "acot",
    "acsc",
    "asec",
    "asin",
    "atan",
    "acosh",
    "acoth",
    "acsch",
    "asech",
    "asinh",
    "atanh",
    "cos",
    "cot",
    "csc",
    "sec",
    "sin",
    "tan",
    "cosh",
    "coth",
    "csch",
    "sech",
    "sinh",
    "tanh",
    "exp",
    "ln",
    "log",
    "sqrt",
    "cbrt",
    "factorial",
];

/// Validate the parentheses before the front end indexes its grouping stack.
/// Other delimiters remain the host tokenizer's responsibility.
pub fn validate_parentheses<'a>(
    operators: impl IntoIterator<Item = &'a str>,
) -> Result<(), super::Fail> {
    let mut depth = 0usize;
    for op in operators {
        match op {
            "(" => depth += 1,
            ")" if depth == 0 => return Err(super::Fail::Token("Mismatched parentheses".into())),
            ")" => depth -= 1,
            _ => {}
        }
    }
    if depth != 0 {
        return Err(super::Fail::Token("Mismatched parentheses".into()));
    }
    Ok(())
}

#[cfg(test)]
#[path = "unevaluated/tests.rs"]
mod tests;
