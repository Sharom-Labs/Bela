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
    () => {
        /// SymPy's `pollute(names, values)`: bind the names in the caller's
        /// global namespace (`vring`); a host without one ignores it.
        fn pollute(&self, _names: &[String], _values: Vec<Value>) -> Result<()> {
            Ok(())
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {};
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// SymPy's `factor_cache` (`sympy.ntheory.factor_`, a module global a
        /// user can resize or fill): the hooks the engine's factorizations
        /// read and fill while an `ntheory` kernel runs; natively none (the
        /// cache only memoizes).
        fn factor_hooks(&self) -> Option<Box<dyn crate::owned_scope::Scope>> {
            None
        }
    };
}

pub(in super::super) use methods_5;
