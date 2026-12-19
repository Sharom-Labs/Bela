//! Bound index formulas shared by the native vector and matrix carriers.
use super::*;

pub fn validate_vector_dimension(c: &Context, dim: &Expr) -> Result<Option<usize>> {
    let concrete = native_matrix::validate_shape(c, (dim, &c.one()))?;
    if ask(dim, Fact::Positive) != Some(true) {
        return Err(Error::Shape(
            "vector dimension must be provably positive".into(),
        ));
    }
    Ok(concrete.map(|(n, _)| n))
}

pub fn tabulate_vector(
    c: &Context,
    n: usize,
    f: impl FnMut(usize) -> Result<Expr>,
) -> Result<Expr> {
    valid_dimension(n)?;
    if n > components::MAX_ENTRIES {
        return Err(Error::Unsupported(
            "vector formula fallback needs a bounded concrete dimension".into(),
        ));
    }
    vector(c, (0..n).map(f).collect::<Result<_>>()?)
}

pub fn vector_from_formula(c: &Context, dim: &Expr, lambda: &Expr) -> Result<Expr> {
    let concrete = validate_vector_dimension(c, dim)?;
    let signature = c.lambda_signature(lambda)?;
    if !matches!(signature.args(), [i] if matches!(i.node(), Node::Symbol(_))) {
        return Err(Error::Type(
            "vector formula must take one scalar index".into(),
        ));
    }
    coordinate_scalar(c, &c.lambda_expr(lambda)?)?;
    if let Some(n) = concrete.filter(|&n| n <= components::MAX_ENTRIES) {
        return tabulate_vector(c, n, |i| evaluate(c, lambda, i));
    }
    Ok(make(
        c,
        Head::VectorFormula,
        vec![dim.clone(), lambda.clone()],
    ))
}

fn evaluate(c: &Context, lambda: &Expr, i: usize) -> Result<Expr> {
    let i = i64::try_from(i).map_err(|_| Error::Index("component index is too large".into()))?;
    let value = c.lambda_call1(lambda, &c.int(i))?;
    coordinate_scalar(c, &value)?;
    Ok(value)
}

pub(super) fn entry(c: &Context, n: &Expr, lambda: &Expr, i: usize) -> Result<Expr> {
    let i_expr =
        c.int(i64::try_from(i).map_err(|_| Error::Index("component index is too large".into()))?);
    let condition = c.relational(Compound::StrictGreaterThan, n, &i_expr)?;
    if condition == c.boolean(false) {
        return Err(Error::Index("component index is out of bounds".into()));
    }
    native_matrix::guard_entry(c, &evaluate(c, lambda, i)?, &condition)
}
