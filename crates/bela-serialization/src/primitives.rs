//! The numbers and strings that files are made of.
//!
//! Every value has one encoding, and the reader refuses all others.

use num_bigint::{BigInt, Sign};

use crate::error::{Error, Result};
use crate::limits::FACTORING;

/// The bytes of a file as they are written.
#[derive(Default)]
pub(crate) struct Output(pub Vec<u8>);

impl Output {
    pub fn uint(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }

    pub fn count(&mut self, n: usize) {
        self.uint(n as u64);
    }

    pub fn flag(&mut self, value: bool) {
        self.0.push(u8::from(value));
    }

    pub fn integer(&mut self, n: &BigInt) {
        let (sign, magnitude) = n.to_bytes_le();
        if sign == Sign::NoSign {
            return self.0.push(0);
        }
        self.uint(2 * magnitude.len() as u64 + u64::from(sign == Sign::Minus));
        self.0.extend_from_slice(&magnitude);
    }

    pub fn string(&mut self, s: &str) {
        self.count(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }
}

/// The part of a file that is not read yet.
pub(crate) struct Input<'a> {
    rest: &'a [u8],
    /// How much more work common factors of large numbers may take, as
    /// products of their bits.
    pub factoring: u64,
}

impl<'a> Input<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Input {
            rest,
            factoring: FACTORING,
        }
    }

    pub fn left(&self) -> usize {
        self.rest.len()
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(n).ok_or(Error::EndsEarly)?;
        self.rest = rest;
        Ok(taken)
    }

    pub fn uint(&mut self) -> Result<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.take(1)?[0];
            let bits = u64::from(byte & 0x7f);
            // The tenth byte holds the last bit of 64.
            if shift == 63 && byte > 1 {
                return Err(Error::damaged("a number is out of range"));
            }
            value |= bits << shift;
            if byte < 0x80 {
                if byte == 0 && shift > 0 {
                    return Err(Error::damaged("a number is not in its shortest form"));
                }
                return Ok(value);
            }
        }
        Err(Error::damaged("a number is out of range"))
    }

    /// The number of items that follow, of at least `each` bytes: checked
    /// against the bytes left, so that it is safe to allocate.
    pub fn count(&mut self, each: usize) -> Result<usize> {
        let n = usize::try_from(self.uint()?).map_err(|_| Error::EndsEarly)?;
        match n.checked_mul(each) {
            Some(bytes) if bytes <= self.left() => Ok(n),
            _ => Err(Error::EndsEarly),
        }
    }

    pub fn flag(&mut self) -> Result<bool> {
        match self.uint()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::damaged("a flag is neither 0 nor 1")),
        }
    }

    pub fn integer(&mut self) -> Result<BigInt> {
        let head = self.uint()?;
        if head == 0 {
            return Ok(BigInt::ZERO);
        }
        let n = usize::try_from(head >> 1).map_err(|_| Error::EndsEarly)?;
        let magnitude = self.take(n)?;
        if magnitude.last().is_none_or(|&b| b == 0) {
            return Err(Error::damaged("an integer is not in its shortest form"));
        }
        let sign = if head & 1 == 1 {
            Sign::Minus
        } else {
            Sign::Plus
        };
        Ok(BigInt::from_bytes_le(sign, magnitude))
    }

    pub fn string(&mut self) -> Result<&'a str> {
        let n = self.count(1)?;
        std::str::from_utf8(self.take(n)?)
            .map_err(|_| Error::damaged("a string is not valid UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uint(bytes: &[u8]) -> Option<u64> {
        let mut input = Input::new(bytes);
        input.uint().ok().filter(|_| input.left() == 0)
    }

    #[test]
    fn uints_have_one_encoding() {
        for n in [0, 1, 127, 128, 300, 1 << 32, u64::MAX - 1, u64::MAX] {
            let mut out = Output::default();
            out.uint(n);
            assert_eq!(uint(&out.0), Some(n));
        }
        assert_eq!(uint(&[0x80, 0]), None);
        assert_eq!(uint(&[0x80]), None);
        // 2^64, and an eleventh byte.
        let mut long = [0x80; 10];
        long[9] = 2;
        assert_eq!(uint(&long), None);
        assert_eq!(uint(&[0xff; 11]), None);
    }

    #[test]
    fn integers_have_one_encoding() {
        for n in [0i64, 1, -1, 127, 128, 255, -256, i64::MAX, i64::MIN] {
            let mut out = Output::default();
            out.integer(&n.into());
            assert_eq!(Input::new(&out.0).integer().unwrap(), n.into());
        }
        for bad in [&[1u8][..], &[2, 0], &[4, 1, 0], &[4, 1]] {
            assert!(Input::new(bad).integer().is_err());
        }
    }

    #[test]
    fn counts_are_checked_before_anything_is_allocated() {
        let mut out = Output::default();
        out.uint(u64::MAX);
        assert!(Input::new(&out.0).count(1).is_err());
        assert!(Input::new(&[2, 0, 0, 0]).count(2).is_err());
        assert_eq!(Input::new(&[2, 0, 0, 0, 0]).count(2).unwrap(), 2);
    }

    #[test]
    fn strings_are_utf_8() {
        assert_eq!(Input::new(&[2, 0xc3, 0xa9]).string().unwrap(), "\u{e9}");
        assert!(Input::new(&[1, 0xc3]).string().is_err());
    }
}
