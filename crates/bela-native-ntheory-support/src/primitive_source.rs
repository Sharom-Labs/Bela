//! Owner adapters over primitive capabilities, without a second source box.
use num_bigint::BigInt;
use bela_native_base::random::{PrimitiveSource, Source as PrimitiveBox};
use bela_native_base::{NativeError, Result};
use bela_ntheory::rng::RandomSource;

pub struct TypedSource<'a>(PrimitiveBox<'a>);
pub fn typed(source: PrimitiveBox<'_>) -> TypedSource<'_> {
    TypedSource(source)
}
impl RandomSource for TypedSource<'_> {
    type Error = NativeError;
    fn draw(&mut self) -> Result<f64> {
        self.0.draw()
    }
    fn bits(&mut self, k: u64) -> Result<BigInt> {
        self.0.bits(k)
    }
    fn index_bits(&mut self, k: u32) -> Result<usize> {
        self.0.index_bits(k)
    }
    fn index_below(&mut self, n: usize) -> Result<usize> {
        self.0.index_below(n)
    }
    fn below(&mut self, n: &BigInt) -> Result<BigInt> {
        self.0.below(n)
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>> {
        self.0.take_gaussian()
    }
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<()> {
        self.0.store_gaussian(value)
    }
}
impl<'a> std::ops::Deref for TypedSource<'a> {
    type Target = dyn RandomSource<Error = NativeError> + 'a;
    fn deref(&self) -> &Self::Target {
        self
    }
}
impl std::ops::DerefMut for TypedSource<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self
    }
}
struct Primitive<T>(T);
pub fn primitive<'a, T: RandomSource<Error = NativeError> + 'a>(source: T) -> PrimitiveBox<'a> {
    Box::new(Primitive(source))
}
impl<T: RandomSource<Error = NativeError>> PrimitiveSource for Primitive<T> {
    fn draw(&mut self) -> Result<f64> {
        self.0.draw()
    }
    fn bits(&mut self, k: u64) -> Result<BigInt> {
        self.0.bits(k)
    }
    fn index_bits(&mut self, k: u32) -> Result<usize> {
        self.0.index_bits(k)
    }
    fn index_below(&mut self, n: usize) -> Result<usize> {
        self.0.index_below(n)
    }
    fn below(&mut self, n: &BigInt) -> Result<BigInt> {
        self.0.below(n)
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>> {
        self.0.take_gaussian()
    }
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<()> {
        self.0.store_gaussian(value)
    }
}
