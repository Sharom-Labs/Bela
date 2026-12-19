//! The scalar formulas of a transform applied to symbolic coordinates: one
//! formula per output coordinate for points, vectors and normals. They come
//! from the same application as `T(x)`, so a numeric function compiled from
//! them agrees with symbolic evaluation, and a composed chain is one set of
//! formulas. Hole guards are dropped: evaluation at a hole gives whatever
//! the arithmetic gives (a division by zero, a NaN).
use super::*;
use bela_core::ext::families::VECTOR_CORE;
use bela_core::hash::ExprMap;

/// Output coordinates as formulas in `coordinates`.
pub struct NumericKernel {
    pub coordinates: Vec<Expr>,
    pub points: Vec<Expr>,
    pub vectors: Vec<Expr>,
    pub normals: Vec<Expr>,
}

fn guards(e: &Expr, found: &mut ExprMap<Expr>) {
    let mut stack = vec![e.clone()];
    let mut seen = std::collections::HashSet::new();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        let value = match parts(&e) {
            Some((Head::RotationScalarGuard, [value, ..])) => Some(value),
            _ => match bela_matrix::native::parts(&e) {
                Some((bela_matrix::native::Head::MatrixEntryGuard, [value, ..])) => Some(value),
                _ => None,
            },
        };
        if let Some(value) = value {
            found.insert(e.clone(), value.clone());
            stack.push(value.clone());
        } else {
            stack.extend(e.args().iter().cloned());
        }
    }
}

fn without_guards(xs: Vec<Expr>) -> Result<Vec<Expr>> {
    // Each pass removes the outermost guards; a guard may sit in the value
    // of another, so repeat until none is left.
    let mut xs = xs;
    loop {
        let mut found = ExprMap::default();
        for x in &xs {
            guards(x, &mut found);
        }
        if found.is_empty() {
            return Ok(xs);
        }
        xs = bela_core::subs::xreplace(&xs, &found)?;
    }
}

fn spatial(e: &Expr) -> bool {
    let mut stack = vec![e.clone()];
    let mut seen = std::collections::HashSet::new();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        if matches!(e.node(), Node::Compound(Compound::Ext(h), _) if h.family == VECTOR_CORE) {
            return true;
        }
        stack.extend(e.args().iter().cloned());
    }
    false
}

fn formulas(c: &Context, value: Expr) -> Result<Vec<Expr>> {
    let xs = without_guards(components(c, &value)?)?;
    if xs.iter().any(spatial) {
        return Err(Error::InvalidArgument(
            "numeric_function() needs a transform with explicit entries; \
             substitute a value for each abstract rotation or pose first"
                .into(),
        ));
    }
    Ok(xs)
}

/// The transform applied to points, vectors and normals with coordinates
/// that are fresh real symbols, in the standard frame.
pub fn numeric_kernel(c: &Context, t: &Expr) -> Result<NumericKernel> {
    let applier = Applier::new(c, t)?;
    let coordinates: Vec<Expr> = (0..applier.dimension())
        .map(|i| c.real_dummy(&format!("x{i}")))
        .collect();
    let direction = vector(c, coordinates.clone())?;
    Ok(NumericKernel {
        points: formulas(c, applier.apply(&point(c, coordinates.clone())?)?)?,
        vectors: formulas(c, applier.apply(&direction)?)?,
        normals: formulas(c, applier.apply(&covector(c, &direction)?)?)?,
        coordinates,
    })
}
