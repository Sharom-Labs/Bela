//! Raw DDM row/shape construction policy, before any coefficient conversion.

/// Neutral list, iteration and scalar-comparison protocols supplied by a caller.
pub trait DenseRowsHost {
    type Value;
    type Iter;
    type Error;

    fn is_list(&self, value: &Self::Value, exact: bool) -> Result<bool, Self::Error>;
    fn iter(&self, value: &Self::Value) -> Result<Self::Iter, Self::Error>;
    fn next(&self, iterator: &mut Self::Iter) -> Result<Option<Self::Value>, Self::Error>;
    fn unpack_pair(&self, shape: &Self::Value) -> Result<[Self::Value; 2], Self::Error>;
    fn len(&self, value: &Self::Value) -> Result<usize, Self::Error>;
    fn length_unequal(&self, length: usize, dimension: &Self::Value) -> Result<bool, Self::Error>;
    fn copy_list(&self, value: Self::Value) -> Result<Self::Value, Self::Error>;
}

#[derive(Debug, PartialEq)]
pub enum DenseRowsError<E> {
    Protocol(E),
    BadInput(&'static str),
}

impl<E> From<E> for DenseRowsError<E> {
    fn from(error: E) -> Self {
        Self::Protocol(error)
    }
}

pub struct DenseRowsPlan<T> {
    pub rows: Vec<T>,
    pub shape: [T; 2],
}

/// Validate row structure and compare lengths with the original dimensions.
/// Dimensions are metadata, not unsigned allocation sizes. In particular an
/// empty row list permits an arbitrary column dimension. Copy only after all
/// validation succeeds, preserving the constructor's error/effect ordering.
pub fn prepare_rows<H: DenseRowsHost>(
    host: &H,
    rows: &H::Value,
    shape: &H::Value,
) -> Result<DenseRowsPlan<H::Value>, DenseRowsError<H::Error>> {
    if !host.is_list(rows, false)? {
        return Err(DenseRowsError::BadInput("rowslist must be a list of lists"));
    }
    let mut check = host.iter(rows)?;
    while let Some(row) = host.next(&mut check)? {
        if !host.is_list(&row, true)? {
            return Err(DenseRowsError::BadInput("rowslist must be a list of lists"));
        }
    }
    let dimensions = host.unpack_pair(shape)?;
    if host.length_unequal(host.len(rows)?, &dimensions[0])? {
        return Err(DenseRowsError::BadInput("Inconsistent row-list/shape"));
    }
    let mut check = host.iter(rows)?;
    while let Some(row) = host.next(&mut check)? {
        if host.length_unequal(host.len(&row)?, &dimensions[1])? {
            return Err(DenseRowsError::BadInput("Inconsistent row-list/shape"));
        }
    }
    let mut check = host.iter(rows)?;
    let mut copies = vec![];
    while let Some(row) = host.next(&mut check)? {
        copies.push(host.copy_list(row)?);
    }
    Ok(DenseRowsPlan {
        rows: copies,
        shape: dimensions,
    })
}

#[cfg(test)]
#[path = "construction/construction_tests.rs"]
mod construction_tests;
