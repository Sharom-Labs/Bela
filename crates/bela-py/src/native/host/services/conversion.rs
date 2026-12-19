//! Conversion host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn raw_expression(&self, _ctx: &Context, value: &Value) -> Result<Expr, NativeError> {
            crate::core::sympify::raw_object::hold(&self.obj(value)?).map_err(py_err)
        }

        fn sympify(&self, ctx: &Context, v: &Value) -> Result<Value, NativeError> {
            conversion::sympify(self, ctx, v)
        }

        fn sympify_text(&self, v: &Value) -> Option<String> {
            conversion::sympify_text(self, v)
        }

        fn sympify_with(
            &self,
            ctx: &Context,
            v: &Value,
            opts: &bela_native::SympifyOptions,
        ) -> Result<Value, NativeError> {
            conversion::sympify_with(self, ctx, v, opts)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn try_convert(&self, _ctx: &Context, value: &Value) -> Result<Option<Expr>, NativeError> {
            crate::convert(&self.obj(value)?).map_err(py_err)
        }

        fn convert(&self, ctx: &Context, v: &Value) -> Result<Expr, NativeError> {
            conversion::convert(self, ctx, v)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn detach(&self, f: &mut (dyn FnMut() + Send)) {
            runtime::detach(self, f)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn try_sympify(
            &self,
            _ctx: &Context,
            v: &Value,
            strict: bool,
        ) -> Result<Option<Value>, NativeError> {
            conversion::try_sympify(self, _ctx, v, strict)
        }
    };
}

pub(in super::super) use methods_3;
