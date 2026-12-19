//! DPLL helpers over borrowed host sets. The host owns set iteration and
//! arithmetic (including wide integers and callbacks), not the algorithm,
//! polarity/tie policy or intermediate reference lifetimes.
use crate::SetFast;

/// Operations on live borrowed host objects. New objects and iterated items
/// are owned; list/tuple indexed items are borrowed. Null is the allocation
/// or operation error token (also used for an exhausted iterator).
///
/// # Safety
/// Call only inside the live, attached host runtime, with correct ownership
/// and container kinds. The kernel releases each owned handle once.
#[allow(clippy::missing_safety_doc)]
pub unsafe trait Host {
    type Object: Copy + PartialEq;
    fn null() -> Self::Object;
    fn is_null(p: Self::Object) -> bool {
        p == Self::null()
    }
    unsafe fn is_list(p: Self::Object) -> bool;
    unsafe fn is_tuple(p: Self::Object) -> bool;
    unsafe fn is_set(p: Self::Object) -> bool;
    unsafe fn error_pending() -> bool;
    unsafe fn empty_set() -> Self::Object;
    unsafe fn empty_list() -> Self::Object;
    unsafe fn pair(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn release(p: Self::Object);
    unsafe fn retain(p: Self::Object);
    unsafe fn neg(p: Self::Object) -> Self::Object;
    unsafe fn set_add(p: Self::Object, v: Self::Object) -> i32;
    unsafe fn list_len(p: Self::Object) -> isize;
    unsafe fn tuple_len(p: Self::Object) -> isize;
    unsafe fn list_item(p: Self::Object, i: isize) -> Self::Object;
    unsafe fn tuple_item(p: Self::Object, i: isize) -> Self::Object;
    unsafe fn contains(p: Self::Object, v: Self::Object) -> i32;
    unsafe fn sub(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn append(p: Self::Object, v: Self::Object) -> i32;
    unsafe fn true_value() -> Self::Object;
    unsafe fn false_value() -> Self::Object;
    unsafe fn none() -> Self::Object;
    unsafe fn iter(p: Self::Object) -> Self::Object;
    unsafe fn next(it: Self::Object) -> Self::Object;
    unsafe fn sequence_len(p: Self::Object) -> isize;
    unsafe fn owned_item(p: Self::Object, i: isize) -> Self::Object;
    unsafe fn clear_error();
    unsafe fn join(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn intersect(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn set_contains(p: Self::Object, v: Self::Object) -> i32;
}

pub struct Kernel<H>(std::marker::PhantomData<H>);
impl<H: Host> Kernel<H> {
    /// `f(x)` of a new reference `x` (NULL passed on), which it releases.
    unsafe fn with(x: H::Object, f: impl FnOnce(H::Object) -> H::Object) -> H::Object {
        if H::is_null(x) {
            return x;
        }
        let r = f(x);
        // SAFETY: our reference.
        unsafe { H::release(x) };
        r
    }

    /// `[clause - {-s} for clause in clauses if s not in clause]` of an exact
    /// `list` or `tuple` of clauses.
    unsafe fn unit_propagate(clauses: H::Object, s: H::Object) -> Option<H::Object> {
        // SAFETY: live borrowed objects, attached.
        unsafe {
            let list = H::is_list(clauses);
            if !list && !H::is_tuple(clauses) {
                return None;
            }
            let negated = H::empty_set();
            if H::is_null(negated) {
                return Some(negated);
            }
            let neg = H::neg(s);
            if H::is_null(neg) || H::set_add(negated, neg) != 0 {
                if !H::is_null(neg) {
                    H::release(neg);
                }
                H::release(negated);
                return Some(H::null());
            }
            H::release(neg);
            let out = H::empty_list();
            let mut ok = !H::is_null(out);
            let mut i = 0;
            loop {
                if !ok {
                    break;
                }
                // The current length (a list may change while Python runs).
                let n = if list {
                    H::list_len(clauses)
                } else {
                    H::tuple_len(clauses)
                };
                if i >= n {
                    break;
                }
                let c = if list {
                    H::list_item(clauses, i)
                } else {
                    H::tuple_item(clauses, i)
                };
                H::retain(c);
                ok = match H::contains(c, s) {
                    -1 => false,
                    1 => true,
                    _ => {
                        let d = H::sub(c, negated);
                        !H::is_null(d) && {
                            let r = H::append(out, d);
                            H::release(d);
                            r == 0
                        }
                    }
                };
                H::release(c);
                i += 1;
            }
            H::release(negated);
            if ok {
                return Some(out);
            }
            if !H::is_null(out) {
                H::release(out);
            }
            Some(H::null())
        }
    }

    /// `(p, value)`.
    unsafe fn pair(p: H::Object, value: bool) -> H::Object {
        // SAFETY: a live `p`, attached.
        unsafe {
            let b = if value {
                H::true_value()
            } else {
                H::false_value()
            };
            H::pair(p, b)
        }
    }

    /// The first item `p` of `found` with `-p` not in `other`: `(p, true)`
    /// if `positive` else `(-p, false)`; Ok(None) if there is none, Err on an
    /// exception.
    unsafe fn first_pure(
        found: H::Object,
        other: H::Object,
        positive: bool,
    ) -> Result<Option<H::Object>, ()> {
        // SAFETY: live objects, attached.
        unsafe {
            let it = H::iter(found);
            if H::is_null(it) {
                return Err(());
            }
            loop {
                let p = H::next(it);
                if H::is_null(p) {
                    H::release(it);
                    return if !H::error_pending() {
                        Ok(None)
                    } else {
                        Err(())
                    };
                }
                let neg = H::neg(p);
                let has = if H::is_null(neg) {
                    -1
                } else {
                    H::contains(other, neg)
                };
                let r = match has {
                    -1 => Err(()),
                    0 if positive => Ok(Some(Self::pair(p, true))),
                    0 => Ok(Some(Self::pair(neg, false))),
                    _ => Ok(None),
                };
                if !H::is_null(neg) {
                    H::release(neg);
                }
                H::release(p);
                match r {
                    Ok(None) => {}
                    Ok(Some(t)) if H::is_null(t) => {
                        H::release(it);
                        return Err(());
                    }
                    done => {
                        H::release(it);
                        return done;
                    }
                }
            }
        }
    }

    /// SymPy's `find_pure_symbol_int_repr(symbols, unknown_clauses)`:
    /// `all_symbols = set().union(*unknown_clauses)`, its intersections with
    /// `symbols` and `[-s for s in symbols]`, then the first pure literal.
    unsafe fn find_pure_symbol(symbols: H::Object, clauses: H::Object) -> Option<H::Object> {
        // SAFETY: live borrowed objects, attached.
        unsafe {
            // Only an exact list or tuple of clauses (`*unknown_clauses`).
            if !H::is_list(clauses) && !H::is_tuple(clauses) {
                return None;
            }
            // `set().union(*unknown_clauses)`: `|=` of each clause (the same
            // `set_update_internal`); a clause that is not a set goes to the
            // kernel.
            let n = H::sequence_len(clauses);
            for i in 0..n {
                let c = H::owned_item(clauses, i);
                let set = !H::is_null(c) && H::is_set(c);
                if !H::is_null(c) {
                    H::release(c);
                }
                if !set {
                    if H::is_null(c) {
                        H::clear_error();
                    }
                    return None;
                }
            }
            let mut all = H::empty_set();
            let mut i = 0;
            while !H::is_null(all) && i < H::sequence_len(clauses) {
                let c = H::owned_item(clauses, i);
                let r = if H::is_null(c) {
                    c
                } else {
                    Self::with(c, |c| H::join(all, c))
                };
                H::release(all);
                all = r;
                i += 1;
            }
            if H::is_null(all) {
                return Some(all);
            }
            // `all.intersection(other)`: `all & other` of a set; of another
            // iterable, its items `all` holds, added in its order (CPython's
            // loop for a non-set argument).
            let intersect = |other: H::Object| -> H::Object {
                if H::is_set(other) {
                    return H::intersect(all, other);
                }
                let out = H::empty_set();
                let it = H::iter(other);
                if H::is_null(out) || H::is_null(it) {
                    for o in [out, it] {
                        if !H::is_null(o) {
                            H::release(o);
                        }
                    }
                    return H::null();
                }
                let mut ok;
                loop {
                    let x = H::next(it);
                    if H::is_null(x) {
                        ok = !H::error_pending();
                        break;
                    }
                    ok = match H::set_contains(all, x) {
                        -1 => false,
                        0 => true,
                        _ => H::set_add(out, x) == 0,
                    };
                    H::release(x);
                    if !ok {
                        break;
                    }
                }
                H::release(it);
                if ok {
                    out
                } else {
                    H::release(out);
                    H::null()
                }
            };
            let found_pos = intersect(symbols);
            // `[-s for s in symbols]`
            let negs = H::empty_list();
            let mut ok = !H::is_null(found_pos) && !H::is_null(negs);
            if ok {
                let it = H::iter(symbols);
                ok = !H::is_null(it);
                while ok {
                    let s = H::next(it);
                    if H::is_null(s) {
                        ok = !H::error_pending();
                        break;
                    }
                    let n = H::neg(s);
                    H::release(s);
                    ok = !H::is_null(n) && {
                        let r = H::append(negs, n);
                        H::release(n);
                        r == 0
                    };
                }
                if !H::is_null(it) {
                    H::release(it);
                }
            }
            let found_neg = if ok { intersect(negs) } else { H::null() };
            ok = ok && !H::is_null(found_neg);
            let result = if !ok {
                Err(())
            } else {
                match Self::first_pure(found_pos, found_neg, true) {
                    Ok(None) => Self::first_pure(found_neg, found_pos, false),
                    r => r,
                }
            };
            for o in [all, found_pos, negs, found_neg] {
                if !H::is_null(o) {
                    H::release(o);
                }
            }
            Some(match result {
                Ok(Some(t)) => t,
                Ok(None) => H::pair(H::none(), H::none()),
                Err(()) => H::null(),
            })
        }
    }

    /// Run `fast` on the positional `args`: a new reference (NULL with the
    /// exception set), or None for the kernel.
    ///
    /// # Safety
    /// Called while attached to the host, with live borrowed arguments.
    pub unsafe fn run(fast: SetFast, first: H::Object, second: H::Object) -> Option<H::Object> {
        // SAFETY: the caller's contract.
        unsafe {
            match fast {
                SetFast::UnitPropagateIntRepr => Self::unit_propagate(first, second),
                SetFast::FindPureSymbolIntRepr => Self::find_pure_symbol(first, second),
            }
        }
    }
}
