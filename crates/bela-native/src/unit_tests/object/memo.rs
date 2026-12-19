//! Public cache clearing needs the full core operation owner, not base.
pub use bela_native_base::object::memo::*;

mod tests {
    use super::*;
    use crate::{Ctx, NativeHost, Value};

    #[test]
    fn public_cache_clear_releases_registered_cache_entries() {
        let c = Ctx::new(bela_core::Context::global(), &NativeHost);
        let cache = registered(2);
        cache.call(&c, Value::int(1), || Ok(Value::None)).unwrap();
        let op = &crate::ops::core::CLEAR_CACHE;
        let args = crate::bind(op, vec![], Vec::<(String, Value)>::new()).unwrap();
        op.run(&c, &args).unwrap();
        assert_eq!(cache.info().currsize, 0);
        assert_eq!(cache.info().misses, 0);
    }
}
