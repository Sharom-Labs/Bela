//! Monomials as packed exponent vectors, and hash tables of them.
//!
//! The exponents are fields of equal width in 64-bit words, the most
//! significant for the order first, so that a comparison of monomials
//! compares integers. The top bit of a field stays clear: a product is a sum
//! of words that shows an overflow in these bits, and division and the least
//! common multiple need no loop over the variables (Monagan and Pearce,
//! "Polynomial division using dynamic arrays, heaps, and packed exponent
//! vectors", CASC 2007). The hash is linear in the words: that of a product
//! is the sum of the hashes.

use std::cmp::Ordering;

use crate::orderings::MonomialOrder;

/// An exponent doesn't fit its field.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Overflow;

#[derive(Clone, Debug)]
pub(super) struct Layout {
    pub(super) variables: usize,
    bits: u32,
    pub(super) words: usize,
    /// Whether the total degree decides first.
    pub(super) graded: bool,
    /// The number of each variable's field.
    fields: Vec<usize>,
    /// The bits of the fields that compare in reverse, in the first word and
    /// in the others.
    flip: (u64, u64),
    /// The top bit of each field.
    guard: u64,
    multipliers: Vec<u64>,
}

impl Layout {
    /// `None` for an order that isn't global. `bits` divides 64.
    pub(super) fn new(variables: usize, bits: u32, order: MonomialOrder) -> Option<Layout> {
        let (fields, flip): (Vec<usize>, _) = match order {
            MonomialOrder::Lex | MonomialOrder::Grlex => ((0..variables).collect(), (0, 0)),
            MonomialOrder::Grevlex => ((0..variables).rev().collect(), (!0, !0)),
            _ => return None,
        };
        let graded = order != MonomialOrder::Lex;
        Some(Layout::with(bits, graded, fields, flip))
    }

    /// The layout for homogeneous polynomials with one more variable, the
    /// last one: of two monomials of the same degree that is the larger one
    /// whose part in the first `variables` variables is.
    pub(super) fn homogeneous(variables: usize, bits: u32, order: MonomialOrder) -> Option<Layout> {
        let new = variables;
        let (fields, flip): (Vec<usize>, _) = match order {
            MonomialOrder::Lex => ((0..=new).collect(), (0, 0)),
            // The degree of that part decides, so the new variable in reverse.
            MonomialOrder::Grlex => ((1..=new).chain([0]).collect(), (u64::MAX << (64 - bits), 0)),
            MonomialOrder::Grevlex => ((0..=new).rev().collect(), (!0, !0)),
            _ => return None,
        };
        Some(Layout::with(bits, true, fields, flip))
    }

    fn with(bits: u32, graded: bool, fields: Vec<usize>, flip: (u64, u64)) -> Layout {
        let words = fields.len().div_ceil(64 / bits as usize).max(1);
        let mut seed = 0u64;
        let multipliers = (0..words)
            .map(|_| {
                // splitmix64
                seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = seed;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                (z ^ (z >> 31)) | 1
            })
            .collect();
        let ones = u64::MAX / (u64::MAX >> (64 - bits));
        Layout {
            variables: fields.len(),
            bits,
            words,
            graded,
            fields,
            flip,
            guard: ones << (bits - 1),
            multipliers,
        }
    }

    /// The word and the shift of a variable's field.
    fn place(&self, variable: usize) -> (usize, u32) {
        let i = self.fields[variable];
        let per = 64 / self.bits as usize;
        (i / per, 64 - self.bits * (i % per + 1) as u32)
    }

    pub(super) fn pack(&self, exponents: &[usize], out: &mut Vec<u64>) -> Result<(), Overflow> {
        let start = out.len();
        out.resize(start + self.words, 0);
        for (v, &e) in exponents.iter().enumerate() {
            let e = e as u64;
            if e >> (self.bits - 1) != 0 {
                return Err(Overflow);
            }
            let (word, shift) = self.place(v);
            out[start + word] |= e << shift;
        }
        Ok(())
    }

    pub(super) fn unpack(&self, words: &[u64]) -> Vec<usize> {
        (0..self.variables)
            .map(|v| {
                let (word, shift) = self.place(v);
                (words[word] >> shift & (u64::MAX >> (64 - self.bits))) as usize
            })
            .collect()
    }

    pub(super) fn degree(&self, words: &[u64]) -> u64 {
        let field = u64::MAX >> (64 - self.bits);
        words
            .iter()
            .map(|&w| {
                let (mut w, mut sum) = (w, 0);
                while w != 0 {
                    sum += w & field;
                    w >>= self.bits;
                }
                sum
            })
            .sum()
    }

    fn hash(&self, words: &[u64]) -> u64 {
        words
            .iter()
            .zip(&self.multipliers)
            .fold(0, |h, (w, k)| h.wrapping_add(w.wrapping_mul(*k)))
    }

    /// Compare monomials given with their degrees.
    #[inline]
    pub(super) fn compare(&self, a: (u64, &[u64]), b: (u64, &[u64])) -> Ordering {
        if self.graded && a.0 != b.0 {
            return a.0.cmp(&b.0);
        }
        let mut flip = self.flip.0;
        for (x, y) in a.1.iter().zip(b.1) {
            if x != y {
                return (x ^ flip).cmp(&(y ^ flip));
            }
            flip = self.flip.1;
        }
        Ordering::Equal
    }

    /// Whether `a` divides `b`.
    #[inline(always)]
    pub(super) fn divides(&self, a: &[u64], b: &[u64]) -> bool {
        a.iter()
            .zip(b)
            .all(|(x, y)| ((y | self.guard) - x) & self.guard == self.guard)
    }

    /// Append the least common multiple of `a` and `b`.
    pub(super) fn lcm(&self, a: &[u64], b: &[u64], out: &mut Vec<u64>) {
        out.extend(a.iter().zip(b).map(|(&x, &y)| {
            let larger = ((x | self.guard) - y) & self.guard;
            let field = larger | (larger - (larger >> (self.bits - 1)));
            (x & field) | (y & !field)
        }));
    }
}

const EMPTY: u32 = u32::MAX;

/// A set of monomials, numbered in the order of insertion.
#[derive(Debug)]
pub(super) struct Table {
    words: Vec<u64>,
    degrees: Vec<u64>,
    hashes: Vec<u64>,
    slots: Vec<u32>,
    shift: u32,
}

impl Table {
    pub(super) fn new() -> Table {
        Table {
            words: vec![],
            degrees: vec![],
            hashes: vec![],
            slots: vec![EMPTY; 64],
            shift: 64 - 6,
        }
    }

    pub(super) fn clear(&mut self) {
        self.words.clear();
        self.degrees.clear();
        self.hashes.clear();
        self.slots.fill(EMPTY);
    }

    pub(super) fn len(&self) -> usize {
        self.degrees.len()
    }

    #[inline(always)]
    pub(super) fn words(&self, layout: &Layout, i: u32) -> &[u64] {
        &self.words[i as usize * layout.words..][..layout.words]
    }

    #[inline(always)]
    pub(super) fn degree(&self, i: u32) -> u64 {
        self.degrees[i as usize]
    }

    pub(super) fn compare(&self, layout: &Layout, a: u32, b: u32) -> Ordering {
        layout.compare(
            (self.degree(a), self.words(layout, a)),
            (self.degree(b), self.words(layout, b)),
        )
    }

    fn grow(&mut self) {
        self.shift -= 1;
        self.slots.clear();
        self.slots.resize(1 << (64 - self.shift), EMPTY);
        let mask = self.slots.len() - 1;
        for (i, h) in self.hashes.iter().enumerate() {
            let mut slot = (h >> self.shift) as usize;
            while self.slots[slot] != EMPTY {
                slot = (slot + 1) & mask;
            }
            self.slots[slot] = i as u32;
        }
    }

    /// Insert the monomial whose words are `word(0)`, `word(1)`, ....
    #[inline(always)]
    fn insert_with(
        &mut self,
        size: usize,
        hash: u64,
        degree: impl FnOnce() -> u64,
        word: impl Fn(usize) -> u64,
    ) -> u32 {
        if 2 * self.len() >= self.slots.len() {
            self.grow();
        }
        let mask = self.slots.len() - 1;
        let mut slot = (hash >> self.shift) as usize;
        loop {
            let i = self.slots[slot];
            if i == EMPTY {
                break;
            }
            if self.hashes[i as usize] == hash {
                let known = &self.words[i as usize * size..][..size];
                if known.iter().enumerate().all(|(k, w)| *w == word(k)) {
                    return i;
                }
            }
            slot = (slot + 1) & mask;
        }
        let i = self.len() as u32;
        assert!(i < EMPTY, "a table of fewer than 2**32 monomials");
        self.slots[slot] = i;
        self.words.extend((0..size).map(word));
        self.degrees.push(degree());
        self.hashes.push(hash);
        i
    }

    pub(super) fn insert(&mut self, layout: &Layout, words: &[u64]) -> u32 {
        self.insert_with(
            layout.words,
            layout.hash(words),
            || layout.degree(words),
            |k| words[k],
        )
    }

    /// Insert the products of `factor` and of the monomials `of` of `other`.
    pub(super) fn insert_products(
        &mut self,
        layout: &Layout,
        factor: &[u64],
        other: &Table,
        of: &[u32],
        out: &mut Vec<u32>,
    ) -> Result<(), Overflow> {
        let size = layout.words;
        let factor = &factor[..size];
        let (hash, degree) = (layout.hash(factor), layout.degree(factor));
        let mut over = 0;
        out.reserve(of.len());
        for &i in of {
            let words = other.words(layout, i);
            for (w, f) in words.iter().zip(factor) {
                over |= w + f;
            }
            out.push(self.insert_with(
                size,
                hash.wrapping_add(other.hashes[i as usize]),
                || degree + other.degree(i),
                |k| words[k] + factor[k],
            ));
        }
        if over & layout.guard != 0 {
            return Err(Overflow);
        }
        Ok(())
    }
}
