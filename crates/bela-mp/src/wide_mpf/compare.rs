// Comparison

/// `mpf_eq(s, t)`: tuple equality, except that nan is unequal to all.
pub fn mpf_eq(s: &Mpf, t: &Mpf) -> bool {
    if (s.man.is_zero() || t.man.is_zero()) && (s.is_nan() || t.is_nan()) {
        return false;
    }
    s == t
}

/// `mpf_sign(s)`.
pub fn mpf_sign(s: &Mpf) -> i32 {
    if s.man.is_zero() {
        if s.is_inf() {
            return 1;
        }
        if s.is_ninf() {
            return -1;
        }
        return 0;
    }
    if s.sign == 1 { -1 } else { 1 }
}

/// `mpf_cmp(s, t)`: -1, 0 or 1.
pub fn mpf_cmp(s: &Mpf, t: &Mpf) -> i32 {
    if s.man.is_zero() || t.man.is_zero() {
        if *s == Mpf::zero() {
            return -mpf_sign(t);
        }
        if *t == Mpf::zero() {
            return mpf_sign(s);
        }
        if s == t {
            return 0;
        }
        if t.is_nan() {
            return 1;
        }
        if s.is_inf() {
            return 1;
        }
        if t.is_ninf() {
            return 1;
        }
        return -1;
    }
    if s.sign != t.sign {
        return if s.sign == 0 { 1 } else { -1 };
    }
    if s.exp.clone() == t.exp.clone() {
        if s.man == t.man {
            return 0;
        }
        return if (s.man > t.man) != (s.sign == 1) {
            1
        } else {
            -1
        };
    }
    let a = s.bc + s.exp.clone();
    let b = t.bc + t.exp.clone();
    if s.sign == 1 {
        if a < b {
            return 1;
        }
        if a > b {
            return -1;
        }
    } else {
        if a < b {
            return -1;
        }
        if a > b {
            return 1;
        }
    }
    // Equal magnitudes imply the alignment shift is bounded by mantissa sizes.
    let ordering = if s.exp > t.exp {
        shl(
            &s.man,
            (&s.exp - &t.exp).to_i64().expect("bounded alignment"),
        )
        .cmp(&t.man)
    } else {
        s.man.cmp(&shl(
            &t.man,
            (&t.exp - &s.exp).to_i64().expect("bounded alignment"),
        ))
    };
    let direction = if ordering.is_lt() { -1 } else { 1 };
    if s.sign == 1 { -direction } else { direction }
}

pub fn mpf_lt(s: &Mpf, t: &Mpf) -> bool {
    !(s.is_nan() || t.is_nan()) && mpf_cmp(s, t) < 0
}
pub fn mpf_le(s: &Mpf, t: &Mpf) -> bool {
    !(s.is_nan() || t.is_nan()) && mpf_cmp(s, t) <= 0
}
pub fn mpf_gt(s: &Mpf, t: &Mpf) -> bool {
    !(s.is_nan() || t.is_nan()) && mpf_cmp(s, t) > 0
}
pub fn mpf_ge(s: &Mpf, t: &Mpf) -> bool {
    !(s.is_nan() || t.is_nan()) && mpf_cmp(s, t) >= 0
}
