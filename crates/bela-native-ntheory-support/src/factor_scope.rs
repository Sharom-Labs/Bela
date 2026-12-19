//! Typed factor-cache ownership without adding a second per-call allocation.
use num_bigint::BigInt;
use std::any::Any;
use bela_native_base::owned_scope::Scope;
use bela_ntheory::factor::Hooks;
const KEY: &str = "ntheory.factor-cache/v1";
struct Owned<H>(H);
struct Schema {
    into_hooks: fn(Box<dyn Scope>) -> Box<dyn Hooks>,
}
impl<H: Hooks + 'static> Owned<H> {
    const SCHEMA: Schema = Schema {
        into_hooks: |scope| {
            let owned = scope
                .into_any()
                .downcast::<Self>()
                .expect("matching factor scope schema");
            owned
        },
    };
}
impl<H: Hooks + 'static> Scope for Owned<H> {
    fn key(&self) -> &'static str {
        KEY
    }
    fn schema(&self) -> &'static dyn Any {
        &Self::SCHEMA
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
    fn run(self: Box<Self>, body: &mut dyn FnMut()) {
        bela_ntheory::factor::with_hooks(self, body)
    }
}
impl<H: Hooks> Hooks for Owned<H> {
    fn cache_get(&mut self, n: &BigInt) -> Option<BigInt> {
        self.0.cache_get(n)
    }
    fn cache_set(&mut self, n: &BigInt, p: &BigInt) {
        self.0.cache_set(n, p)
    }
    fn cache_add(&mut self, n: &BigInt, factors: &[BigInt]) {
        self.0.cache_add(n, factors)
    }
    fn print(&mut self, line: String) {
        self.0.print(line)
    }
}
pub fn scope<H: Hooks + 'static>(hooks: H) -> Box<dyn Scope> {
    Box::new(Owned(hooks))
}
pub fn hooks(scope: Box<dyn Scope>) -> Box<dyn Hooks> {
    assert_eq!(scope.key(), KEY, "factor scope owner");
    let extract = scope
        .schema()
        .downcast_ref::<Schema>()
        .expect("factor scope schema")
        .into_hooks;
    extract(scope)
}
