//! `multiline_latex(lhs, rhs, terms_per_line, environment, use_dots)`: the
//! equation `lhs = rhs` with the terms of `rhs` over several lines (SymPy
//! 1.14's `sympy.printing.latex.multiline_latex`), each expression printed
//! by the caller's LaTeX printer.

use crate::error::{Error, Result};
use crate::expr::Expr;

/// The LaTeX of `lhs = rhs` in `environment` (`align*`, `eqnarray` or
/// `IEEEeqnarray`), `terms_per_line` terms of `rhs` a line, each line
/// ended by `\dots` with `use_dots`; `doprint` prints one expression.
pub fn multiline_latex(
    lhs: &Expr,
    rhs: &Expr,
    terms_per_line: i64,
    environment: &str,
    use_dots: bool,
    doprint: &mut dyn FnMut(&Expr) -> Result<String>,
) -> Result<String> {
    let (head, first_term, nonumber, end_term, doubleet) = match environment {
        "eqnarray" => (
            "\\begin{eqnarray}\n",
            "& = &",
            "\\nonumber",
            "\n\\end{eqnarray}",
            true,
        ),
        "IEEEeqnarray" => (
            "\\begin{IEEEeqnarray}{rCl}\n",
            "& = &",
            "\\nonumber",
            "\n\\end{IEEEeqnarray}",
            true,
        ),
        "align*" => ("\\begin{align*}\n", "= &", "", "\n\\end{align*}", false),
        _ => {
            return Err(Error::InvalidArgument(format!(
                "Unknown environment: {environment}"
            )));
        }
    };
    let c = rhs.context();
    let mut out = head.to_string();
    let dots = if use_dots { "\\dots" } else { "" };
    let terms = crate::order::ordered_terms(rhs);
    let n = terms.len();
    let mut count = 1;
    for (i, term) in terms.into_iter().enumerate() {
        let mut term = term;
        let mut term_start = "";
        let mut term_end = String::new();
        let mut sign = "+";
        if count > terms_per_line {
            term_start = if doubleet { "& & " } else { "& " };
            count = 1;
        }
        if count == terms_per_line && i + 1 < n {
            term_end = format!("{dots}{nonumber}\\\\\n");
        }
        let first = crate::display::order::ordered_factors(&term)
            .into_iter()
            .next();
        if first.is_some_and(|f| f == c.int(-1)) {
            term = c.mul_(vec![term, c.int(-1)]);
            sign = "-";
        }
        if i == 0 {
            if sign == "+" {
                sign = "";
            }
            out += &format!(
                "{} {first_term}{sign} {} {term_end}",
                doprint(lhs)?,
                doprint(&term)?
            );
        } else {
            out += &format!("{term_start}{sign} {} {term_end}", doprint(&term)?);
        }
        count += 1;
    }
    out += end_term;
    Ok(out)
}
