//! Comparison host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn runtime_equal(&self, a: &Value, b: &Value) -> Result<Option<Value>, NativeError> {
            self.obj(a)?
                .rich_compare(self.obj(b)?, pyo3::basic::CompareOp::Eq)
                .map(super::free_groups::raw)
                .map(Some)
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn hash_value(&self, value: &Value) -> Result<i64, NativeError> {
            inspection::hash_value(self, value)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn truthy(&self, v: &Value) -> Result<bool, NativeError> {
            conversion::truthy(self, v)
        }

        fn eq_bool(&self, v: &Value, b: bool) -> Result<bool, NativeError> {
            conversion::eq_bool(self, v, b)
        }

        fn eq_none(&self, v: &Value) -> Result<bool, NativeError> {
            conversion::eq_none(self, v)
        }

        fn same_object(&self, a: &Value, b: &Value) -> bool {
            inspection::same_object(self, a, b)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn strict_bool(&self, v: &Value, _name: &str) -> Result<bool, NativeError> {
            conversion::strict_bool(self, v, _name)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn compare(&self, op: &str, a: &Value, b: &Value) -> Result<bool, NativeError> {
            operators::compare(self, op, a, b)
        }

        fn rich_compare(&self, op: &str, a: &Value, b: &Value) -> Result<Value, NativeError> {
            let op = match op {
                "==" => pyo3::basic::CompareOp::Eq,
                "!=" => pyo3::basic::CompareOp::Ne,
                "<" => pyo3::basic::CompareOp::Lt,
                "<=" => pyo3::basic::CompareOp::Le,
                ">" => pyo3::basic::CompareOp::Gt,
                _ => pyo3::basic::CompareOp::Ge,
            };
            self.obj(a)?
                .rich_compare(self.obj(b)?, op)
                .map(super::free_groups::raw)
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn eq(&self, a: &Value, b: &Value) -> Result<bool, NativeError> {
            operators::eq(self, a, b)
        }
    };
}

pub(in super::super) use methods_5;
