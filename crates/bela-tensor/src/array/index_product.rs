//! Last-axis-fastest integer products used by array-comprehension callbacks.
//! The iterator owns its cursor, so no engine state is borrowed during a call.
pub struct IndexProduct {
    ranges: Vec<(i64, i64)>,
    cursor: Option<Vec<i64>>,
}
impl IndexProduct {
    pub fn new(ranges: Vec<(i64, i64)>) -> Self {
        let cursor = if ranges.iter().all(|(a, b)| a <= b) {
            Some(ranges.iter().map(|r| r.0).collect())
        } else {
            None
        };
        Self { ranges, cursor }
    }
}
impl Iterator for IndexProduct {
    type Item = Vec<i64>;
    fn next(&mut self) -> Option<Self::Item> {
        let out = self.cursor.take()?;
        if let Some(k) = (0..out.len()).rev().find(|&k| out[k] < self.ranges[k].1) {
            let mut next = out.clone();
            next[k] += 1;
            for j in k + 1..next.len() {
                next[j] = self.ranges[j].0;
            }
            self.cursor = Some(next);
        }
        Some(out)
    }
}
#[cfg(test)]
#[path = "index_product/tests.rs"]
mod tests;
