//! Randomness host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Invoke only user-overridden random methods; None selects the shared
        /// engine implementation. Default stdlib algorithms are never callbacks.
        fn random_override(
            &self,
            source: &Value,
            method: &str,
            _args: Vec<Value>,
        ) -> Result<Option<Value>> {
            match source {
                Value::Random(_) | Value::Builtin("_stdlib_random" | "_sympy_random") => Ok(None),
                _ => Err(Error::Attribute(format!(
                    "'{}' object has no attribute '{method}'",
                    self.type_name(source)
                ))
                .into()),
            }
        }
        /// A range is runtime data for a user's sample override, not a sampler.
        fn random_sample_override(
            &self,
            source: &Value,
            _n: usize,
            _k: &Value,
        ) -> Result<Option<Value>> {
            self.random_override(source, "sample", vec![])
        }

        /// Create an independent stream. The host may decode seed data and
        /// runtime hashes, but seeding mathematics is always in the engine.
        fn random_new(&self, seed: &Value) -> Result<Value> {
            Ok(Value::Random(crate::random::new(seed)?))
        }

        /// Replace runtime state with engine-computed words/cache. This is a
        /// data service, not a callback to the runtime's seeding mathematics.
        fn random_set_state(&self, source: &Value, state: &dyn std::any::Any) -> Result<()> {
            crate::random::replace_state(source, state)
        }

        /// Bind primitive draws/cache to the actual runtime generator. Builtin
        /// `_stdlib_random` and `_sympy_random` refer to distinct global streams.
        fn random_source(&self, value: &Value) -> Result<crate::random::Source<'_>> {
            crate::random::source(value)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// `randint(a, b)` of SymPy's module generator (`sympy.core.random`,
        /// which `seed()` reseeds); natively the engine's own
        /// Python-compatible Mersenne Twister.
        fn randint(&self, a: &BigInt, b: &BigInt) -> Result<BigInt> {
            (crate::random::defaults().randint)(self.as_host(), a, b)
        }

        /// Acquire the stdlib singleton's primitive once, as shuffle/choice do.
        fn stdlib_index_rng(&self) -> Result<Box<dyn IndexRng + '_>> {
            Ok(crate::random::index_source(
                self.random_source(&Value::Builtin("_stdlib_random"))?,
            ))
        }

        /// `random._inst._randbelow(n)` from Python's stdlib singleton,
        /// distinct from SymPy's core.random stream. A C host may override it.
        fn stdlib_randbelow(&self, n: &BigInt) -> Result<BigInt> {
            (crate::random::defaults().stdlib_randbelow)(self.as_host(), n)
        }

        /// `randrange(n)` of the module generator. Kept distinct from randint
        /// so combinatorics preserves the host's callback and draw boundary.
        fn randrange(&self, n: &BigInt) -> Result<BigInt> {
            (crate::random::defaults().randrange)(self.as_host(), n)
        }
    };
}

pub(in super::super) use methods_1;
