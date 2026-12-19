//! SymPy's `Sieve` object (`sympy.ntheory.generate.Sieve`): the growing
//! prime, totient and Mobius tables, step for step as SymPy's methods
//! change them, so the state a caller can observe (`_list`, `_tlist`,
//! `_mlist`, and how far `primerange` finds the sieve grown) is SymPy's.
//!
//! The generator methods (`totientrange`, `mobiusrange`) update the
//! tables while they yield; [`TotientRange`] and [`MobiusRange`] are their
//! bodies as resumable state machines over a shared [`Sieve`], so an
//! abandoned generator leaves the tables as SymPy's would.

/// An error of a sieve method: SymPy's exception kind and message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SieveError {
    /// `IndexError` (an array index past a table a caller shrank).
    Index(String),
    /// `OverflowError` (a value an `array('L')` cannot hold).
    Overflow(String),
}

fn index_error() -> SieveError {
    SieveError::Index("array index out of range".into())
}

/// SymPy's initial tables (`_n == 6`).
const PRIMES: [u64; 6] = [2, 3, 5, 7, 11, 13];
const TOTIENTS: [u64; 6] = [0, 1, 1, 2, 2, 4];
const MOBIUS: [i32; 6] = [0, 1, -1, -1, 0, -1];

/// A `Sieve`'s tables (`_list`, `_tlist`, `_mlist`) and `sieve_interval`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sieve {
    /// `_n`: the length of the initial tables (what `_reset` keeps).
    pub n: usize,
    pub list: Vec<u64>,
    pub tlist: Vec<u64>,
    pub mlist: Vec<i32>,
    /// `sieve_interval`: the block size of `_primerange`.
    pub interval: u64,
}

impl Default for Sieve {
    fn default() -> Self {
        Sieve::new(1_000_000)
    }
}

/// `bisect.bisect_right(xs, x)`.
fn bisect_right(xs: &[u64], x: u128) -> usize {
    xs.partition_point(|&p| u128::from(p) <= x)
}

/// `bisect.bisect_left(xs, x)`.
pub fn bisect_left(xs: &[u64], x: u128) -> usize {
    xs.partition_point(|&p| u128::from(p) < x)
}

fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = (n as f64).sqrt() as u128;
    while x * x > n {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}

fn to_l(v: i128) -> Result<u64, SieveError> {
    u64::try_from(v).map_err(|_| {
        SieveError::Overflow(if v < 0 {
            "can't convert negative value to unsigned int".into()
        } else {
            "Python int too large to convert to C unsigned long".into()
        })
    })
}

impl Sieve {
    /// `Sieve(sieve_interval)` (the caller checks `sieve_interval > 0`).
    pub fn new(interval: u64) -> Sieve {
        Sieve {
            n: 6,
            list: PRIMES.to_vec(),
            tlist: TOTIENTS.to_vec(),
            mlist: MOBIUS.to_vec(),
            interval,
        }
    }

    /// `_reset(prime, totient, mobius)`: all three when none is given.
    pub fn reset(&mut self, prime: Option<bool>, totient: Option<bool>, mobius: Option<bool>) {
        let all = prime.is_none() && totient.is_none() && mobius.is_none();
        let n = self.n;
        if all || prime == Some(true) {
            self.list.truncate(n);
        }
        if all || totient == Some(true) {
            self.tlist.truncate(n);
        }
        if all || mobius == Some(true) {
            self.mlist.truncate(n);
        }
    }

    /// The largest prime held (`_list[-1]`); None for an empty list.
    pub fn largest(&self) -> Option<u64> {
        self.list.last().copied()
    }

    /// `_primerange(a, b)`: SymPy's block sieve of the odd numbers in
    /// `(a, b)` against the held primes (`a` even, the held primes
    /// reaching `sqrt(b)`; other inputs give what SymPy's loop gives).
    pub fn block_primerange(&self, a: i128, b: i128) -> Result<Vec<u64>, SieveError> {
        let mut out = vec![];
        let (mut a, mut b) = (a, b);
        if b.rem_euclid(2) == 1 {
            b -= 1;
        }
        let interval = i128::from(self.interval);
        while a < b {
            let block_size = interval.min((b - a).div_euclid(2));
            if block_size <= 0 {
                // `[True] * 0`: an empty block, `a` does not move.
                break;
            }
            let bs = block_size as usize;
            let mut block = vec![true; bs];
            let top = a + 2 * block_size + 1;
            let root = if top < 0 { 0 } else { isqrt(top as u128) };
            let end = bisect_right(&self.list, root);
            for &p in self.list.get(1..end).unwrap_or(&[]) {
                let p = i128::from(p);
                let mut t = (-(a + 1 + p)).div_euclid(2).rem_euclid(p);
                while t < block_size {
                    block[t as usize] = false;
                    t += p;
                }
            }
            for (idx, &is_p) in block.iter().enumerate() {
                if is_p {
                    out.push(to_l(a + 2 * idx as i128 + 1)?);
                }
            }
            a += 2 * block_size;
        }
        Ok(out)
    }

    /// `extend(n)` (`n` already `int(n)`): the primes up to `n`, in
    /// squaring steps.
    pub fn extend(&mut self, n: i128) -> Result<(), SieveError> {
        let Some(last) = self.largest() else {
            return Err(index_error());
        };
        let mut num = i128::from(last) + 1;
        if n < num {
            return Ok(());
        }
        let mut num2 = num.saturating_mul(num);
        while num2 <= n {
            let ps = self.block_primerange(num, num2)?;
            self.list.extend(ps);
            num = num2;
            num2 = num2.saturating_mul(num2);
        }
        let ps = self.block_primerange(num, n + 1)?;
        self.list.extend(ps);
        Ok(())
    }

    /// `extend_to_no(i)`: grow by 50% steps (`int(_list[-1] * 1.5)`, a
    /// float product) until `i` primes are held.
    pub fn extend_to_no(&mut self, i: i128) -> Result<(), SieveError> {
        while (self.list.len() as i128) < i {
            let Some(last) = self.largest() else {
                return Err(index_error());
            };
            self.extend((last as f64 * 1.5) as i128)?;
        }
        Ok(())
    }

    /// `primerange(a, b)` after its bounds are read (`a = max(2, a)`):
    /// extend to `b`, then the held primes in `[a, b)`; None for an empty
    /// range.
    pub fn primerange(&mut self, a: i128, b: i128) -> Result<Vec<u64>, SieveError> {
        if a >= b {
            return Ok(vec![]);
        }
        self.extend(b)?;
        let lo = bisect_left(&self.list, a.max(0) as u128);
        let hi = bisect_left(&self.list, b.max(0) as u128);
        Ok(self.list[lo..hi.max(lo)].to_vec())
    }

    /// `search(n)` after `test = as_int(ceiling(n))` and `n = as_int(n)`
    /// (`n >= 2` checked by the caller).
    pub fn search(&mut self, n: i128, test: i128) -> Result<(usize, usize), SieveError> {
        if self.largest().is_some_and(|l| n > i128::from(l)) {
            self.extend(n)?;
        }
        let b = bisect_right(&self.list, n.max(0) as u128);
        // `_list[b - 1]` (`b == 0` reads the last item, as Python's -1).
        let at = if b == 0 {
            self.list.len().checked_sub(1)
        } else {
            Some(b - 1)
        };
        let hit = at.and_then(|i| self.list.get(i)).ok_or_else(index_error)?;
        if i128::from(*hit) == test {
            Ok((b, b))
        } else {
            Ok((b, b + 1))
        }
    }

    /// `n in sieve` for an integer `n >= 2`.
    pub fn contains(&mut self, n: i128) -> Result<bool, SieveError> {
        if n % 2 == 0 {
            return Ok(n == 2);
        }
        let (a, b) = self.search(n, n)?;
        Ok(a == b)
    }

    /// `sieve[n]` for an integer `n >= 1`.
    pub fn nth(&mut self, n: i128) -> Result<u64, SieveError> {
        self.extend_to_no(n)?;
        usize::try_from(n - 1)
            .ok()
            .and_then(|i| self.list.get(i).copied())
            .ok_or_else(index_error)
    }

    /// `repr(sieve)`.
    pub fn repr(&self) -> Result<String, SieveError> {
        fn row<T: std::fmt::Display + Copy>(name: &str, xs: &[T]) -> Result<String, SieveError> {
            let at = |i: isize| -> Result<T, SieveError> {
                let n = xs.len() as isize;
                let j = if i < 0 { n + i } else { i };
                if j < 0 || j >= n {
                    return Err(index_error());
                }
                Ok(xs[j as usize])
            };
            Ok(format!(
                "{name} sieve ({}): {}, {}, {}, ... {}, {}",
                xs.len(),
                at(0)?,
                at(1)?,
                at(2)?,
                at(-2)?,
                at(-1)?
            ))
        }
        Ok(format!(
            "<{}\n{}\n{}>",
            row("prime", &self.list)?,
            row("totient", &self.tlist)?,
            row("mobius", &self.mlist)?
        ))
    }
}

/// Where a table generator's body is.
#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Not started: the bounds are known, the table not yet read.
    Start,
    /// `b <= n`: yielding the held values `a..b`.
    Held(i128),
    /// Updating the held part `1..n` (at index `i`).
    Old(i128),
    /// Updating the new part `n..b` (at index `i`).
    New(i128),
    Done,
}

/// `Sieve.totientrange(a, b)`'s body after `a = max(1, a)`, `b` read.
#[derive(Clone, Debug)]
pub struct TotientRange {
    a: i128,
    b: i128,
    n: i128,
    phase: Phase,
}

fn get<T: Copy>(xs: &[T], i: i128) -> Result<T, SieveError> {
    usize::try_from(i)
        .ok()
        .and_then(|i| xs.get(i).copied())
        .ok_or_else(index_error)
}

fn slot<T>(xs: &mut [T], i: i128) -> Result<&mut T, SieveError> {
    usize::try_from(i)
        .ok()
        .and_then(|i| xs.get_mut(i))
        .ok_or_else(index_error)
}

impl TotientRange {
    pub fn new(a: i128, b: i128) -> TotientRange {
        TotientRange {
            a,
            b,
            n: 0,
            phase: Phase::Start,
        }
    }

    /// The next totient, updating `s` as SymPy's loop does up to its next
    /// `yield`.
    pub fn next(&mut self, s: &mut Sieve) -> Result<Option<u64>, SieveError> {
        let r = self.step(s);
        if !matches!(r, Ok(Some(_))) {
            self.phase = Phase::Done;
        }
        r
    }

    fn step(&mut self, s: &mut Sieve) -> Result<Option<u64>, SieveError> {
        let (a, b) = (self.a, self.b);
        loop {
            match self.phase {
                Phase::Done => return Ok(None),
                Phase::Start => {
                    self.n = s.tlist.len() as i128;
                    if a >= b {
                        return Ok(None);
                    }
                    if b <= self.n {
                        self.phase = Phase::Held(a);
                    } else {
                        for v in self.n..b {
                            s.tlist.push(to_l(v)?);
                        }
                        self.phase = Phase::Old(1);
                    }
                }
                Phase::Held(i) => {
                    if i >= b {
                        return Ok(None);
                    }
                    self.phase = Phase::Held(i + 1);
                    return get(&s.tlist, i).map(Some);
                }
                Phase::Old(i) => {
                    if i >= self.n {
                        self.phase = Phase::New(self.n);
                        continue;
                    }
                    self.phase = Phase::Old(i + 1);
                    let ti = get(&s.tlist, i)?;
                    if i128::from(ti) == i - 1 {
                        let start = (self.n + i - 1).div_euclid(i) * i;
                        let mut j = start;
                        while j < b {
                            let t = slot(&mut s.tlist, j)?;
                            *t -= *t / i as u64;
                            j += i;
                        }
                    }
                    if i >= a {
                        return Ok(Some(ti));
                    }
                }
                Phase::New(i) => {
                    if i >= b {
                        return Ok(None);
                    }
                    self.phase = Phase::New(i + 1);
                    let ti = get(&s.tlist, i)?;
                    if i128::from(ti) == i {
                        let mut j = i;
                        while j < b {
                            let t = slot(&mut s.tlist, j)?;
                            *t -= *t / i as u64;
                            j += i;
                        }
                    }
                    if i >= a {
                        return get(&s.tlist, i).map(Some);
                    }
                }
            }
        }
    }
}

/// `Sieve.mobiusrange(a, b)`'s body after `a = max(1, a)`, `b` read.
#[derive(Clone, Debug)]
pub struct MobiusRange {
    a: i128,
    b: i128,
    n: i128,
    phase: Phase,
}

impl MobiusRange {
    pub fn new(a: i128, b: i128) -> MobiusRange {
        MobiusRange {
            a,
            b,
            n: 0,
            phase: Phase::Start,
        }
    }

    /// The next Mobius value, updating `s` as SymPy's loop does up to its
    /// next `yield`.
    pub fn next(&mut self, s: &mut Sieve) -> Result<Option<i32>, SieveError> {
        let r = self.step(s);
        if !matches!(r, Ok(Some(_))) {
            self.phase = Phase::Done;
        }
        r
    }

    fn step(&mut self, s: &mut Sieve) -> Result<Option<i32>, SieveError> {
        let (a, b) = (self.a, self.b);
        loop {
            match self.phase {
                Phase::Done => return Ok(None),
                Phase::Start => {
                    self.n = s.mlist.len() as i128;
                    if a >= b {
                        return Ok(None);
                    }
                    if b <= self.n {
                        self.phase = Phase::Held(a);
                    } else {
                        s.mlist.resize(b as usize, 0);
                        self.phase = Phase::Old(1);
                    }
                }
                Phase::Held(i) => {
                    if i >= b {
                        return Ok(None);
                    }
                    self.phase = Phase::Held(i + 1);
                    return get(&s.mlist, i).map(Some);
                }
                Phase::Old(i) => {
                    if i >= self.n {
                        self.phase = Phase::New(self.n);
                        continue;
                    }
                    self.phase = Phase::Old(i + 1);
                    let mi = get(&s.mlist, i)?;
                    let start = (self.n + i - 1).div_euclid(i) * i;
                    let mut j = start;
                    while j < b {
                        *slot(&mut s.mlist, j)? -= mi;
                        j += i;
                    }
                    if i >= a {
                        return Ok(Some(mi));
                    }
                }
                Phase::New(i) => {
                    if i >= b {
                        return Ok(None);
                    }
                    self.phase = Phase::New(i + 1);
                    let mi = get(&s.mlist, i)?;
                    let mut j = 2 * i;
                    while j < b {
                        *slot(&mut s.mlist, j)? -= mi;
                        j += i;
                    }
                    if i >= a {
                        return Ok(Some(mi));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "state/tests.rs"]
mod tests;
