//! Kernel shape metadata; symbolic algorithms supply their shape through ExtFamily.
use crate::Node;
use crate::{Expr, Result};

pub fn shape_attr(e: &Expr) -> Result<crate::ext::ShapeAttr> {
    if let Some(family) = crate::ext::head(e).map(|h| crate::ext::family(h.family))
        && let Some(result) = family.shape(e)
    {
        return result;
    }
    if let Some(crate::indexed::Kind::Base | crate::indexed::Kind::Indexed) =
        crate::indexed::kind(e)
    {
        return Ok(Some(crate::indexed::shape(e)?.map(|s| s.args().to_vec())));
    }
    Ok(explicit_array_shape(e).map(Some))
}

pub fn matrix_shape(e: &Expr) -> Result<(Expr, Expr)> {
    if let Some(Some(shape)) = shape_attr(e)?
        && shape.len() == 2
    {
        return Ok((shape[0].clone(), shape[1].clone()));
    }
    Err(crate::Error::Attribute(format!(
        "'{}' object has no attribute 'shape'",
        crate::order::class_name(e)
    )))
}

pub fn check_dim(dim: &Expr) -> Result<()> {
    use crate::assume::{Fact, ask};
    let float = matches!(dim.as_number(), Some(crate::Number::Float(_)));
    if float || ask(dim, Fact::Integer) == Some(false) || ask(dim, Fact::Nonnegative) == Some(false)
    {
        return Err(crate::Error::InvalidArgument(format!(
            "The dimension specification {dim} should be a nonnegative integer."
        )));
    }
    Ok(())
}

pub fn explicit_array_shape(e: &Expr) -> Option<Vec<Expr>> {
    match e.node() {
        Node::Opaque(c, a) if is_explicit_array_class(c.name()) && a.len() == 2 => {
            Some(a[1].args().to_vec())
        }
        _ => None,
    }
}

/// Whether `name` is an immutable explicit array class.
pub fn is_explicit_array_class(name: &str) -> bool {
    matches!(
        name,
        "ImmutableDenseNDimArray" | "ImmutableSparseNDimArray" | "Array"
    )
}
