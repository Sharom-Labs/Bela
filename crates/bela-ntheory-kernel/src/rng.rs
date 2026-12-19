//! Python's `random.Random`: the Mersenne Twister seeded the way
//! `Random.seed(int)` seeds it, with `getrandbits` and `randint`. SymPy's
//! `_randint(seed)` draws from it, so the randomized algorithms (Pollard
//! rho, ECM, the quadratic sieve) take the same steps as SymPy's.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{Signed as _, Zero as _};

const N: usize = 624;
const M: usize = 397;

#[derive(Debug)]
pub struct RandomAllocationError;

#[derive(Clone, Debug)]
pub struct PyRandom {
    mt: [u32; N],
    index: usize,
    gauss_next: Option<f64>,
}

impl PyRandom {
    /// `random.Random(seed)` for an integer seed.
    pub fn new(seed: &BigInt) -> PyRandom {
        let mut key: Vec<u32> = seed.abs().to_u32_digits().1;
        if key.is_empty() {
            key.push(0);
        }
        let mut r = PyRandom {
            mt: [0; N],
            index: N,
            gauss_next: None,
        };
        r.init_by_array(&key);
        r
    }

    /// CPython's version-2 string/bytes seed: int.from_bytes(a + sha512(a)).
    /// Strings use UTF-8, not Unicode code points.
    pub fn from_bytes(seed: &[u8]) -> PyRandom {
        use sha2::{Digest, Sha512};
        let mut bytes = Vec::with_capacity(seed.len() + 64);
        bytes.extend_from_slice(seed);
        bytes.extend_from_slice(&Sha512::digest(seed));
        Self::new(&BigInt::from_bytes_be(Sign::Plus, &bytes))
    }

    /// A fresh independent stream, seeded from the OS (not a time-based
    /// fallback or a deterministic zero seed).
    pub fn from_entropy() -> crate::NResult<PyRandom> {
        let mut seed = [0u8; N * 4];
        getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
        Ok(Self::new(&BigInt::from_bytes_le(Sign::Plus, &seed)))
    }

    /// The complete CPython v3 state, including its cached Gaussian draw.
    pub fn state(&self) -> ([u32; N], usize, Option<f64>) {
        (self.mt, self.index, self.gauss_next)
    }

    pub fn set_state(
        &mut self,
        mt: [u32; N],
        index: usize,
        gaussian: Option<f64>,
    ) -> crate::NResult<()> {
        if index > N {
            return Err("invalid state".into());
        }
        self.mt = mt;
        self.index = index;
        self.gauss_next = gaussian;
        Ok(())
    }

    pub fn from_u64(seed: u64) -> PyRandom {
        PyRandom::new(&BigInt::from(seed))
    }

    fn init_genrand(&mut self, s: u32) {
        self.mt[0] = s;
        for i in 1..N {
            let prev = self.mt[i - 1];
            self.mt[i] = 1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19650218);
        let (mut i, mut j) = (1usize, 0usize);
        let mut k = N.max(key.len());
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1664525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        k = N - 1;
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1566083941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x8000_0000;
        self.index = N;
    }

    fn next_u32(&mut self) -> u32 {
        if self.index >= N {
            for kk in 0..N {
                let y = (self.mt[kk] & 0x8000_0000) | (self.mt[(kk + 1) % N] & 0x7fff_ffff);
                let mag = if y & 1 == 1 { 0x9908_b0df } else { 0 };
                self.mt[kk] = self.mt[(kk + M) % N] ^ (y >> 1) ^ mag;
            }
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// `getrandbits(k)`.
    pub fn getrandbits(&mut self, k: u64) -> BigInt {
        self.try_getrandbits(k).expect("random bit allocation")
    }

    /// Fallible allocation before drawing, so a failure leaves state intact.
    pub fn try_getrandbits(&mut self, k: u64) -> Result<BigInt, RandomAllocationError> {
        if k == 0 {
            return Ok(BigInt::zero());
        }
        if k <= 64 {
            return Ok(BigInt::from(self.word_bits(k as u32)));
        }
        let words = usize::try_from(k.div_ceil(32)).map_err(|_| RandomAllocationError)?;
        let mut ws = Vec::new();
        ws.try_reserve_exact(words)
            .map_err(|_| RandomAllocationError)?;
        let mut left = k;
        for _ in 0..words {
            let mut r = self.next_u32();
            if left < 32 {
                r >>= 32 - left;
            }
            ws.push(r);
            left = left.saturating_sub(32);
        }
        Ok(BigInt::from_biguint(Sign::Plus, BigUint::new(ws)))
    }

    fn word_bits(&mut self, k: u32) -> u64 {
        if k == 0 {
            0
        } else if k <= 32 {
            u64::from(self.next_u32() >> (32 - k))
        } else {
            let low = u64::from(self.next_u32());
            let high = u64::from(self.next_u32() >> (64 - k));
            low | (high << 32)
        }
    }

    /// `random()`: a float in `[0, 1)` with 53 random bits.
    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67108864.0 + b) / 9007199254740992.0
    }

    /// `uniform(a, b)`.
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random()
    }

    /// `_randbelow(n)` for `n > 0`.
    pub fn randbelow(&mut self, n: &BigInt) -> BigInt {
        let k = n.bits();
        let mut r = self.getrandbits(k);
        while r >= *n {
            r = self.getrandbits(k);
        }
        r
    }

    /// `randint(a, b)`: uniform in `[a, b]` (`a <= b`).
    pub fn randint(&mut self, a: &BigInt, b: &BigInt) -> BigInt {
        let width: BigInt = b - a + 1;
        a + self.randbelow(&width)
    }

    /// `randint` on machine integers.
    pub fn randint_i64(&mut self, a: i64, b: i64) -> i64 {
        use num_traits::ToPrimitive as _;
        self.randint(&BigInt::from(a), &BigInt::from(b))
            .to_i64()
            .unwrap_or(a)
    }
}

#[cfg(test)]
#[path = "rng/tests.rs"]
mod tests;

/// Primitive runtime stream services. Algorithms below are shared by native
/// streams and Python's *actual* Random objects; adapters supply draws/cache,
/// never a second implementation of sampling or distribution mathematics.
pub trait RandomSource {
    type Error;
    fn draw(&mut self) -> Result<f64, Self::Error>;
    fn bits(&mut self, k: u64) -> Result<BigInt, Self::Error>;
    fn take_gaussian(&mut self) -> Result<Option<f64>, Self::Error>;
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<(), Self::Error>;

    /// Machine-word primitives avoid BigInt allocation on every index draw.
    /// Like bits/below, providers must respect their nonnegative bounds.
    fn index_bits(&mut self, k: u32) -> Result<usize, Self::Error> {
        use num_traits::ToPrimitive;
        self.bits(u64::from(k))
            .map(|n| n.to_usize().expect("bounded word bits"))
    }
    fn index_below(&mut self, n: usize) -> Result<usize, Self::Error> {
        use num_traits::ToPrimitive;
        self.below(&BigInt::from(n))
            .map(|v| v.to_usize().expect("bounded index"))
    }

    /// CPython's rejection sampler. Precondition: n > 0.
    fn below(&mut self, n: &BigInt) -> Result<BigInt, Self::Error> {
        source_below(self, n)
    }

    fn uniform(&mut self, a: f64, b: f64) -> Result<f64, Self::Error> {
        Ok(a + (b - a) * self.draw()?)
    }

    fn gauss(&mut self, mu: f64, sigma: f64) -> Result<f64, Self::Error> {
        let z = match self.take_gaussian()? {
            Some(z) => z,
            None => {
                let x2pi = self.draw()? * std::f64::consts::TAU;
                let g2rad = (-2.0 * (1.0 - self.draw()?).ln()).sqrt();
                self.store_gaussian(Some(x2pi.sin() * g2rad))?;
                x2pi.cos() * g2rad
            }
        };
        Ok(mu + z * sigma)
    }

    fn normalvariate(&mut self, mu: f64, sigma: f64) -> Result<f64, Self::Error> {
        let magic = 4.0 * (-0.5_f64).exp() / 2.0_f64.sqrt();
        loop {
            let u1 = self.draw()?;
            let u2 = 1.0 - self.draw()?;
            let z = magic * (u1 - 0.5) / u2;
            if z * z / 4.0 <= -u2.ln() {
                return Ok(mu + z * sigma);
            }
        }
    }

    /// Indices in the exact selection order of Random.sample. The caller
    /// checks k <= n before drawing; no iteration order of the set is used.
    fn sample_indices(&mut self, n: usize, k: usize) -> Result<Vec<usize>, Self::Error> {
        let mut result = Vec::with_capacity(k);
        let mut setsize = 21u128;
        if k > 5 {
            let exponent = (((k as u128 * 3) as f64).ln() / 4.0_f64.ln()).ceil() as u32;
            setsize += 4u128.saturating_pow(exponent);
        }
        if n as u128 <= setsize {
            let mut pool: Vec<usize> = (0..n).collect();
            for i in 0..k {
                let j = self.index_below(n - i)?;
                result.push(pool[j]);
                pool[j] = pool[n - i - 1];
            }
        } else {
            let mut selected = std::collections::HashSet::with_capacity(k);
            for _ in 0..k {
                loop {
                    let j = self.index_below(n)?;
                    if selected.insert(j) {
                        result.push(j);
                        break;
                    }
                }
            }
        }
        Ok(result)
    }

    fn shuffle_indices(&mut self, indices: &mut [usize]) -> Result<(), Self::Error> {
        for i in (1..indices.len()).rev() {
            let j = self.index_below(i + 1)?;
            indices.swap(i, j);
        }
        Ok(())
    }
}

impl RandomSource for PyRandom {
    type Error = std::convert::Infallible;
    fn draw(&mut self) -> Result<f64, Self::Error> {
        Ok(self.random())
    }
    fn bits(&mut self, k: u64) -> Result<BigInt, Self::Error> {
        Ok(self.getrandbits(k))
    }
    fn index_bits(&mut self, k: u32) -> Result<usize, Self::Error> {
        Ok(self.word_bits(k) as usize)
    }
    fn index_below(&mut self, n: usize) -> Result<usize, Self::Error> {
        source_below_index(self, n)
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>, Self::Error> {
        Ok(self.gauss_next.take())
    }
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<(), Self::Error> {
        self.gauss_next = value;
        Ok(())
    }
}

/// Cardinality of a range, retaining arbitrarily large endpoints and steps.
/// Validation precedes every draw, so errors leave the stream unchanged.
pub fn range_length(start: &BigInt, stop: &BigInt, step: &BigInt) -> crate::NResult<BigInt> {
    use num_integer::Integer;
    if step.is_zero() {
        return Err("zero step for randrange()".into());
    }
    let width = stop - start;
    if step == &BigInt::from(1) && width <= BigInt::zero() {
        return Err(format!("empty range in randrange({start}, {stop})"));
    }
    let n = if step.is_positive() {
        (&width + step - BigInt::from(1)).div_floor(step)
    } else {
        (&width + step + BigInt::from(1)).div_floor(step)
    };
    if n <= BigInt::zero() {
        return Err("empty range for randrange()".into());
    }
    Ok(n)
}

#[cfg(test)]
mod cpython_vectors;

/// Shared rejection sampler, also available to runtime sources that dispatch
/// user-overridden `_randbelow` methods before falling back to this algorithm.
pub fn source_below<S: RandomSource + ?Sized>(
    source: &mut S,
    n: &BigInt,
) -> Result<BigInt, S::Error> {
    use num_traits::ToPrimitive;
    if let Some(n) = n.to_usize() {
        return source_below_index(source, n).map(BigInt::from);
    }
    let k = n.bits();
    loop {
        let r = source.bits(k)?;
        if r < *n {
            return Ok(r);
        }
    }
}

/// The same rejection mathematics on a machine-sized population.
pub fn source_below_index<S: RandomSource + ?Sized>(
    source: &mut S,
    n: usize,
) -> Result<usize, S::Error> {
    debug_assert!(n > 0);
    let k = usize::BITS - n.leading_zeros();
    loop {
        let r = source.index_bits(k)?;
        if r < n {
            return Ok(r);
        }
    }
}
