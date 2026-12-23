//! Sieving one polynomial over `[-M, M)` in cache-size blocks of bytes:
//! every byte starts below the threshold and gains `log2(p)` for each
//! factor-base prime `p` whose root it lies on, so the offsets whose high
//! bit ends up set are the candidates for trial division.
//!
//! Trial division then tests each candidate against the whole factor base:
//! a candidate's value is divisible by `p` exactly when its offset is one
//! of the two roots modulo `p`, which a multiplication decides, so a second
//! sieving pass to name the divisors (resieving) costs more than it saves
//! at these sizes.

use super::factor_base::FactorBase;
use super::parameters::BLOCK_SIZE;
use super::polynomial::{NO_ROOT, Roots};

/// The most candidates taken from one block (a block fuller than this means
/// the threshold is far too low; the rest wait for the next polynomial).
const MAXIMUM_CANDIDATES: usize = 4096;

/// The sieve's working storage, reused by every polynomial.
pub(super) struct Sieve {
    block: Vec<u8>,
    /// The next position of each prime's roots, in the current block.
    next_first: Vec<u32>,
    next_second: Vec<u32>,
    offsets: Vec<usize>,
}

const HIGH_BITS: u64 = 0x8080_8080_8080_8080;

/// Adds `logarithm` to every `p`-th byte of `block` from `first` on, and
/// returns the first position in the next block.
#[inline]
fn add_logarithm(block: &mut [u8], first: usize, p: usize, logarithm: u8, size: usize) -> u32 {
    let mut last = first;
    if first < size {
        for slot in block[first..].iter_mut().step_by(p) {
            *slot = slot.wrapping_add(logarithm);
        }
        last = first + (size - 1 - first) / p * p + p;
    }
    (last - size) as u32
}

impl Sieve {
    pub fn new() -> Sieve {
        Sieve {
            block: vec![0; BLOCK_SIZE],
            next_first: vec![],
            next_second: vec![],
            offsets: vec![],
        }
    }

    /// Sieves the interval of `2*half_interval` offsets with the primes from
    /// `first_sieved` on and calls `candidate` with every offset that
    /// reaches the threshold.
    pub fn run(
        &mut self,
        base: &FactorBase,
        roots: &Roots,
        first_sieved: usize,
        half_interval: usize,
        initial: u8,
        candidate: &mut dyn FnMut(usize),
    ) {
        self.next_first.clear();
        self.next_first.extend_from_slice(&roots.first);
        self.next_second.clear();
        self.next_second.extend_from_slice(&roots.second);
        let length = 2 * half_interval;
        let mut start = 0;
        while start < length {
            let size = BLOCK_SIZE.min(length - start);
            let block = &mut self.block[..size];
            block.fill(initial);
            for i in first_sieved..base.primes.len() {
                let first = self.next_first[i];
                if first == NO_ROOT {
                    continue;
                }
                let p = base.primes[i] as usize;
                let logarithm = base.logarithms[i];
                self.next_first[i] = add_logarithm(block, first as usize, p, logarithm, size);
                let second = self.next_second[i];
                if second != NO_ROOT {
                    self.next_second[i] =
                        add_logarithm(block, second as usize, p, logarithm, size);
                }
            }
            self.offsets.clear();
            for (word_index, chunk) in block.chunks_exact(8).enumerate() {
                let word = u64::from_le_bytes(chunk.try_into().expect("eight bytes"));
                let mut hits = word & HIGH_BITS;
                while hits != 0 {
                    let byte = hits.trailing_zeros() as usize / 8;
                    if self.offsets.len() < MAXIMUM_CANDIDATES {
                        self.offsets.push(word_index * 8 + byte);
                    }
                    hits &= hits - 1;
                }
            }
            for &offset in &self.offsets {
                candidate(start + offset);
            }
            start += size;
        }
    }

}
