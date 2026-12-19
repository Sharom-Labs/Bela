use super::*;

impl Kb<'_> {
    pub(super) fn load(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    pub(super) fn known(&self, f: Fact) -> Option<bool> {
        get(self.load(), f).flatten()
    }

    #[cfg(test)]
    pub(super) fn contains(&self, f: Fact) -> bool {
        get(self.load(), f).is_some()
    }

    /// `FactKB._tell`: record `f = v`. Returns whether anything changed.
    /// A contradiction (SymPy raises `InconsistentAssumptions`) keeps the
    /// first value.
    pub(super) fn tell(&self, f: Fact, v: Option<bool>) -> bool {
        let shift = 2 * f as u32;
        let mut cur = self.load();
        loop {
            match get(cur, f) {
                Some(Some(_)) => return false,
                Some(None) if v.is_none() => return false,
                _ => {}
            }
            let new = (cur & !(3 << shift)) | (encode(v) << shift);
            match self
                .0
                .compare_exchange_weak(cur, new, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => return true,
                Err(actual) => cur = actual,
            }
        }
    }

    /// `deduce_all_facts`, reporting whether every deduced fact agreed with
    /// what was already known.
    pub(super) fn deduce_checked(&self, facts: &[(Fact, bool)]) -> bool {
        self.deduce_all::<true>(facts)
    }

    /// `FactKB.deduce_all_facts`.
    pub(super) fn deduce(&self, facts: &[(Fact, bool)]) {
        self.deduce_all::<false>(facts);
    }

    fn deduce_all<const CHECKED: bool>(&self, facts: &[(Fact, bool)]) -> bool {
        let mut ok = true;
        // The first wave may contain arbitrarily many caller-supplied facts.
        // Later waves contain at most one conclusion per beta rule. Borrow the
        // first wave and keep subsequent waves on the stack, including duplicate
        // conclusions, in exactly the old sorted-trigger order.
        let mut pending = [(Fact::Algebraic, false); BETA_RULES.len()];
        let mut current = facts;
        loop {
            let mut triggers = [0u64; BETA_RULES.len().div_ceil(64)];
            for &(k, v) in current {
                if CHECKED {
                    if let Some(Some(cur)) = get(self.load(), k) {
                        ok &= cur == v;
                        continue;
                    }
                    self.tell(k, Some(v));
                } else if !self.tell(k, Some(v)) {
                    continue;
                }
                for &(key, value) in IMPLICATIONS[k as usize][v as usize] {
                    if CHECKED {
                        if let Some(Some(cur)) = get(self.load(), key) {
                            ok &= cur == value;
                        }
                    }
                    self.tell(key, Some(value));
                }
                for &b in BETA_TRIGGERS[k as usize][v as usize] {
                    triggers[b as usize / 64] |= 1u64 << (b % 64);
                }
            }
            let mut len = 0;
            for (word, mut bits) in triggers.into_iter().enumerate() {
                while bits != 0 {
                    let b = word * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let (cond, implied) = BETA_RULES[b];
                    if cond.iter().all(|&(k, v)| self.known(k) == Some(v)) {
                        pending[len] = implied;
                        len += 1;
                    }
                }
            }
            if len == 0 {
                return ok;
            }
            current = &pending[..len];
        }
    }

    pub(super) fn seed(&self, e: &Expr) {
        if self.load() & SEEDED != 0 {
            return;
        }
        match e.node() {
            crate::expr::Node::Symbol(s) => {
                self.deduce(s.assumptions());
                // An `is_<fact> = ...` class attribute of a user subclass
                // of `Symbol` answers that fact alone: it overrides the
                // property, with nothing deduced from it.
                if let Some(c) = s.subclass() {
                    for &(f, v) in &c.spec().given {
                        self.tell(f, Some(v));
                    }
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // The classes of `sympy.vector` know only their commutativity
            // (and some not even that).
            crate::expr::Node::Compound(k, _) if k.is_vector() => {
                if crate::vector_class::commutative_class(*k) {
                    self.deduce(&[(Fact::Commutative, true)]);
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // A user function's assumptions are its class's, never the
            // defaults of a built-in class that happens to share its name.
            // Without a commutativity of its own, an application commutes
            // when its arguments do (`Function._eval_is_commutative`).
            crate::expr::Node::Apply(h, _) if e.maybe_nc() => {
                let own = class_closure(h.given()).unwrap_or_default();
                self.deduce(&own);
                if !own.iter().any(|(f, _)| *f == Fact::Commutative) {
                    if let (_, Some(v)) = commutative(e) {
                        self.deduce(&[(Fact::Commutative, v)]);
                    }
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            crate::expr::Node::Apply(h, _) => self.deduce(h.assumptions()),
            // A user class's facts are its class's, with no default (SymPy
            // gives a plain `Expr` subclass no commutativity).
            crate::expr::Node::Opaque(c, a) => {
                self.deduce(c.assumptions());
                // A class whose instances share their first argument's
                // knowledge base (`self._assumptions = expr._assumptions`)
                // starts from every fact known about it.
                if c.has(crate::opaque::hooks::DELEGATE_FACTS)
                    && let Some(arg) = a.first()
                {
                    let kb = Kb(arg.fact_cell());
                    kb.seed(arg);
                    let bits = kb.load() & !SEEDED;
                    for f in Fact::ALL {
                        if let Some(v) = get(bits, f) {
                            self.tell(f, v);
                        }
                    }
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // The stats classes: a random symbol is finite and commutes as
            // its symbol does, the probability expressions commute (as
            // their expression); the others are Basics with no facts.
            crate::expr::Node::Compound(crate::expr::Compound::Ext(h), _)
                if let Some(facts) = crate::ext::family(h.family).seed_facts(e) =>
            {
                self.deduce(&facts);
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // A Tuple is not an expression: it has no facts at all, not
            // even commutativity.
            crate::expr::Node::Compound(
                crate::expr::Compound::Tuple
                | crate::expr::Compound::TupleArg
                | crate::expr::Compound::ExprCondPair,
                _,
            ) => {
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // These plain `Expr` subclasses have no class facts, not
            // even commutativity. A Limit does not inherit the operand's.
            crate::expr::Node::Compound(
                crate::expr::Compound::UnevaluatedExpr | crate::expr::Compound::Limit,
                _,
            ) => {
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // An extension class's default assumptions.
            crate::expr::Node::Compound(crate::expr::Compound::Ext(h), _)
                if let Some(facts) = crate::ext::family(h.family).facts(*h) =>
            {
                if !facts.is_empty() {
                    self.deduce(facts);
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // Nor is a Set or a Str.
            crate::expr::Node::Str(_) => {
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            crate::expr::Node::Compound(k, _) if k.is_set() => {
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // Booleans aren't expressions either; only And and Or have a
            // default (commutative=True).
            crate::expr::Node::Compound(k, _) if k.is_boolean() => {
                use crate::expr::Compound;
                if matches!(k, Compound::And | Compound::Or) {
                    self.deduce(&[(Fact::Commutative, true)]);
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            crate::expr::Node::Special(s) if s.is_boolean() => {
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // Function._eval_is_commutative is a handler, not an instance
            // fact. Seeding it early skips its prerequisite dispatch (and
            // potentially numerical exceptions) in subsequent _ask queries.
            crate::expr::Node::Func(f, args) => {
                self.deduce(class_defaults(class_of(e)));
                if matches!(f, crate::expr::Func::Asin | crate::expr::Func::Acos)
                    && super::handlers::trigonometric::coth_outside_unit(&args[0])
                {
                    // Record the exact branch domain before any numeric sign
                    // probe can round the tiny imaginary component to zero.
                    self.deduce(&[(Fact::ExtendedReal, false), (Fact::Complex, true)]);
                }
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            // `AssocOp` and `Pow` store `is_commutative` on the instance,
            // shadowing the property: it is never in the knowledge base
            // unless deduced. Add and Mul also have an
            // `_eval_is_commutative` handler, which `_ask` runs (and whose
            // prerequisites it queues) like any other.
            crate::expr::Node::Add(_) | crate::expr::Node::Mul(_) | crate::expr::Node::Pow(_) => {
                self.deduce(class_defaults(class_of(e)));
                self.0.fetch_or(SEEDED, Ordering::AcqRel);
                return;
            }
            _ => self.deduce(class_defaults(class_of(e))),
        }
        if e.maybe_nc() {
            // An instance of a user class, or an expression with a
            // noncommutative symbol, need not commute.
            let (slot, handler) = commutative(e);
            match handler {
                // `_eval_is_commutative` (Derivative, Subs, ...): its value
                // is deduced from, as `_ask` does when asked any fact that
                // implies commutativity.
                Some(v) => self.deduce(&[(Fact::Commutative, v)]),
                // An `is_commutative` set on the instance deduces nothing.
                None => {
                    if slot == Some(true) {
                        self.deduce(&[(Fact::Commutative, true)]);
                    } else {
                        self.tell(Fact::Commutative, slot);
                    }
                }
            }
        } else {
            // Every other bela expression is commutative.
            self.deduce(&[(Fact::Commutative, true)]);
        }
        self.0.fetch_or(SEEDED, Ordering::AcqRel);
    }
}
