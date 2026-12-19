//! `sympy.discrete`: discrete transforms, convolutions and linear
//! recurrences.
//!
//! - [`transforms`]: FFT, NTT, Walsh–Hadamard and Möbius transforms.
//! - [`convolutions`]: the convolutions and subset products built on them.
//! - [`recurrences`]: `linrec`, the value of a linear recurrence.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod convolutions;
pub mod recurrences;
pub mod transforms;

/// The size a sequence of length `n` is padded to: the next power of two,
/// with `log2` of it (SymPy's `b`, the bit count of the indices).
fn padded(n: usize) -> (usize, u32) {
    let mut b = usize::BITS - 1 - n.leading_zeros();
    let mut m = n;
    if n & (n - 1) != 0 {
        b += 1;
        m = 1 << b;
    }
    (m, b)
}

/// The index `i` with its low `bits` bits reversed (SymPy's
/// `int(ibin(i, b, str=True)[::-1], 2)`).
fn reverse_bits(i: usize, bits: u32) -> usize {
    if bits == 0 {
        return 0;
    }
    i.reverse_bits() >> (usize::BITS - bits)
}

/// Put `a` in bit-reversed order (the first step of an iterative FFT).
fn bit_reverse_permute<T>(a: &mut [T], bits: u32) {
    for i in 1..a.len() {
        let j = reverse_bits(i, bits);
        if i < j {
            a.swap(i, j);
        }
    }
}
