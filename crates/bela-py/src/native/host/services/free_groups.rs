//! Free_groups host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn is_free_group_word(
            &self,
            value: &Value,
            _native: &'static bela_native::payload::CapabilitySpec,
        ) -> Result<bool, NativeError> {
            inspection::is_free_group_word(self, value)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn free_group_class_name(&self, cls: &Value) -> Result<Value, NativeError> {
            collections::free_group_class_name(self, cls)
        }

        fn construct_free_group(
            &self,
            _ctx: &bela_native::Ctx<'_>,
            symbols: Value,
        ) -> Result<Value, NativeError> {
            collections::construct_free_group(self, _ctx, symbols)
        }

        fn make_free_group(
            &self,
            cls: &Value,
            group: Value,
            _native: &'static bela_native::payload::CapabilitySpec,
        ) -> Result<Value, NativeError> {
            collections::make_free_group(self, cls, group)
        }

        fn free_group_symbols(&self, group: &Value) -> Result<Value, NativeError> {
            collections::free_group_symbols(self, group)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn free_group_generators(&self, group: &Value) -> Result<Value, NativeError> {
            collections::free_group_generators(self, group)
        }
    };
}

pub(in super::super) use methods_2;
