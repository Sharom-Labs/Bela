//! Arrays host services, expanded at the host declaration.

macro_rules! methods_1 {
    () => {
        /// A user-defined array class requires observable constructor dispatch.
        fn has_array_constructor(&self, _source: &Value) -> bool {
            false
        }

        /// Whether an array member is supplied by user runtime code rather than
        /// the built-in array shell. No mathematical decision lives in this hook.
        fn array_member_override(&self, _source: &Value, _name: &str) -> bool {
            false
        }

        /// Runtime operator.methodcaller, used when a user constructor consumes a
        /// lazy derivative mapping. Default native construction needs no callable.
        fn method_caller(&self, _name: &str, _args: Vec<Value>) -> Result<Value> {
            Err(Error::Unsupported("runtime methodcaller".into()).into())
        }

        /// Runtime `type(source)(data, shape)`, only for an actual user class.
        fn construct_array(&self, _source: &Value, _data: Value, _shape: Value) -> Result<Value> {
            Err(Error::Unsupported("host array constructor".into()).into())
        }

        /// Runtime builtin map. The common kernel supplies the flattened iterator;
        /// the runtime owns callable identity and lazy consumption by user code.
        fn mapping(&self, _function: &Value, _iterator: Value) -> Result<Value> {
            Err(Error::Unsupported("host mapping iterator".into()).into())
        }

        /// A mapping callback whose returned object identity must survive storage.
        fn array_callback(&self, f: &Value, args: Vec<Value>) -> Result<Value> {
            self.call(f, args)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Whether a host object (or an expression of a host-defined class) is
        /// a `MatrixBase`, `MatrixExpr` or `NDimArray` (an array type of
        /// `_derivative_dispatch`); natively explicit matrices are found by
        /// the callers.
        fn is_array_object(&self, _v: &Value) -> bool {
            false
        }
    };
}

pub(in super::super) use methods_2;
