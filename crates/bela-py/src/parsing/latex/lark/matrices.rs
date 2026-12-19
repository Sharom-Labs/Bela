//! Powers and the matrix rules: `\begin{pmatrix}...`, determinants,
//! traces, adjugates, and the transpose/adjoint superscripts (`^T`, `^H`,
//! primes and stars) that only a matrix base understands.
use super::*;

/// `tokens[1]`, which must be a matrix for `what`.
fn matrix_arg<'py>(cx: &Cx<'py>, t: &Args<'py>, what: &str) -> PyResult<Obj<'py>> {
    let arg = t.at(1)?;
    if !cx.is_matrix(&arg)? {
        return Err(cx.error(format!("Cannot take {what} of non-matrix."))?);
    }
    Ok(arg)
}

pub(super) fn rule<'py>(cx: &Cx<'py>, name: &str, t: &Args<'py>) -> PyResult<Obj<'py>> {
    match name {
        "adjugate" => matrix_arg(cx, t, "adjugate")?
            .call_method0("doit")?
            .call_method0("adjugate"),
        _ => unreachable!("matrix rule {name}"),
    }
}
