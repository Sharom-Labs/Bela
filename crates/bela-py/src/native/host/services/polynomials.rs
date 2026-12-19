//! Polynomials host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {};
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {};
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {};
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {};
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {};
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn pollute(&self, names: &[String], values: Vec<Value>) -> Result<(), NativeError> {
            runtime::pollute(self, names, values)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn factor_hooks(&self) -> Option<Box<dyn bela_native::owned_scope::Scope>> {
            runtime::factor_hooks(self)
        }
    };
}

pub(in super::super) use methods_6;
