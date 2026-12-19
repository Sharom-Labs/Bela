//! Layout of host containers. The host supplies children; layout owns no DOM.
use super::Xml;

pub fn separated(left: &str, right: &str, children: impl IntoIterator<Item = Xml>) -> Xml {
    separated_by(left, right, ",", children)
}
pub fn separated_by(
    left: &str,
    right: &str,
    separator: &str,
    children: impl IntoIterator<Item = Xml>,
) -> Xml {
    let mut row = Xml::el("mrow").with(Xml::leaf("mo", left));
    for (index, child) in children.into_iter().enumerate() {
        if index > 0 {
            row.push(Xml::leaf("mo", separator));
        }
        row.push(child);
    }
    row.with(Xml::leaf("mo", right))
}

/// Build cells in row-major order, propagating the original callback error.
pub fn matrix<E>(
    rows: usize,
    cols: usize,
    presentation: bool,
    mut print: impl FnMut(usize, usize) -> Result<Xml, E>,
) -> Result<Xml, E> {
    let (outer, row_tag) = if presentation {
        ("mtable", "mtr")
    } else {
        ("matrix", "matrixrow")
    };
    let mut table = Xml::el(outer);
    for i in 0..rows {
        let mut row = Xml::el(row_tag);
        for j in 0..cols {
            let xml = print(i, j)?;
            row.push(if presentation {
                Xml::el("mtd").with(xml)
            } else {
                xml
            });
        }
        table.push(row);
    }
    Ok(table)
}

pub fn delimit_matrix(table: Xml, delimiter: &str) -> Xml {
    let (left, right) = match delimiter {
        "" => return table,
        "[" => ("[", "]"),
        _ => ("(", ")"),
    };
    Xml::el("mrow")
        .with(Xml::leaf("mo", left))
        .with(table)
        .with(Xml::leaf("mo", right))
}

#[cfg(test)]
#[path = "slim_pr2/tests.rs"]
mod tests;
