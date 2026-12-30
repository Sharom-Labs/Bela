//! Assumptions, and the numbers of arguments of functions.

use std::sync::LazyLock;

use bela_core::assume::Fact;

use crate::error::{Error, Result};
use crate::primitives::{Input, Output};

/// The facts by their number in files. New ones go to the end.
const NAMES: [&str; 31] = [
    "algebraic",
    "antihermitian",
    "commutative",
    "complex",
    "composite",
    "even",
    "extended_negative",
    "extended_nonnegative",
    "extended_nonpositive",
    "extended_nonzero",
    "extended_positive",
    "extended_real",
    "finite",
    "hermitian",
    "imaginary",
    "infinite",
    "integer",
    "irrational",
    "negative",
    "noninteger",
    "nonnegative",
    "nonpositive",
    "nonzero",
    "odd",
    "polar",
    "positive",
    "prime",
    "rational",
    "real",
    "transcendental",
    "zero",
];

/// The number of a fact that is written by its name.
const OWN: u64 = 63;

static FACTS: LazyLock<Vec<Fact>> = LazyLock::new(|| {
    let fact = |name: &&str| Fact::ALL.into_iter().find(|f| f.name() == *name);
    NAMES.iter().map(|n| fact(n).expect("a fact")).collect()
});

/// What was given for a symbol: the facts of the assumption system, and
/// those of the user's own.
#[derive(Default)]
pub(crate) struct Given {
    pub facts: Vec<(Fact, bool)>,
    pub own: Vec<(String, bool)>,
}

pub(crate) fn write_facts(out: &mut Output, facts: &[(Fact, bool)], own: &[(Box<str>, bool)]) {
    out.count(facts.len() + own.len());
    for (fact, value) in facts {
        let number = FACTS.iter().position(|f| f == fact).expect("a listed fact");
        out.uint(2 * number as u64 + u64::from(*value));
    }
    for (name, value) in own {
        out.uint(2 * OWN + u64::from(*value));
        out.string(name);
    }
}

/// `own` allows facts of the user's own. `needs` is what the file needs.
pub(crate) fn read_facts(input: &mut Input, own: bool, needs: [u64; 3]) -> Result<Given> {
    let mut given = Given::default();
    let mut names = std::collections::HashSet::new();
    for _ in 0..input.count(1)? {
        let code = input.uint()?;
        let (number, value) = (code >> 1, code & 1 == 1);
        if number == OWN && own {
            let name = input.string()?;
            if NAMES.contains(&name) || !names.insert(name) {
                return Err(Error::damaged("a fact is repeated, or listed but named"));
            }
            given.own.push((name.into(), value));
            continue;
        }
        if number == OWN || !given.own.is_empty() {
            return Err(Error::damaged("an assumption is out of place"));
        }
        let fact = usize::try_from(number).ok().and_then(|i| FACTS.get(i));
        let fact = fact.ok_or_else(|| Error::TooNew {
            needs,
            what: "an assumption that this release lacks".into(),
        })?;
        if given.facts.iter().any(|(f, _)| f == fact) {
            return Err(Error::damaged("an assumption is repeated"));
        }
        given.facts.push((*fact, value));
    }
    Ok(given)
}

pub(crate) fn write_nargs(out: &mut Output, nargs: Option<&[usize]>) {
    let Some(nargs) = nargs else {
        return out.uint(0);
    };
    out.count(nargs.len() + 1);
    for &n in nargs {
        out.count(n);
    }
}

pub(crate) fn read_nargs(input: &mut Input) -> Result<Option<Vec<usize>>> {
    let count = match input.uint()? {
        0 => return Ok(None),
        n => n - 1,
    };
    if count == 0 {
        return Err(Error::damaged("a function takes no number of arguments"));
    }
    if count > input.left() as u64 {
        return Err(Error::EndsEarly);
    }
    let mut nargs = Vec::new();
    for _ in 0..count {
        let n = usize::try_from(input.uint()?)
            .map_err(|_| Error::Limit("a number of arguments is too large".into()))?;
        if nargs.last().is_some_and(|last| *last >= n) {
            return Err(Error::damaged("numbers of arguments are out of order"));
        }
        nargs.push(n);
    }
    Ok(Some(nargs))
}
