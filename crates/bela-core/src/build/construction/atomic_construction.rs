use super::*;

impl Context {
    pub fn symbol(&self, name: &str) -> Expr {
        self.new_symbol(name)
    }

    pub fn number(&self, n: Number) -> Expr {
        if let Number::Integer(Integer::Small(v)) = &n
            && let Some(e) = self.pinned_small_int(*v)
        {
            return e;
        }
        if let Number::Rational(r) = &n
            && r.numer().is_one()
            && r.denom() == &Integer::Small(2)
            && let Some(e) = self.pinned_half()
        {
            return e;
        }
        self.intern(Node::Number(n))
    }

    /// The global context's `1/2` (`sqrt`'s exponent), pinned as the small
    /// integers are.
    fn pinned_half(&self) -> Option<Expr> {
        static PINNED: std::sync::OnceLock<Expr> = std::sync::OnceLock::new();
        if !std::sync::Arc::ptr_eq(&self.0, &Context::global().0) {
            return None;
        }
        Some(
            PINNED
                .get_or_init(|| {
                    let half = Number::rational(Integer::ONE, Integer::Small(2))
                        .expect("nonzero denominator");
                    Context::global().intern(Node::Number(half))
                })
                .clone(),
        )
    }

    /// The global context's constants (`pi`, `oo`, `S.true`, ...), pinned
    /// as the small integers are: a comparison's boolean result and every
    /// `pi` an operator meets skip the intern table.
    fn pinned_special(&self, s: Special) -> Option<Expr> {
        static PINNED: std::sync::OnceLock<Vec<Expr>> = std::sync::OnceLock::new();
        if !std::sync::Arc::ptr_eq(&self.0, &Context::global().0) {
            return None;
        }
        let table = PINNED.get_or_init(|| {
            let g = Context::global();
            Special::ALL
                .iter()
                .map(|s| g.intern(Node::Special(*s)))
                .collect()
        });
        Special::ALL
            .iter()
            .position(|t| *t == s)
            .map(|i| table[i].clone())
    }

    /// The global context's small integers (as CPython's): interned once
    /// and kept alive, so the commonest constants (`x**2`'s exponent,
    /// `0`, `1`) are not interned and freed again on every use.
    fn pinned_small_int(&self, v: i64) -> Option<Expr> {
        const LO: i64 = -5;
        const HI: i64 = 256;
        static PINNED: std::sync::OnceLock<Vec<Expr>> = std::sync::OnceLock::new();
        if !(LO..=HI).contains(&v) || !std::sync::Arc::ptr_eq(&self.0, &Context::global().0) {
            return None;
        }
        let table = PINNED.get_or_init(|| {
            let g = Context::global();
            (LO..=HI)
                .map(|i| g.intern(Node::Number(Number::Integer(Integer::Small(i)))))
                .collect()
        });
        Some(table[(v - LO) as usize].clone())
    }

    pub fn integer(&self, v: impl Into<Integer>) -> Expr {
        self.number(Number::Integer(v.into()))
    }

    pub fn rational(&self, num: impl Into<Integer>, den: impl Into<Integer>) -> Result<Expr> {
        Number::rational(num.into(), den.into())
            .map(|n| self.number(n))
            .ok_or(Error::ZeroDenominator)
    }

    /// A float, as SymPy's `Float(v)`: infinities become `oo` and `-oo`, and
    /// NaN becomes `nan`.
    pub fn float(&self, v: f64) -> Expr {
        if v == 0.0 {
            // `Float(0.0)` keeps its float type (only arithmetic results
            // collapse to the integer 0).
            return self.number(Number::float(0.0).unwrap());
        }
        Coeff::from_f64(v).expr(self)
    }

    pub fn special(&self, s: Special) -> Expr {
        if let Some(e) = self.pinned_special(s) {
            return e;
        }
        self.intern(Node::Special(s))
    }

    pub fn zero(&self) -> Expr {
        self.integer(0)
    }

    pub fn one(&self) -> Expr {
        self.integer(1)
    }

    pub fn nan(&self) -> Expr {
        self.special(Special::NaN)
    }

    pub fn zoo(&self) -> Expr {
        self.special(Special::ComplexInfinity)
    }

    pub fn imaginary_unit(&self) -> Expr {
        self.special(Special::ImaginaryUnit)
    }

    pub fn int(&self, v: i64) -> Expr {
        self.integer(v)
    }

    pub fn rat(&self, p: Integer, q: Integer) -> Expr {
        self.number(Number::rational(p, q).expect("nonzero denominator"))
    }
}
