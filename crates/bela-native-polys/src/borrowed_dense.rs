//! Borrowed polynomial policies. Specialize the host primitives at
//! compile time; no owned Value conversion or virtual dispatch per coefficient.
use crate::DenseFast;
use crate::ops::polys::dense::basic::{descend_single, ground_edge, ground_p_none, nest_with};

/// The interpreter's primitive operations. Coefficient operators may invoke
/// user code, mutate operand lists and set the host exception. Allocations
/// and held items return owned handles, or a null handle on exception.
///
/// # Safety
/// Call only with a live host runtime and the documented borrowed/owned
/// handles. `set_list_item` consumes the supplied owned item. All other
/// arguments are borrowed except the single owned reference in `release`.
#[allow(clippy::missing_safety_doc)]
pub unsafe trait Host {
    type Object: Copy + PartialEq;
    fn null() -> Self::Object;
    fn is_null(p: Self::Object) -> bool {
        p == Self::null()
    }
    unsafe fn seq_len(p: Self::Object) -> Option<isize>;
    unsafe fn borrowed_item(p: Self::Object, i: isize) -> Self::Object;
    unsafe fn owned_item(p: Self::Object, i: isize) -> Self::Object;
    unsafe fn slice(p: Self::Object, start: isize, end: isize) -> Self::Object;
    unsafe fn retain(p: Self::Object);
    unsafe fn release(p: Self::Object);
    unsafe fn is_list(p: Self::Object) -> bool;
    unsafe fn tuple_len(p: Self::Object) -> Option<isize>;
    unsafe fn tuple(n: isize) -> Self::Object;
    /// Consume `v` into a slot of a new tuple.
    unsafe fn set_tuple_item(p: Self::Object, i: isize, v: Self::Object);
    unsafe fn greater(a: Self::Object, b: Self::Object) -> i32;
    unsafe fn is_int(p: Self::Object) -> bool;
    unsafe fn level_word(p: Self::Object) -> Option<i64>;
    unsafe fn small_int(p: Self::Object) -> Option<i64>;
    unsafe fn word(n: isize) -> Self::Object;
    unsafe fn integer(n: i64) -> Self::Object;
    unsafe fn ninf() -> Self::Object;
    unsafe fn none() -> Self::Object;
    unsafe fn true_value() -> Self::Object;
    unsafe fn false_value() -> Self::Object;
    unsafe fn truth(p: Self::Object) -> i32;
    unsafe fn not(p: Self::Object) -> i32;
    unsafe fn list(n: isize) -> Self::Object;
    unsafe fn set_list_item(p: Self::Object, i: isize, v: Self::Object);
    unsafe fn add(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn sub(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn neg(a: Self::Object) -> Self::Object;
    unsafe fn mul(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn floor_div(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn imul(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn iadd(a: Self::Object, b: Self::Object) -> Self::Object;
    unsafe fn less_equal(a: Self::Object, b: Self::Object) -> i32;
    unsafe fn dict() -> Self::Object;
    unsafe fn set_dict_item(d: Self::Object, k: Self::Object, v: Self::Object) -> i32;
    /// Exact built-in integer or rational domain, not a domain lookalike.
    unsafe fn integer_domain(p: Self::Object) -> Option<bool>;
    unsafe fn domain_zero(p: Self::Object) -> Self::Object;
}

const MAX_LEVEL: i64 = 64;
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

    /// `op(f[i], g[j])` of held items.
    unsafe fn pair(
        f: H::Object,
        i: isize,
        g: H::Object,
        j: isize,
        op: impl FnOnce(H::Object, H::Object) -> H::Object,
    ) -> H::Object {
        // SAFETY: live sequences.
        unsafe {
            Self::with(H::owned_item(f, i), |a| {
                Self::with(H::owned_item(g, j), |b| op(a, b))
            })
        }
    }

    /// `bool(f[i])` of a held item: 1, 0, or -1 with the exception set.
    unsafe fn truth(f: H::Object, i: isize) -> i32 {
        // SAFETY: a live sequence.
        unsafe {
            let x = H::owned_item(f, i);
            if H::is_null(x) {
                return -1;
            }
            let r = H::truth(x);
            H::release(x);
            r
        }
    }

    /// Hold one reference across a host callback that can mutate the inputs.
    unsafe fn hold(p: H::Object) -> H::Object {
        unsafe { H::retain(p) };
        p
    }

    /// Small exact traversal level. Larger or custom host integers use the general kernel.
    unsafe fn level(p: H::Object) -> Option<i64> {
        let n = unsafe { H::level_word(p) }?;
        (0..=MAX_LEVEL).contains(&n).then_some(n)
    }
    /// `len(f) - 1` as a Python `int`.
    unsafe fn degree_of(n: isize) -> H::Object {
        // SAFETY: plain allocation.
        unsafe { H::word(n - 1) }
    }

    /// `dmp_zero_p(f, u)`: Some(Ok(zero)), Some(Err(())) with the exception
    /// set, or None where `len` meets a non-sequence (the kernel's case).
    unsafe fn zero_p(f: H::Object, u: i64) -> Option<Result<bool, ()>> {
        // SAFETY: live objects. Traversal itself calls no Python code.
        unsafe {
            let f = descend_single(f, u, |f| {
                let n = H::seq_len(f).ok_or(())?;
                Ok::<_, ()>((n == 1).then(|| H::borrowed_item(f, 0)))
            })
            .ok()?;
            let Some(f) = f else {
                return Some(Ok(false));
            };
            // Exact containers have no truth callback: inspect their borrowed
            // length without refcount traffic or a generic numeric dispatch.
            if let Some(n) = H::seq_len(f) {
                return Some(Ok(n == 0));
            }
            // Held while `__bool__` runs (it may change the lists).
            H::retain(f);
            let r = H::not(f);
            H::release(f);
            match r {
                -1 => Some(Err(())),
                r => Some(Ok(r == 1)),
            }
        }
    }

    /// Wrap a new reference in a singleton list, consuming it even on failure.
    unsafe fn singleton(r: H::Object) -> H::Object {
        // SAFETY: our owned reference; SetItem steals it.
        unsafe {
            if H::is_null(r) {
                return r;
            }
            let l = H::list(1);
            if H::is_null(l) {
                H::release(r);
            } else {
                H::set_list_item(l, 0, r);
            }
            l
        }
    }

    /// `dmp_zero(u)` with the kernel's nesting rule and the host's allocator.
    unsafe fn zero(u: i64) -> H::Object {
        // SAFETY: plain allocations; a NULL is passed on.
        unsafe { nest_with(H::list(0), u, |r| Self::singleton(r)) }
    }

    /// `Self::dup_strip(f)` of an exact `list` or `tuple` of length `n`.
    unsafe fn dup_strip(f: H::Object, n: isize) -> H::Object {
        // SAFETY: a live sequence.
        unsafe {
            // `if not f or f[0]: return f`
            if n == 0 {
                return Self::hold(f);
            }
            match Self::truth(f, 0) {
                -1 => return H::null(),
                1 => return Self::hold(f),
                _ => {}
            }
            let mut i = 0;
            while i < H::seq_len(f).unwrap_or(0) {
                match Self::truth(f, i) {
                    -1 => return H::null(),
                    1 => break,
                    _ => i += 1,
                }
            }
            H::slice(f, i, H::seq_len(f).unwrap_or(0))
        }
    }

    /// `Self::dmp_strip(f, u)`, or None for the kernel.
    unsafe fn dmp_strip(f: H::Object, u: i64) -> Option<H::Object> {
        // SAFETY: a live object.
        unsafe {
            let n = H::seq_len(f)?;
            if u == 0 {
                return Some(Self::dup_strip(f, n));
            }
            match Self::zero_p(f, u)? {
                Err(()) => return Some(H::null()),
                Ok(true) => return Some(Self::hold(f)),
                Ok(false) => {}
            }
            let mut i = 0;
            while i < H::seq_len(f).unwrap_or(0) {
                let c = Self::hold(H::borrowed_item(f, i));
                let z = Self::zero_p(c, u - 1);
                H::release(c);
                match z? {
                    Err(()) => return Some(H::null()),
                    Ok(false) => break,
                    Ok(true) => i += 1,
                }
            }
            let n = H::seq_len(f).unwrap_or(0);
            Some(if i == n {
                Self::zero(u)
            } else {
                H::slice(f, i, n)
            })
        }
    }

    /// A new list of `n` items made by `make(j)` (a new reference, or NULL
    /// with the exception set, which drops the list).
    unsafe fn build(n: isize, mut make: impl FnMut(isize) -> H::Object) -> H::Object {
        // SAFETY: a new list of NULL slots, each set once; dropped with the
        // slots set so far on an error (list dealloc skips NULLs).
        unsafe {
            let l = H::list(n);
            if H::is_null(l) {
                return l;
            }
            for j in 0..n {
                let x = make(j);
                if H::is_null(x) {
                    H::release(l);
                    return x;
                }
                H::set_list_item(l, j, x);
            }
            l
        }
    }

    /// `dup_add(f, g, K)` (`sub`: `dup_sub`) of exact lists.
    unsafe fn add(f: H::Object, g: H::Object, sub: bool) -> Option<H::Object> {
        // SAFETY: live objects.
        unsafe {
            let nf = H::seq_len(f)?;
            if nf == 0 && !sub {
                // `if not f: return g`, whatever `g` is.
                return Some(Self::hold(g));
            }
            let ng = H::seq_len(g)?;
            // `h + [...]` with `h` a slice of the longer one: a tuple's slice
            // can't be concatenated with a list (the kernel raises it).
            let longer = if nf > ng { f } else { g };
            if nf != ng && nf != 0 && ng != 0 && !H::is_list(longer) && !(sub && ng > nf) {
                return None;
            }
            let neg = |x: H::Object| H::neg(x);
            let op = |a: H::Object, b: H::Object| {
                if sub { H::sub(a, b) } else { H::add(a, b) }
            };
            if nf == 0 {
                // `return g` (`dup_neg(g, K)`: `[-c for c in g]`)
                return Some(if sub {
                    Self::build(ng, |j| Self::with(H::owned_item(g, j), neg))
                } else {
                    Self::hold(g)
                });
            }
            if ng == 0 {
                return Some(Self::hold(f));
            }
            if nf == ng {
                let h = Self::build(nf, |j| Self::pair(f, j, g, j, op));
                if H::is_null(h) {
                    return Some(h);
                }
                let r = Self::dup_strip(h, nf);
                H::release(h);
                return Some(r);
            }
            // `h + [a op b for a, b in zip(f[k:], g)]` with `h = f[:k]` (or
            // `h = dup_neg(g[:k])` / `g[:k]` when `g` is longer).
            let k = (nf - ng).abs();
            Some(if nf > ng {
                Self::build(nf, |j| {
                    if j < k {
                        H::owned_item(f, j)
                    } else {
                        Self::pair(f, j, g, j - k, op)
                    }
                })
            } else {
                Self::build(ng, |j| {
                    if j < k {
                        if sub {
                            Self::with(H::owned_item(g, j), neg)
                        } else {
                            H::owned_item(g, j)
                        }
                    } else {
                        Self::pair(f, j - k, g, j, op)
                    }
                })
            })
        }
    }

    /// `Self::gf_int(a, p)` of a held coefficient: `a if a <= p // 2 else a - p`
    /// (`half` is `p // 2`). A new reference, or NULL with the exception set.
    unsafe fn gf_int(a: H::Object, p: H::Object, half: H::Object) -> H::Object {
        // SAFETY: live objects.
        unsafe {
            if let (Some(av), Some(pv), Some(hv)) =
                (H::small_int(a), H::small_int(p), H::small_int(half))
            {
                if av <= hv {
                    return Self::hold(a);
                }
                if let Some(d) = av.checked_sub(pv) {
                    return H::integer(d);
                }
            }
            match H::less_equal(a, half) {
                -1 => H::null(),
                1 => Self::hold(a),
                _ => H::sub(a, p),
            }
        }
    }

    /// `result[k] = a` if `a` is true: whether it succeeded (else the
    /// exception is set).
    unsafe fn put_true(result: H::Object, k: isize, a: H::Object) -> bool {
        // SAFETY: live objects.
        unsafe {
            match H::truth(a) {
                -1 => false,
                0 => true,
                _ => {
                    let key = H::word(k);
                    if H::is_null(key) {
                        return false;
                    }
                    let r = H::set_dict_item(result, key, a);
                    H::release(key);
                    r == 0
                }
            }
        }
    }

    /// `Self::gf_to_dict(f, p, symmetric=True)` of an exact `list`/`tuple` `f` and
    /// an exact `int` `p`: SymPy's loop (`n = len(f) - 1`; for `k` in
    /// `range(n + 1)`, `a = Self::gf_int(f[n - k], p)` if `symmetric` else
    /// `f[n - k]`; `result[k] = a` when `a` is true).
    unsafe fn gf_to_dict(
        f: H::Object,
        p: H::Object,
        symmetric: Option<H::Object>,
    ) -> Option<H::Object> {
        // SAFETY: live objects.
        unsafe {
            let len = H::seq_len(f)?;
            if !H::is_int(p) {
                return None;
            }
            let sym = match symmetric {
                None => true,
                Some(s) => match H::truth(s) {
                    -1 => return Some(H::null()),
                    t => t != 0,
                },
            };
            let half = if sym {
                let h = Self::with(H::integer(2), |two| H::floor_div(p, two));
                if H::is_null(h) {
                    return Some(h);
                }
                h
            } else {
                H::null()
            };
            let result = H::dict();
            let mut ok = !H::is_null(result);
            let n = len - 1;
            let mut k = 0;
            while ok && k <= n {
                let a = Self::with(H::owned_item(f, n - k), |c| {
                    if sym {
                        Self::gf_int(c, p, half)
                    } else {
                        Self::hold(c)
                    }
                });
                ok = !H::is_null(a) && Self::put_true(result, k, a);
                if !H::is_null(a) {
                    H::release(a);
                }
                k += 1;
            }
            if !H::is_null(half) {
                H::release(half);
            }
            if ok {
                return Some(result);
            }
            if !H::is_null(result) {
                H::release(result);
            }
            Some(H::null())
        }
    }

    /// Borrowed Horner evaluation for the two exact coefficient domains.
    #[inline(never)]
    unsafe fn eval(f: H::Object, a: H::Object, domain: H::Object) -> Option<H::Object> {
        // SAFETY: the dispatch holds the operands for this entire call.
        unsafe {
            // Over `ZZ` (`K.zero` is the `int` 0), `a` non-zero:
            // `result = K.zero; for c in f: result *= a; result += c`.
            let n = H::seq_len(f)?;
            let zz = H::integer_domain(domain)?;
            let word = if zz { H::small_int(a) } else { None };
            // Testing an exact integer's truth has no host callback. For
            // other objects retain the host's original truth/error path.
            match word {
                Some(0) => return None,
                Some(_) => {}
                None => match H::truth(a) {
                    -1 => return Some(H::null()),
                    0 => return None,
                    _ => {}
                },
            }
            // Exact word-sized ints: Python's int arithmetic in machine
            // words while nothing overflows (no object per step).
            let mut j = 0;
            let mut acc: i64 = 0;
            if !zz {
                // `K.zero` of `QQ` (its element type's zero).
                let mut r = H::domain_zero(domain);
                while !H::is_null(r) && j < H::seq_len(f).unwrap_or(0) {
                    let m = H::imul(r, a);
                    H::release(r);
                    r = Self::with(m, |m| Self::with(H::owned_item(f, j), |c| H::iadd(m, c)));
                    j += 1;
                }
                return Some(r);
            }
            if let Some(av) = word {
                while j < n {
                    let Some(c) = H::small_int(H::borrowed_item(f, j)) else {
                        break;
                    };
                    let Some(next) = acc.checked_mul(av).and_then(|m| m.checked_add(c)) else {
                        break;
                    };
                    acc = next;
                    j += 1;
                }
                // Exact integers call no user code. When the entire input was
                // evaluated in machine words, do not re-enter the host loop.
                if j == n {
                    return Some(H::integer(acc));
                }
            }
            let mut r = H::integer(acc);
            // `for c in f` (a list's iterator ends at its current end).
            while !H::is_null(r) && j < H::seq_len(f).unwrap_or(0) {
                let m = H::imul(r, a);
                H::release(r);
                r = Self::with(m, |m| Self::with(H::owned_item(f, j), |c| H::iadd(m, c)));
                j += 1;
            }
            Some(r)
        }
    }

    /// Run the shortcut `fast` on the positional `args`: a new reference (NULL
    /// with the exception set, as SymPy's code raises it), or None for the
    /// trampoline's path and the kernel.
    ///
    /// # Safety
    /// The host is attached; `args` addresses `nargs` live borrowed handles.
    /// Zip exact tuples without allocating iterators or wrapping each
    /// exponent in a host `Value`. Tuples keep the items alive even if an
    /// exponent overload runs host code; non-tuples use the live iterator.
    unsafe fn monomial(a: H::Object, b: H::Object, lcm: bool) -> Option<H::Object> {
        unsafe {
            let n = H::tuple_len(a)?.min(H::tuple_len(b)?);
            let out = H::tuple(n);
            if H::is_null(out) {
                return Some(out);
            }
            for i in 0..n {
                let x = H::borrowed_item(a, i);
                let y = H::borrowed_item(b, i);
                let value = if lcm {
                    // Keep the first argument on ties (including unordered
                    // comparisons), just like max(x, y).
                    match H::greater(y, x) {
                        -1 => H::null(),
                        0 => Self::hold(x),
                        _ => Self::hold(y),
                    }
                } else {
                    H::add(x, y)
                };
                if H::is_null(value) {
                    H::release(out);
                    return Some(value);
                }
                H::set_tuple_item(out, i, value);
            }
            Some(out)
        }
    }

    /// A zero count does not read `args`.
    pub unsafe fn run(fast: DenseFast, args: *const H::Object, nargs: usize) -> Option<H::Object> {
        // SAFETY: each match arm checks its argument count before reading.
        unsafe {
            let arg = |i: usize| *args.add(i);
            match fast {
                DenseFast::MonomialMul | DenseFast::MonomialLcm if nargs == 2 => {
                    Self::monomial(arg(0), arg(1), fast == DenseFast::MonomialLcm)
                }
                DenseFast::LC | DenseFast::TC if nargs == 2 => {
                    let f = arg(0);
                    let n = H::seq_len(f)?;
                    if n == 0 {
                        return None;
                    }
                    Some(Self::hold(H::borrowed_item(
                        f,
                        if fast == DenseFast::LC { 0 } else { n - 1 },
                    )))
                }
                DenseFast::SdmLC if nargs == 2 => {
                    let f = arg(0);
                    if H::seq_len(f)? == 0 {
                        return None;
                    }
                    let first = H::borrowed_item(f, 0);
                    if H::seq_len(first)? < 2 {
                        return None;
                    }
                    Some(Self::hold(H::borrowed_item(first, 1)))
                }
                DenseFast::GfDegree if nargs == 1 => Some(Self::degree_of(H::seq_len(arg(0))?)),
                DenseFast::DupDegree if nargs == 1 => {
                    let n = H::seq_len(arg(0))?;
                    Some(if n == 0 {
                        H::ninf()
                    } else {
                        Self::degree_of(n)
                    })
                }
                DenseFast::DmpDegree if nargs == 2 => {
                    let (f, u) = (arg(0), Self::level(arg(1))?);
                    let n = H::seq_len(f)?;
                    Some(match Self::zero_p(f, u)? {
                        Err(()) => H::null(),
                        Ok(true) => H::ninf(),
                        Ok(false) => Self::degree_of(n),
                    })
                }
                DenseFast::Strip if nargs == 2 => Self::dmp_strip(arg(0), Self::level(arg(1))?),
                DenseFast::Add if nargs == 3 => Self::add(arg(0), arg(1), false),
                DenseFast::Sub if nargs == 3 => Self::add(arg(0), arg(1), true),
                DenseFast::MulGround if nargs == 3 => {
                    // `if not c or not f: return []` / `[cf * c for cf in f]`
                    let (f, c) = (arg(0), arg(1));
                    let n = H::seq_len(f)?;
                    match H::truth(c) {
                        -1 => return Some(H::null()),
                        0 => return Some(H::list(0)),
                        _ => {}
                    }
                    Some(Self::build(n, |j| {
                        Self::with(H::owned_item(f, j), |x| H::mul(x, c))
                    }))
                }
                DenseFast::Eval if nargs == 3 => Self::eval(arg(0), arg(1), arg(2)),
                DenseFast::ZeroP if nargs == 2 => {
                    Some(match Self::zero_p(arg(0), Self::level(arg(1))?)? {
                        Ok(zero) => Self::hold(if zero {
                            H::true_value()
                        } else {
                            H::false_value()
                        }),
                        Err(()) => H::null(),
                    })
                }
                DenseFast::Zero if nargs == 1 => Some(Self::zero(Self::level(arg(0))?)),
                DenseFast::Ground if nargs == 2 => {
                    let (c, u) = (arg(0), Self::level(arg(1))?);
                    Some(match H::truth(c) {
                        -1 => H::null(),
                        0 => Self::zero(u),
                        _ => nest_with(Self::hold(c), u + 1, |r| Self::singleton(r)),
                    })
                }
                DenseFast::GroundP if nargs == 3 && arg(1) == H::none() => {
                    let ground = ground_p_none(
                        arg(0),
                        Self::level(arg(2))?,
                        |f| {
                            let n = H::seq_len(f).ok_or(())?;
                            Ok::<_, ()>((n == 1).then(|| H::borrowed_item(f, 0)))
                        },
                        |f| H::seq_len(f).map(|n| n as usize).ok_or(()),
                    )
                    .ok()?;
                    Some(Self::hold(if ground {
                        H::true_value()
                    } else {
                        H::false_value()
                    }))
                }
                DenseFast::GroundLC | DenseFast::GroundTC if nargs == 3 => {
                    // Empty lists (K.zero), host sequences and malformed shapes
                    // take the kernel, before any host code or refcount change.
                    let f = ground_edge(arg(0), Self::level(arg(1))?, |f| {
                        let n = H::seq_len(f).filter(|n| *n > 0).ok_or(())?;
                        Ok::<_, ()>(H::borrowed_item(
                            f,
                            if fast == DenseFast::GroundLC {
                                0
                            } else {
                                n - 1
                            },
                        ))
                    })
                    .ok()?;
                    Some(Self::hold(f))
                }
                DenseFast::GfToDict if nargs == 2 => Self::gf_to_dict(arg(0), arg(1), None),
                DenseFast::GfToDict if nargs == 3 => Self::gf_to_dict(arg(0), arg(1), Some(arg(2))),
                _ => None,
            }
        }
    }
}
