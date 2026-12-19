use super::*;
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq)]
enum V {
    List(Vec<V>),
    Number(i64),
}
#[derive(Default)]
struct Host {
    shape_reads: Cell<usize>,
    copies: Cell<usize>,
}
impl DenseRowsHost for Host {
    type Value = V;
    type Iter = std::vec::IntoIter<V>;
    type Error = &'static str;
    fn is_list(&self, value: &V, _: bool) -> Result<bool, Self::Error> {
        Ok(matches!(value, V::List(_)))
    }
    fn iter(&self, value: &V) -> Result<Self::Iter, Self::Error> {
        match value {
            V::List(values) => Ok(values.clone().into_iter()),
            _ => Err("not iterable"),
        }
    }
    fn next(&self, iterator: &mut Self::Iter) -> Result<Option<V>, Self::Error> {
        Ok(iterator.next())
    }
    fn unpack_pair(&self, shape: &V) -> Result<[V; 2], Self::Error> {
        self.shape_reads.set(self.shape_reads.get() + 1);
        match shape {
            V::List(values) if values.len() == 2 => Ok([values[0].clone(), values[1].clone()]),
            _ => Err("not a pair"),
        }
    }
    fn len(&self, value: &V) -> Result<usize, Self::Error> {
        match value {
            V::List(values) => Ok(values.len()),
            _ => Err("not a list"),
        }
    }
    fn length_unequal(&self, length: usize, dimension: &V) -> Result<bool, Self::Error> {
        match dimension {
            V::Number(number) => Ok(length as i64 != *number),
            _ => Err("not a number"),
        }
    }
    fn copy_list(&self, value: V) -> Result<V, Self::Error> {
        self.copies.set(self.copies.get() + 1);
        Ok(value)
    }
}
fn shape(rows: i64, cols: i64) -> V {
    V::List(vec![V::Number(rows), V::Number(cols)])
}

#[test]
fn invalid_rows_are_rejected_before_shape_access() {
    for rows in [V::Number(0), V::List(vec![V::Number(1)])] {
        let host = Host::default();
        assert!(matches!(
            prepare_rows(&host, &rows, &V::Number(0)),
            Err(DenseRowsError::BadInput("rowslist must be a list of lists"))
        ));
        assert_eq!(host.shape_reads.get(), 0);
        assert_eq!(host.copies.get(), 0);
    }
}

#[test]
fn negative_columns_on_nonempty_rows_fail_without_copying() {
    let host = Host::default();
    let rows = V::List(vec![V::List(vec![])]);
    assert!(matches!(
        prepare_rows(&host, &rows, &shape(1, -1)),
        Err(DenseRowsError::BadInput("Inconsistent row-list/shape"))
    ));
    assert_eq!(host.copies.get(), 0);
}

#[test]
fn empty_rows_retain_negative_column_metadata() {
    let host = Host::default();
    let plan = prepare_rows(&host, &V::List(vec![]), &shape(0, -1)).unwrap();
    assert!(plan.rows.is_empty());
    assert_eq!(plan.shape, [V::Number(0), V::Number(-1)]);
}
