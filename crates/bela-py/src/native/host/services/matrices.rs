//! Matrices host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        pub(super) fn is_explicit_matrix(&self, v: &Value) -> bool {
            inspection::is_explicit_matrix(self, v)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        pub(super) fn matrix_native_getitem(&self, value: &Value) -> bool {
            let Some(original) = super::MATRIX_GETITEM.get(self.py) else {
                return false;
            };
            self.obj(value)
                .and_then(|o| o.get_type().getattr("__getitem__").map_err(py_err))
                .is_ok_and(|m| m.is(original.bind(self.py)))
        }
        pub(super) fn matrix_dimensions(&self, v: &Value) -> Result<(usize, usize), NativeError> {
            matrices::matrix_dimensions(self, v)
        }

        pub(super) fn matrix(&self, v: &Value) -> Result<Matrix, NativeError> {
            matrices::matrix(self, v)
        }

        pub(super) fn matrix_is_sparse(&self, v: &Value) -> bool {
            matrices::matrix_is_sparse(self, v)
        }

        pub(super) fn matrix_domain_rep(&self, v: &Value) -> Result<bool, NativeError> {
            matrices::matrix_domain_rep(self, v)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn matrix_rep_metadata(
            &self,
            v: &Value,
        ) -> Result<Option<(usize, usize, bool)>, NativeError> {
            polys::matrix_rep_metadata(self, v)
        }

        fn matrix_rep_entry(
            &self,
            v: &Value,
            i: usize,
            j: usize,
        ) -> Result<Option<Value>, NativeError> {
            polys::matrix_rep_entry(self, v, i, j)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        pub(super) fn matrix_items(
            &self,
            v: &Value,
        ) -> Result<Option<bela_native::MatrixItems>, NativeError> {
            matrices::matrix_items(self, v)
        }

        pub(super) fn matrix_cells(
            &self,
            v: &Value,
        ) -> Result<Option<(usize, usize, Vec<Value>)>, NativeError> {
            matrices::matrix_cells(self, v)
        }

        pub(super) fn matrix_setitem(
            &self,
            v: &Value,
            i: usize,
            j: usize,
            value: Value,
        ) -> Result<(), NativeError> {
            matrices::matrix_setitem(self, v, i, j, value)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        pub(super) fn matrix_like(
            &self,
            _ctx: &Context,
            like: &Value,
            m: Matrix,
        ) -> Result<Value, NativeError> {
            matrices::matrix_like(self, _ctx, like, m)
        }

        pub(super) fn class_matrix(
            &self,
            _ctx: &Context,
            cls: &Value,
            m: Matrix,
        ) -> Result<Value, NativeError> {
            matrices::class_matrix(self, _ctx, cls, m)
        }

        pub(super) fn matrix_classof(
            &self,
            _ctx: &Context,
            a: &Value,
            b: &Value,
            m: Matrix,
        ) -> Result<Value, NativeError> {
            matrices::matrix_classof(self, _ctx, a, b, m)
        }
    };
}

pub(in super::super) use methods_4;
