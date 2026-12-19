//! The str forms of the user classes whose SymPy printing reads the
//! printer's settings: `NDimArray._sympystr` (nested lists) and
//! `StrPrinter._print_Quaternion`, `_print_AlgebraicNumber`.

use crate::display::precedence::MUL;
use crate::expr::{Expr, Node};

use super::StrPrinter;

impl StrPrinter<'_> {
    /// The str form of an array or a `Quaternion`, else None.
    pub(super) fn print_user_class(&mut self, e: &Expr) -> Option<String> {
        let Node::Opaque(c, a) = e.node() else {
            return None;
        };
        if let Some(v) = crate::display::algebraic::algebraic_number_value(e) {
            return Some(self.print(&v));
        }
        if c.name() == "Quaternion" && a.len() == 4 {
            let s: Vec<String> = a.iter().map(|x| self.parenthesize_strict(x, MUL)).collect();
            let mut parts = vec![s[0].clone()];
            for (t, u) in s[1..].iter().zip(["i", "j", "k"]) {
                parts.push(format!("{t}*{u}"));
            }
            return Some(parts.join(" + "));
        }
        if !matches!(
            c.name(),
            "ImmutableDenseNDimArray" | "ImmutableSparseNDimArray"
        ) {
            return None;
        }
        let (flat, shape) = array_parts(e)?;
        if shape.is_empty() {
            return Some(flat.first().map(|x| self.print(x)).unwrap_or_default());
        }
        if shape.contains(&0) {
            let dims: Vec<String> = shape.iter().map(usize::to_string).collect();
            let tuple = if dims.len() == 1 {
                format!("({},)", dims[0])
            } else {
                format!("({})", dims.join(", "))
            };
            return Some(format!("{}([], {tuple})", c.name()));
        }
        let entries: Vec<String> = flat.iter().map(|x| self.print(x)).collect();
        Some(nested(&entries, &shape))
    }
}

/// `[[a, b], [c, d]]`: row-major entries nested by `shape`.
fn nested(entries: &[String], shape: &[usize]) -> String {
    if shape.len() == 1 {
        return format!("[{}]", entries.join(", "));
    }
    let step = entries.len() / shape[0];
    let parts: Vec<String> = entries
        .chunks(step.max(1))
        .map(|c| nested(c, &shape[1..]))
        .collect();
    format!("[{}]", parts.join(", "))
}

/// The flat entries and the shape of an `ImmutableDenseNDimArray(Tuple(
/// flat), Tuple(shape))`.
/// An `ImmutableSparseNDimArray(Dict(flat index: entry), Tuple(shape))`
/// gives its entries with the zeros filled in.
pub fn array_parts(e: &Expr) -> Option<(Vec<Expr>, Vec<usize>)> {
    let a = e.args();
    if a.len() != 2 {
        return None;
    }
    let index = |d: &Expr| match d.as_number() {
        Some(crate::number::Number::Integer(i)) => i.to_i64().map(|v| v as usize),
        _ => None,
    };
    let shape = a[1]
        .args()
        .iter()
        .map(index)
        .collect::<Option<Vec<usize>>>()?;
    let sparse = matches!(e.node(), crate::expr::Node::Opaque(c, _) if c.name() == "ImmutableSparseNDimArray");
    if !sparse {
        return Some((a[0].args().to_vec(), shape));
    }
    let mut flat = vec![e.context().zero(); shape.iter().product()];
    for kv in a[0].args() {
        let kv = kv.args();
        *flat.get_mut(index(&kv[0])?)? = kv[1].clone();
    }
    Some((flat, shape))
}
