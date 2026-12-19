//! CPython's `list.sort` algorithm (`Objects/listobject.c`), step for
//! step: the same `<` calls, in the same order, on the same operands, so a
//! comparison that is only a partial order (or not an order at all) leaves
//! the same permutation as CPython (contract A6.8, G25).
//!
//! Only `less(a, b)` (CPython's `ISLT`) is ever asked. On a failed
//! comparison the slice is left as some permutation of its input (nothing
//! lost or duplicated), as CPython leaves its list.

const MAX_MINRUN: usize = 64;
const MIN_GALLOP: isize = 7;

struct Run {
    base: usize,
    len: usize,
    power: i32,
}

struct State<'s, T, E> {
    minor: u8,
    v: &'s mut [T],
    less: &'s mut dyn FnMut(&T, &T) -> Result<bool, E>,
    min_gallop: isize,
    pending: Vec<Run>,
}

/// Sort `v` in place, stably, asking only `less(a, b)`.
pub(super) fn sort_for<T: Clone, E>(
    minor: u8,
    v: &mut [T],
    less: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
) -> Result<(), E> {
    let listlen = v.len();
    if listlen < 2 {
        return Ok(());
    }
    let mut ms = State {
        minor,
        v,
        less,
        min_gallop: MIN_GALLOP,
        pending: Vec::new(),
    };
    let minrun = compute_minrun(listlen);
    let mut lo = 0;
    let mut nremaining = listlen;
    loop {
        let mut n = ms.count_run(lo, nremaining)?;
        if n < minrun {
            let force = nremaining.min(minrun);
            ms.binarysort(lo, force, n)?;
            n = force;
        }
        ms.found_new_run(n, listlen)?;
        ms.pending.push(Run {
            base: lo,
            len: n,
            power: 0,
        });
        lo += n;
        nremaining -= n;
        if nremaining == 0 {
            break;
        }
    }
    ms.force_collapse()
}

fn compute_minrun(mut n: usize) -> usize {
    let mut r = 0;
    while n >= MAX_MINRUN {
        r |= n & 1;
        n >>= 1;
    }
    n + r
}

fn powerloop(s1: usize, n1: usize, n2: usize, n: usize) -> i32 {
    let mut result = 0;
    let mut a = 2 * s1 + n1;
    let mut b = a + n1 + n2;
    loop {
        result += 1;
        if a >= n {
            a -= n;
            b -= n;
        } else if b >= n {
            break;
        }
        a <<= 1;
        b <<= 1;
    }
    result
}

/// `gallop_left`: k with `a[k-1] < key <= a[k]`.
fn gallop_left<T, E>(
    less: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
    key: &T,
    a: &[T],
    hint: usize,
) -> Result<usize, E> {
    let n = a.len() as isize;
    let hint = hint as isize;
    let (mut lastofs, mut ofs): (isize, isize) = (0, 1);
    if less(&a[hint as usize], key)? {
        let maxofs = n - hint;
        while ofs < maxofs {
            if less(&a[(hint + ofs) as usize], key)? {
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            } else {
                break;
            }
        }
        ofs = ofs.min(maxofs);
        lastofs += hint;
        ofs += hint;
    } else {
        let maxofs = hint + 1;
        while ofs < maxofs {
            if less(&a[(hint - ofs) as usize], key)? {
                break;
            }
            lastofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(maxofs);
        let k = lastofs;
        lastofs = hint - ofs;
        ofs = hint - k;
    }
    lastofs += 1;
    while lastofs < ofs {
        let m = lastofs + ((ofs - lastofs) >> 1);
        if less(&a[m as usize], key)? {
            lastofs = m + 1;
        } else {
            ofs = m;
        }
    }
    Ok(ofs as usize)
}

/// `gallop_right`: k with `a[k-1] <= key < a[k]`.
fn gallop_right<T, E>(
    less: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
    key: &T,
    a: &[T],
    hint: usize,
) -> Result<usize, E> {
    let n = a.len() as isize;
    let hint = hint as isize;
    let (mut lastofs, mut ofs): (isize, isize) = (0, 1);
    if less(key, &a[hint as usize])? {
        let maxofs = hint + 1;
        while ofs < maxofs {
            if less(key, &a[(hint - ofs) as usize])? {
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            } else {
                break;
            }
        }
        ofs = ofs.min(maxofs);
        let k = lastofs;
        lastofs = hint - ofs;
        ofs = hint - k;
    } else {
        let maxofs = n - hint;
        while ofs < maxofs {
            if less(key, &a[(hint + ofs) as usize])? {
                break;
            }
            lastofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(maxofs);
        lastofs += hint;
        ofs += hint;
    }
    lastofs += 1;
    while lastofs < ofs {
        let m = lastofs + ((ofs - lastofs) >> 1);
        if less(key, &a[m as usize])? {
            ofs = m;
        } else {
            lastofs = m + 1;
        }
    }
    Ok(ofs as usize)
}

impl<T: Clone, E> State<'_, T, E> {
    fn lt(&mut self, i: usize, j: usize) -> Result<bool, E> {
        (self.less)(&self.v[i], &self.v[j])
    }

    /// `binarysort`: `v[lo..lo+ok]` is sorted; extend to `v[lo..lo+n]`.
    fn binarysort(&mut self, lo: usize, n: usize, ok: usize) -> Result<(), E> {
        for ok in ok.max(1)..n {
            let (mut l, mut r) = (0, ok);
            loop {
                let m = (l + r) >> 1;
                if self.lt(lo + ok, lo + m)? {
                    r = m;
                } else {
                    l = m + 1;
                }
                if l >= r {
                    break;
                }
            }
            self.v[lo + l..=lo + ok].rotate_right(1);
        }
        Ok(())
    }

    /// `count_run` (3.13+: descending runs absorb equal elements).
    fn count_run(&mut self, lo: usize, nremaining: usize) -> Result<usize, E> {
        if nremaining < 2 {
            return Ok(nremaining);
        }
        if self.minor < 13 {
            let descending = self.lt(lo + 1, lo)?;
            let mut n = 2;
            while n < nremaining && self.lt(lo + n, lo + n - 1)? == descending {
                n += 1;
            }
            if descending {
                self.v[lo..lo + n].reverse();
            }
            return Ok(n);
        }
        let mut n = 1;
        while n < nremaining {
            if self.lt(lo + n, lo + n - 1)? {
                break;
            }
            n += 1;
        }
        if n == nremaining {
            return Ok(n);
        }
        if n > 1 {
            if self.lt(lo, lo + n - 1)? {
                return Ok(n);
            }
            self.v[lo..lo + n].reverse();
        }
        n += 1;
        let mut neq = 0;
        let reverse_last_neq = |v: &mut [T], n: usize, neq: &mut usize| {
            if *neq > 0 {
                *neq += 1;
                v[lo + n - *neq..lo + n].reverse();
                *neq = 0;
            }
        };
        while n < nremaining {
            if self.lt(lo + n, lo + n - 1)? {
                reverse_last_neq(self.v, n, &mut neq);
            } else if self.lt(lo + n - 1, lo + n)? {
                break;
            } else {
                neq += 1;
            }
            n += 1;
        }
        reverse_last_neq(self.v, n, &mut neq);
        self.v[lo..lo + n].reverse();
        while n < nremaining {
            if self.lt(lo + n, lo + n - 1)? {
                break;
            }
            n += 1;
        }
        Ok(n)
    }

    fn found_new_run(&mut self, n2: usize, listlen: usize) -> Result<(), E> {
        if let Some(top) = self.pending.last() {
            let power = powerloop(top.base, top.len, n2, listlen);
            while self.pending.len() > 1 && self.pending[self.pending.len() - 2].power > power {
                self.merge_at(self.pending.len() - 2)?;
            }
            self.pending.last_mut().expect("a run").power = power;
        }
        Ok(())
    }

    fn force_collapse(&mut self) -> Result<(), E> {
        while self.pending.len() > 1 {
            let mut n = self.pending.len() - 2;
            if n > 0 && self.pending[n - 1].len < self.pending[n + 1].len {
                n -= 1;
            }
            self.merge_at(n)?;
        }
        Ok(())
    }

    fn merge_at(&mut self, i: usize) -> Result<(), E> {
        let (mut a0, mut na) = (self.pending[i].base, self.pending[i].len);
        let (b0, nb) = (self.pending[i + 1].base, self.pending[i + 1].len);
        self.pending[i].len = na + nb;
        if i + 3 == self.pending.len() {
            let last = self.pending.pop().expect("three runs");
            self.pending[i + 1] = last;
        } else {
            self.pending.pop();
        }
        let k = gallop_right(self.less, &self.v[b0], &self.v[a0..a0 + na], 0)?;
        a0 += k;
        na -= k;
        if na == 0 {
            return Ok(());
        }
        let nb = gallop_left(
            self.less,
            &self.v[a0 + na - 1],
            &self.v[b0..b0 + nb],
            nb - 1,
        )?;
        if nb == 0 {
            return Ok(());
        }
        if na <= nb {
            self.merge_lo(a0, na, b0, nb)
        } else {
            self.merge_hi(a0, na, b0, nb)
        }
    }

    fn merge_lo(&mut self, a0: usize, mut na: usize, b0: usize, mut nb: usize) -> Result<(), E> {
        let tmp: Vec<T> = self.v[a0..a0 + na].to_vec();
        let (mut dest, mut ia, mut ib) = (a0, 0usize, b0);
        let mut result = Ok(());
        self.v[dest] = self.v[ib].clone();
        dest += 1;
        ib += 1;
        nb -= 1;
        'done: {
            if nb == 0 {
                break 'done;
            }
            if na == 1 {
                self.copy_b(dest, ib, nb, &tmp[ia]);
                return Ok(());
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut acount, mut bcount) = (0isize, 0isize);
                loop {
                    match (self.less)(&self.v[ib], &tmp[ia]) {
                        Err(e) => {
                            result = Err(e);
                            break 'done;
                        }
                        Ok(true) => {
                            self.v[dest] = self.v[ib].clone();
                            dest += 1;
                            ib += 1;
                            bcount += 1;
                            acount = 0;
                            nb -= 1;
                            if nb == 0 {
                                break 'done;
                            }
                            if bcount >= min_gallop {
                                break;
                            }
                        }
                        Ok(false) => {
                            self.v[dest] = tmp[ia].clone();
                            dest += 1;
                            ia += 1;
                            acount += 1;
                            bcount = 0;
                            na -= 1;
                            if na == 1 {
                                self.copy_b(dest, ib, nb, &tmp[ia]);
                                return Ok(());
                            }
                            if acount >= min_gallop {
                                break;
                            }
                        }
                    }
                }
                min_gallop += 1;
                loop {
                    min_gallop -= (min_gallop > 1) as isize;
                    self.min_gallop = min_gallop;
                    let k = match gallop_right(self.less, &self.v[ib], &tmp[ia..ia + na], 0) {
                        Ok(k) => k,
                        Err(e) => {
                            result = Err(e);
                            break 'done;
                        }
                    };
                    acount = k as isize;
                    if k > 0 {
                        self.v[dest..dest + k].clone_from_slice(&tmp[ia..ia + k]);
                        dest += k;
                        ia += k;
                        na -= k;
                        if na == 1 {
                            self.copy_b(dest, ib, nb, &tmp[ia]);
                            return Ok(());
                        }
                        if na == 0 {
                            break 'done;
                        }
                    }
                    self.v[dest] = self.v[ib].clone();
                    dest += 1;
                    ib += 1;
                    nb -= 1;
                    if nb == 0 {
                        break 'done;
                    }
                    let k = match gallop_left(self.less, &tmp[ia], &self.v[ib..ib + nb], 0) {
                        Ok(k) => k,
                        Err(e) => {
                            result = Err(e);
                            break 'done;
                        }
                    };
                    bcount = k as isize;
                    if k > 0 {
                        for j in 0..k {
                            self.v[dest + j] = self.v[ib + j].clone();
                        }
                        dest += k;
                        ib += k;
                        nb -= k;
                        if nb == 0 {
                            break 'done;
                        }
                    }
                    self.v[dest] = tmp[ia].clone();
                    dest += 1;
                    ia += 1;
                    na -= 1;
                    if na == 1 {
                        self.copy_b(dest, ib, nb, &tmp[ia]);
                        return Ok(());
                    }
                    if !(acount >= MIN_GALLOP || bcount >= MIN_GALLOP) {
                        break;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        }
        if na > 0 {
            self.v[dest..dest + na].clone_from_slice(&tmp[ia..ia + na]);
        }
        result
    }

    /// merge_lo's `CopyB`: the rest of B, then A's last element.
    fn copy_b(&mut self, dest: usize, ib: usize, nb: usize, last: &T) {
        for j in 0..nb {
            self.v[dest + j] = self.v[ib + j].clone();
        }
        self.v[dest + nb] = last.clone();
    }

    fn merge_hi(&mut self, a0: usize, mut na: usize, b0: usize, mut nb: usize) -> Result<(), E> {
        let tmp: Vec<T> = self.v[b0..b0 + nb].to_vec();
        // Signed cursors: A's may step below the slice's start.
        let mut dest = (b0 + nb - 1) as isize;
        let mut ia = (a0 + na - 1) as isize;
        let mut ib = nb as isize - 1;
        let at = |i: isize| i as usize;
        let mut result = Ok(());
        self.v[at(dest)] = self.v[at(ia)].clone();
        dest -= 1;
        ia -= 1;
        na -= 1;
        'done: {
            if na == 0 {
                break 'done;
            }
            if nb == 1 {
                self.copy_a(dest, ia, na, &tmp[at(ib)]);
                return Ok(());
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut acount, mut bcount) = (0isize, 0isize);
                loop {
                    match (self.less)(&tmp[at(ib)], &self.v[at(ia)]) {
                        Err(e) => {
                            result = Err(e);
                            break 'done;
                        }
                        Ok(true) => {
                            self.v[at(dest)] = self.v[at(ia)].clone();
                            dest -= 1;
                            ia -= 1;
                            acount += 1;
                            bcount = 0;
                            na -= 1;
                            if na == 0 {
                                break 'done;
                            }
                            if acount >= min_gallop {
                                break;
                            }
                        }
                        Ok(false) => {
                            self.v[at(dest)] = tmp[at(ib)].clone();
                            dest -= 1;
                            ib -= 1;
                            bcount += 1;
                            acount = 0;
                            nb -= 1;
                            if nb == 1 {
                                self.copy_a(dest, ia, na, &tmp[at(ib)]);
                                return Ok(());
                            }
                            if bcount >= min_gallop {
                                break;
                            }
                        }
                    }
                }
                min_gallop += 1;
                loop {
                    min_gallop -= (min_gallop > 1) as isize;
                    self.min_gallop = min_gallop;
                    let k =
                        match gallop_right(self.less, &tmp[at(ib)], &self.v[a0..a0 + na], na - 1) {
                            Ok(k) => na - k,
                            Err(e) => {
                                result = Err(e);
                                break 'done;
                            }
                        };
                    acount = k as isize;
                    if k > 0 {
                        dest -= k as isize;
                        ia -= k as isize;
                        for j in (1..=k as isize).rev() {
                            self.v[at(dest + j)] = self.v[at(ia + j)].clone();
                        }
                        na -= k;
                        if na == 0 {
                            break 'done;
                        }
                    }
                    self.v[at(dest)] = tmp[at(ib)].clone();
                    dest -= 1;
                    ib -= 1;
                    nb -= 1;
                    if nb == 1 {
                        self.copy_a(dest, ia, na, &tmp[at(ib)]);
                        return Ok(());
                    }
                    let k = match gallop_left(self.less, &self.v[at(ia)], &tmp[..nb], nb - 1) {
                        Ok(k) => nb - k,
                        Err(e) => {
                            result = Err(e);
                            break 'done;
                        }
                    };
                    bcount = k as isize;
                    if k > 0 {
                        dest -= k as isize;
                        ib -= k as isize;
                        for j in 1..=k as isize {
                            self.v[at(dest + j)] = tmp[at(ib + j)].clone();
                        }
                        nb -= k;
                        if nb == 1 {
                            self.copy_a(dest, ia, na, &tmp[at(ib)]);
                            return Ok(());
                        }
                        if nb == 0 {
                            break 'done;
                        }
                    }
                    self.v[at(dest)] = self.v[at(ia)].clone();
                    dest -= 1;
                    ia -= 1;
                    na -= 1;
                    if na == 0 {
                        break 'done;
                    }
                    if !(acount >= MIN_GALLOP || bcount >= MIN_GALLOP) {
                        break;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        }
        if nb > 0 {
            let start = at(dest - (nb as isize - 1));
            self.v[start..start + nb].clone_from_slice(&tmp[..nb]);
        }
        result
    }

    /// merge_hi's `CopyA`: the rest of A slides right, then B's first.
    fn copy_a(&mut self, dest: isize, ia: isize, na: usize, first: &T) {
        let na = na as isize;
        for j in (1 - na..=0).rev() {
            self.v[(dest + j) as usize] = self.v[(ia + j) as usize].clone();
        }
        self.v[(dest - na) as usize] = first.clone();
    }
}

#[cfg(test)]
mod tests;
