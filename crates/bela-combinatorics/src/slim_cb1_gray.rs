//! CB1 Gray-code mutable state and resumable traversal, without a host.
use crate::{Error, Result, graycode as gc};
use num_bigint::BigInt;

#[derive(Clone, Debug)]
enum Current {
    Str(String),
    Int(BigInt),
}
#[derive(Clone, Debug)]
pub struct State {
    n: usize,
    current: Current,
    rank: Option<BigInt>,
    skip: bool,
}
impl State {
    pub fn new(n: usize, start: Option<String>, rank: Option<BigInt>) -> Result<Self> {
        let mut st = Self {
            n,
            current: Current::Int(BigInt::from(0)),
            rank: None,
            skip: false,
        };
        if let Some(s) = start {
            if s.chars().count() > n {
                return Err(Error::value(format!(
                    "Gray code start has length {} but should not be greater than {}",
                    s.chars().count(),
                    n
                )));
            }
            st.current = Current::Str(s);
        } else if let Some(r) = rank {
            st.current = Current::Str(gc::unrank(n, &r));
            st.rank = Some(r);
        }
        Ok(st)
    }
    pub fn code(&self) -> String {
        let s = match &self.current {
            Current::Str(s) if !s.is_empty() => s.clone(),
            Current::Int(v) if *v != BigInt::from(0) => v.to_str_radix(2),
            _ => "0".to_string(),
        };
        let n = self.n;
        format!("{s:0>n$}")
    }
    pub fn rank(&mut self) -> Result<BigInt> {
        if self.rank.is_none() {
            self.rank = Some(gc::rank(&self.code())?);
        }
        Ok(self.rank.clone().unwrap())
    }
    pub fn skip(&mut self) {
        self.skip = true;
    }
}

#[derive(Clone, Debug)]
pub struct Traversal {
    start: Option<String>,
    rank: Option<BigInt>,
    pos: Option<(BigInt, BigInt)>,
    advance: bool,
    done: bool,
}
impl Traversal {
    pub fn new(start: Option<String>, rank: Option<BigInt>) -> Self {
        Self {
            start,
            rank,
            pos: None,
            advance: false,
            done: false,
        }
    }
    pub fn next(&mut self, st: &mut State) -> Result<Option<String>> {
        if self.done {
            return Ok(None);
        }
        if self.pos.is_none() {
            let n = st.n;
            let start = match (&self.start, &self.rank) {
                (Some(s), _) => Some(s.clone()),
                (None, Some(r)) => Some(gc::unrank(n, r)),
                _ => None,
            };
            if let Some(s) = start {
                st.current = Current::Str(s);
            }
            let current = st.code();
            let gb = gc::gray_to_bin(&current)?;
            if gb.chars().count() > n {
                self.done = true;
                return Err(Error::value(format!(
                    "Gray code start has length {} but should not be greater than {}",
                    gb.chars().count(),
                    n
                )));
            }
            st.current = Current::Int(gc::parse_bin(&current)?);
            self.pos = Some((gc::parse_bin(&gb)?, BigInt::from(1) << n));
        }
        loop {
            let (i, end) = self.pos.as_mut().unwrap();
            if self.advance {
                self.advance = false;
                if let Current::Int(c) = &st.current {
                    st.current = Current::Int(gc::step(c, i));
                }
                *i += 1;
            }
            if *i >= *end {
                st.current = Current::Int(BigInt::from(0));
                self.done = true;
                return Ok(None);
            }
            self.advance = true;
            if st.skip {
                st.skip = false;
                continue;
            }
            return Ok(Some(st.code()));
        }
    }
}

#[cfg(test)]
#[path = "slim_cb1_gray/tests.rs"]
mod tests;
