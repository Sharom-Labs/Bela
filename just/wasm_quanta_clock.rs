//! Emscripten backend for the locked quanta 0.12.6 source (wheel build only).

#[derive(Clone, Copy, Debug, Default)]
pub struct Monotonic;

impl Monotonic {
    pub fn now(self) -> u64 {
        unsafe extern "C" {
            fn emscripten_get_now() -> f64;
        }
        // SAFETY: Emscripten supplies this no-argument monotonic clock in ms.
        (unsafe { emscripten_get_now() } * 1_000_000.0) as u64
    }
}
