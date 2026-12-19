//! Polynomial-matrix shell services; explicit matrix policy belongs to its owner.

macro_rules! methods_2 {
    () => {};
}

pub(in super::super) use methods_2;

macro_rules! methods_n16 {
    () => {
        /// The representation of a host `DomainMatrix` object; None for any
        /// other value.
        /// Matrix shell metadata without traversing its coefficients.
        fn matrix_rep_metadata(&self, v: &Value) -> Result<Option<(usize, usize, bool)>> {
            let crate::payload::Attempt::Handled(out) =
                crate::context::host::value_service(self.as_host(), v, "matrix_rep_metadata", &[])?
            else {
                return Ok(None);
            };
            if matches!(out, Value::None) {
                return Ok(None);
            }
            let Value::Tuple(items) = out else {
                panic!("matrix metadata schema")
            };
            Ok(Some((
                items[0].as_int().unwrap().to_i64().unwrap() as usize,
                items[1].as_int().unwrap().to_i64().unwrap() as usize,
                matches!(items[2], Value::Bool(true)),
            )))
        }
        /// A single normalized entry, preserving the host coefficient object.
        fn matrix_rep_entry(&self, v: &Value, i: usize, j: usize) -> Result<Option<Value>> {
            let crate::payload::Attempt::Handled(out) = crate::context::host::value_service(
                self.as_host(),
                v,
                "matrix_rep_entry",
                &[Value::int(i as i64), Value::int(j as i64)],
            )?
            else {
                return Ok(None);
            };
            if matches!(out, Value::None) {
                return Ok(None);
            }
            Ok(Some(out))
        }
    };
}
pub(in super::super) use methods_n16;
