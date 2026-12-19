use super::*;

/// The deduced closure of `given` (with `commutative=True` by default), as
/// SymPy's `StdFactKB(assumptions)`, sorted by fact.
pub fn closure(given: &[(Fact, bool)]) -> crate::Result<Vec<(Fact, bool)>> {
    if let Some(value) = simple_symbol_closure(given) {
        return value
            .as_ref()
            .map(|facts| facts.to_vec())
            .map_err(Clone::clone);
    }
    closure_unchecked(given)
}

fn simple_symbol_closure(given: &[(Fact, bool)]) -> Option<&'static SharedClosedFacts> {
    // Immutable rules make these independent of context and expression.
    // Bound storage by the fact enum, and initialize only entries actually used.
    let (fact, value) = match given {
        [] => (Fact::Commutative, true),
        [entry] => *entry,
        _ => return None,
    };
    static CACHE: [OnceLock<SharedClosedFacts>; 2 * NUM_FACTS] =
        [const { OnceLock::new() }; 2 * NUM_FACTS];
    Some(
        CACHE[2 * fact as usize + usize::from(value)]
            .get_or_init(|| closure_unchecked(&[(fact, value)]).map(Into::into)),
    )
}

/// Symbol nodes can share the immutable deduction without per-symbol copies.
/// The public Vec API above still returns independent mutable data.
pub(crate) fn closure_shared(given: &[(Fact, bool)]) -> SharedClosedFacts {
    match simple_symbol_closure(given) {
        Some(value) => value.clone(),
        None => closure_unchecked(given).map(Into::into),
    }
}

/// The deduced closure of a class's `is_<fact>` attributes, SymPy's
/// `default_assumptions`: no fact is assumed (not even commutativity).
pub fn class_closure(given: &[(Fact, bool)]) -> crate::Result<Vec<(Fact, bool)>> {
    match given {
        [] => Ok(Vec::new()),
        &[(fact, value)] => {
            // Classes do not default to commuting, unlike symbol closures.
            static CACHE: [OnceLock<ClosedFacts>; 2 * NUM_FACTS] =
                [const { OnceLock::new() }; 2 * NUM_FACTS];
            CACHE[2 * fact as usize + usize::from(value)]
                .get_or_init(|| closure_of(vec![(fact, value)]))
                .clone()
        }
        _ => closure_of(given.to_vec()),
    }
}

pub(super) fn closure_unchecked(given: &[(Fact, bool)]) -> crate::Result<Vec<(Fact, bool)>> {
    let mut facts: Vec<(Fact, bool)> = given.to_vec();
    if !facts.iter().any(|(f, _)| *f == Fact::Commutative) {
        facts.push((Fact::Commutative, true));
    }
    closure_of(facts)
}

pub(super) fn closure_of(facts: Vec<(Fact, bool)>) -> crate::Result<Vec<(Fact, bool)>> {
    let cell = AtomicU64::new(0);
    let kb = Kb(&cell);
    // Check consistency the way FactKB._tell does: a fact may only be told
    // one value.
    for &(f, v) in &facts {
        if let Some(Some(cur)) = get(kb.load(), f) {
            if cur != v {
                // SymPy's `InconsistentAssumptions(kb, fact, value)`: the
                // facts known so far, then the one that contradicts them.
                let bits = kb.load();
                let mut known: Vec<(&str, bool)> = Fact::ALL
                    .into_iter()
                    .filter_map(|g| get(bits, g).flatten().map(|x| (g.name(), x)))
                    .collect();
                known.sort();
                let py = |b: bool| if b { "True" } else { "False" };
                let items: Vec<String> = known
                    .iter()
                    .map(|(n, x)| format!("\t{n}: {}", py(*x)))
                    .collect();
                return Err(crate::Error::InvalidArgument(format!(
                    "{INCONSISTENT}{{\n{}}}, {}={}",
                    items.join(",\n"),
                    f.name(),
                    py(v)
                )));
            }
        }
        if !kb.deduce_checked(&[(f, v)]) {
            return Err(crate::Error::InvalidArgument(format!(
                "inconsistent assumptions involving {}={v}",
                f.name()
            )));
        }
    }
    let bits = kb.load();
    Ok(Fact::ALL
        .into_iter()
        .filter_map(|f| get(bits, f).flatten().map(|v| (f, v)))
        .collect())
}
