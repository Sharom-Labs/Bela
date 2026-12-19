//! The matcher: continuation-passing search over one subject, after the
//! associative-commutative matcher of the former Wolfram pattern language (choose the
//! determined pattern arguments first, let the last variable absorb the
//! remaining arguments, try larger groups smallest first), with runs in
//! ordered argument lists and defaults, and otherwise plain structural
//! semantics: no head reinterpretation, no numeric division.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use bela_core::{Compound, Error, Expr, Func, Node, Result, WildProperty};

use crate::condition::Condition;
use crate::pattern::{Bindings, Pattern, default_of, is_any_run, is_ellipsis, rebuild};

/// A shared allowance of work (search states and visited nodes) and,
/// optionally, wall-clock time: `budget=` of the native API. Running out
/// is an error, never a failed match.
#[derive(Debug)]
pub struct Budget {
    left: Cell<u64>,
    limit: u64,
    deadline: Option<Instant>,
    time: Option<Duration>,
    /// Work since the clock was last read.
    ticks: Cell<u32>,
}

/// How often (in work units) a timed budget reads the clock.
const CLOCK_EVERY: u32 = 64;

impl Budget {
    /// A budget of `limit` work units and no time limit.
    pub fn new(limit: u64) -> Self {
        Budget::with_time(limit, None)
    }

    /// A budget of `limit` work units (`u64::MAX` for no work limit) and,
    /// when given, `time` of wall-clock time from now.
    pub fn with_time(limit: u64, time: Option<Duration>) -> Self {
        Budget {
            left: Cell::new(limit),
            limit,
            deadline: time.and_then(|t| Instant::now().checked_add(t)),
            time,
            ticks: Cell::new(0),
        }
    }

    fn describe(&self) -> String {
        let work = (self.limit != u64::MAX).then(|| format!("{} work units", self.limit));
        let time = self.time.map(|t| format!("{} s", t.as_secs_f64()));
        match (work, time) {
            (Some(w), Some(t)) => format!("{w} or {t}"),
            (Some(w), None) => w,
            (None, Some(t)) => t,
            (None, None) => "unlimited".into(),
        }
    }

    fn out(&self) -> Error {
        Error::Runtime(format!(
            "pattern matching ran out of its budget ({}); pass a larger budget=",
            self.describe()
        ))
    }

    /// Charge `n` units of work, and check the clock now and then.
    pub fn spend(&self, n: u64) -> Result<()> {
        let left = self.left.get().checked_sub(n).ok_or_else(|| self.out())?;
        self.left.set(left);
        if let Some(deadline) = self.deadline {
            let ticks = self.ticks.get() + 1;
            if ticks >= CLOCK_EVERY {
                self.ticks.set(0);
                if bela_core::interrupt::deadline_passed(Some(deadline)) {
                    self.left.set(0);
                    return Err(self.out());
                }
            } else {
                self.ticks.set(ticks);
            }
        }
        Ok(())
    }

    /// Whether the allowance is used up.
    pub fn exhausted(&self) -> bool {
        self.left.get() == 0
    }

    /// The work charged so far.
    pub fn used(&self) -> u64 {
        self.limit - self.left.get()
    }
}

/// The caller's side of a search: restrictions it decides (host predicates
/// and types) and replacement callbacks.
pub trait Restrictions {
    /// Whether `value` satisfies one restriction of `variable`. The default
    /// asks the restriction itself.
    fn admits(
        &mut self,
        variable: &Expr,
        property: &dyn WildProperty,
        value: &Expr,
    ) -> Result<bool> {
        let _ = variable;
        Ok(property.test(value))
    }

    /// The value of replacement callback `callback` for a match of `matched`.
    fn call(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<Expr> {
        let _ = (callback, matched, bindings);
        Err(Error::Unsupported(
            "this caller has no replacement callbacks".into(),
        ))
    }

    /// Whether condition callback `callback` holds for a match of
    /// `matched` (only definitely true counts).
    fn condition(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<bool> {
        let _ = (callback, matched, bindings);
        Err(Error::Unsupported(
            "this caller has no condition callbacks".into(),
        ))
    }

    /// Whether a symbolic condition, its pattern variables filled in, is
    /// definitely true (`Some(true)`), definitely false, or undecided. The
    /// default decides only the literal true and false.
    fn decide(&mut self, condition: &Expr) -> Result<Option<bool>> {
        Ok(crate::condition::literal(condition))
    }

    /// Whether `subject == rewritten` follows from what the engine knows
    /// plus `given`. The default is [`crate::checked::judge`].
    fn prove(
        &mut self,
        subject: &Expr,
        rewritten: &Expr,
        given: &crate::checked::Assumptions,
    ) -> Result<crate::checked::Verdict> {
        Ok(crate::checked::judge(subject, rewritten, given))
    }
}

/// Restrictions decided by the restrictions themselves, and no callbacks.
pub struct Unrestricted;

impl Restrictions for Unrestricted {}

type Slots = Vec<Option<Expr>>;
type K<'k> = &'k mut dyn FnMut(&mut Slots) -> Result<bool>;

struct Search<'a, 'r> {
    pattern: &'a Pattern,
    restrictions: RefCell<&'a mut (dyn Restrictions + 'r)>,
    budget: &'a Budget,
    /// The subject arguments a partial match leaves over.
    rest: RefCell<Vec<Expr>>,
}

/// Whether `e`'s arguments match in any order: a sum, a product whose
/// factors all commute, minimum and maximum, the commutative logical
/// connectives, finite sets, unions and intersections.
fn commutative(e: &Expr) -> bool {
    match e.node() {
        Node::Add(_) => true,
        Node::Mul(_) => bela_core::assume::commutes(e),
        Node::Func(Func::Min | Func::Max, _) => true,
        Node::Compound(
            Compound::And
            | Compound::Or
            | Compound::Xor
            | Compound::Equivalent
            | Compound::FiniteSet
            | Compound::Union
            | Compound::Intersection,
            _,
        ) => true,
        _ => false,
    }
}

/// Whether a commutative head is also associative, so one pattern
/// variable can take several of its arguments (`x + u` matches
/// `x + y + z` with `u = y + z`) and a pattern can match part of a node.
/// `{u, x}` does not match `{x, y, z}`, and `Equivalent(a, b, c)` is not
/// `Equivalent(Equivalent(a, b), c)`.
fn associative(e: &Expr) -> bool {
    !matches!(
        e.node(),
        Node::Compound(Compound::FiniteSet | Compound::Equivalent, _)
    )
}

fn same_head(p: &Expr, s: &Expr) -> bool {
    match (p.node(), s.node()) {
        (Node::Add(_), Node::Add(_))
        | (Node::Mul(_), Node::Mul(_))
        | (Node::Pow(_), Node::Pow(_)) => true,
        (Node::Func(f, _), Node::Func(g, _)) => f == g,
        (Node::Apply(h, _), Node::Apply(k, _)) => h == k,
        (Node::Compound(h, _), Node::Compound(k, _)) => h == k,
        (Node::Opaque(h, _), Node::Opaque(k, _)) => h == k,
        _ => false,
    }
}

/// One sum or product of `items` under the head of `s` (the item itself
/// when there is one).
fn combine(s: &Expr, items: Vec<Expr>) -> Result<Expr> {
    if items.len() == 1 {
        return Ok(items.into_iter().next().expect("one item"));
    }
    s.context().rebuild(s.node(), items)
}

/// `p` without its argument `i` (a defaulted variable), or `None` when
/// the head cannot lose that argument. A sum or product of one remaining
/// argument is that argument; a power without its exponent is its base.
fn reduce(p: &Expr, i: usize) -> Option<Expr> {
    let args = p.args();
    let rest: Vec<Expr> = args
        .iter()
        .enumerate()
        .filter(|&(j, _)| j != i)
        .map(|(_, a)| a.clone())
        .collect();
    match p.node() {
        Node::Add(_) | Node::Mul(_) if rest.len() == 1 => rest.into_iter().next(),
        Node::Add(_) | Node::Mul(_) => rebuild(p, rest).ok(),
        Node::Pow(_) => (i == 1).then(|| args[0].clone()),
        Node::Func(..) | Node::Apply(..) | Node::Compound(..) => rebuild(p, rest).ok(),
        _ => None,
    }
}

impl<'a, 'r> Search<'a, 'r> {
    fn new(
        pattern: &'a Pattern,
        restrictions: &'a mut (dyn Restrictions + 'r),
        budget: &'a Budget,
    ) -> Self {
        Search {
            pattern,
            restrictions: RefCell::new(restrictions),
            budget,
            rest: RefCell::new(Vec::new()),
        }
    }

    fn mat(&self, p: &Expr, s: &Expr, b: &mut Slots, k: K) -> Result<bool> {
        self.budget.spend(1)?;
        if !self.pattern.is_open(p) {
            return if p == s { k(b) } else { Ok(false) };
        }
        if let Some(slot) = self.pattern.slot(p) {
            return self.bind(p, slot, s, b, k);
        }
        if self.whole(p, s, b, k)? {
            return Ok(true);
        }
        self.defaults(p, s, b, k)
    }

    /// Match `p` and `s` with their heads agreeing.
    fn whole(&self, p: &Expr, s: &Expr, b: &mut Slots, k: K) -> Result<bool> {
        if !same_head(p, s) {
            return Ok(false);
        }
        let (ps, ss) = (p.args(), s.args());
        if commutative(s) && commutative(p) {
            return self.ac(
                s,
                ps,
                &vec![false; ps.len()],
                ss,
                &vec![false; ss.len()],
                false,
                b,
                k,
            );
        }
        if ps.len() != ss.len() && !ps.iter().any(is_any_run) {
            return Ok(false);
        }
        self.ordered(ps, ss, b, k)
    }

    /// The matches of `p` with one of its defaulted variables missing, in
    /// argument order: the variable takes its default and the rest of `p`
    /// matches `s` (`a*x**n` with defaults 1 matches `x**2` with a = 1, and
    /// `x` with a = 1 and n = 1).
    fn defaults(&self, p: &Expr, s: &Expr, b: &mut Slots, k: K) -> Result<bool> {
        for (i, arg) in p.args().iter().enumerate() {
            let Some(slot) = self.pattern.slot(arg) else {
                continue;
            };
            if b[slot].is_some() || is_any_run(arg) {
                continue;
            }
            let Some(default) = default_of(arg) else {
                continue;
            };
            let Some(reduced) = reduce(p, i) else {
                continue;
            };
            b[slot] = Some(default);
            let found = self.mat(&reduced, s, b, k);
            b[slot] = None;
            if found? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn ordered(&self, ps: &[Expr], ss: &[Expr], b: &mut Slots, k: K) -> Result<bool> {
        let Some((p, rest)) = ps.split_first() else {
            return if ss.is_empty() { k(b) } else { Ok(false) };
        };
        if is_any_run(p) {
            return self.run(p, rest, ss, b, k);
        }
        match ss.split_first() {
            Some((s, ss)) => self.mat(p, s, b, &mut |b: &mut Slots| self.ordered(rest, ss, b, k)),
            None => Ok(false),
        }
    }

    /// A run marker `p` takes the first n subject arguments, fewest first,
    /// and `rest` matches the others. Restrictions apply to each argument
    /// taken; a run already bound takes exactly its arguments again.
    fn run(&self, p: &Expr, rest: &[Expr], ss: &[Expr], b: &mut Slots, k: K) -> Result<bool> {
        let slot = if is_ellipsis(p) {
            None
        } else {
            self.pattern.slot(p)
        };
        if let Some(slot) = slot
            && let Some(bound) = &b[slot]
        {
            let items = bound.args();
            return if ss.len() >= items.len() && ss[..items.len()] == *items {
                let bound_len = items.len();
                self.ordered(rest, &ss[bound_len..], b, k)
            } else {
                Ok(false)
            };
        }
        // The arguments after the run that must still be matched: at least
        // one subject argument each, except other runs.
        let needed = rest.iter().filter(|q| !is_any_run(q)).count();
        let most = ss.len().saturating_sub(needed);
        for n in 0..=most {
            self.budget.spend(1)?;
            if n > 0 && slot.is_some() && !self.admits(p, &ss[n - 1])? {
                // Every longer run contains this argument too.
                return Ok(false);
            }
            let found = match slot {
                None => self.ordered(rest, &ss[n..], b, k)?,
                Some(slot) => {
                    b[slot] = Some(p.context().tuple(&ss[..n])?);
                    let found = self.ordered(rest, &ss[n..], b, k);
                    b[slot] = None;
                    found?
                }
            };
            if found {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn admits(&self, variable: &Expr, value: &Expr) -> Result<bool> {
        let Node::Symbol(symbol) = variable.node() else {
            return Ok(true);
        };
        let Some(spec) = symbol.wild() else {
            return Ok(true);
        };
        if spec
            .exclude
            .iter()
            .any(|x| bela_core::traverse::has(value, x))
        {
            return Ok(false);
        }
        for property in spec.properties.iter() {
            if !self
                .restrictions
                .borrow_mut()
                .admits(variable, property.as_ref(), value)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn bind(&self, variable: &Expr, slot: usize, s: &Expr, b: &mut Slots, k: K) -> Result<bool> {
        if let Some(v) = &b[slot] {
            return if v == s { k(b) } else { Ok(false) };
        }
        if !self.admits(variable, s)? {
            return Ok(false);
        }
        b[slot] = Some(s.clone());
        let found = k(b);
        b[slot] = None;
        found
    }

    /// Match the pattern arguments not yet `done` against the subject
    /// arguments not yet `used`. With `rest`, a nonempty remainder is left
    /// over (in `self.rest`) instead of failing.
    #[allow(clippy::too_many_arguments)]
    fn ac(
        &self,
        s: &Expr,
        ps: &[Expr],
        done: &[bool],
        items: &[Expr],
        used: &[bool],
        rest: bool,
        b: &mut Slots,
        k: K,
    ) -> Result<bool> {
        self.budget.spend(1)?;
        let left: Vec<usize> = (0..ps.len()).filter(|&i| !done[i]).collect();
        let free: Vec<usize> = (0..items.len()).filter(|&j| !used[j]).collect();
        if left.is_empty() {
            if !rest {
                return if free.is_empty() { k(b) } else { Ok(false) };
            }
            if free.is_empty() {
                return Ok(false);
            }
            *self.rest.borrow_mut() = free.iter().map(|&j| items[j].clone()).collect();
            return k(b);
        }
        // Every pattern argument except a run takes at least one subject
        // argument.
        let needed = left.iter().filter(|&&i| !is_any_run(&ps[i])).count();
        if free.len() < needed {
            return Ok(false);
        }
        let rank = |i: usize| -> u8 {
            let p = &ps[i];
            if is_any_run(p) {
                return 3;
            }
            if !self.pattern.is_open(p) {
                return 0;
            }
            match self.pattern.slot(p) {
                Some(slot) if b[slot].is_some() => 0,
                Some(_) => 2,
                None => 1,
            }
        };
        let i = left
            .iter()
            .copied()
            .min_by_key(|&i| rank(i))
            .expect("a pattern argument is left");
        let class = rank(i);
        let mut done = done.to_vec();
        done[i] = true;
        let done = done.as_slice();
        let p = &ps[i];
        let taking = |js: &[usize]| {
            let mut u = used.to_vec();
            for &j in js {
                u[j] = true;
            }
            u
        };
        match class {
            0 => {
                let value = match self.pattern.slot(p) {
                    Some(slot) => b[slot].clone().expect("bound variable"),
                    None => p.clone(),
                };
                if let Some(&j) = free.iter().find(|&&j| items[j] == value) {
                    return self.ac(s, ps, done, items, &taking(&[j]), rest, b, k);
                }
                // A bound sum (product) under this head stands for its terms.
                if self.pattern.slot(p).is_some() && associative(s) && same_head(&value, s) {
                    let mut taken = Vec::new();
                    for part in value.args() {
                        match free
                            .iter()
                            .copied()
                            .find(|&j| !taken.contains(&j) && items[j] == *part)
                        {
                            Some(j) => taken.push(j),
                            None => return Ok(false),
                        }
                    }
                    return self.ac(s, ps, done, items, &taking(&taken), rest, b, k);
                }
                Ok(false)
            }
            1 => {
                for &j in &free {
                    let u = taking(&[j]);
                    if self.mat(p, &items[j], b, &mut |b: &mut Slots| {
                        self.ac(s, ps, done, items, &u, rest, b, k)
                    })? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            3 => self.ac_run(s, p, ps, done, items, &free, needed, used, rest, b, k),
            _ => {
                let slot = self.pattern.slot(p).expect("pattern variable");
                let others = left.len() - 1;
                if others == 0 && !rest && associative(s) {
                    let value = combine(s, free.iter().map(|&j| items[j].clone()).collect())?;
                    let u = taking(&free);
                    return self.bind(p, slot, &value, b, &mut |b: &mut Slots| {
                        self.ac(s, ps, done, items, &u, rest, b, k)
                    });
                }
                // Groups of `size` free arguments in colex order of position;
                // single arguments only under a head that is not associative.
                let largest = if associative(s) {
                    free.len() - others
                } else {
                    1
                };
                for size in 1..=largest {
                    let mut pos: Vec<usize> = (0..size).collect();
                    loop {
                        self.budget.spend(1)?;
                        let js: Vec<usize> = pos.iter().map(|&q| free[q]).collect();
                        let value = combine(s, js.iter().map(|&j| items[j].clone()).collect())?;
                        let u = taking(&js);
                        if self.bind(p, slot, &value, b, &mut |b: &mut Slots| {
                            self.ac(s, ps, done, items, &u, rest, b, k)
                        })? {
                            return Ok(true);
                        }
                        let Some(t) = (0..size)
                            .find(|&t| pos[t] + 1 < pos.get(t + 1).copied().unwrap_or(free.len()))
                        else {
                            break;
                        };
                        pos[t] += 1;
                        for (q, position) in pos[..t].iter_mut().enumerate() {
                            *position = q;
                        }
                    }
                }
                Ok(false)
            }
        }
    }
}

impl Search<'_, '_> {
    /// A run marker `p` under a commutative head: it takes any group of
    /// the free arguments that leaves one for each other pattern argument
    /// (the empty group too), fewest first, and binds them as a tuple in
    /// subject order (the run's arguments, not their sum or product). A
    /// run already bound takes exactly its arguments again.
    #[allow(clippy::too_many_arguments)]
    fn ac_run(
        &self,
        s: &Expr,
        p: &Expr,
        ps: &[Expr],
        done: &[bool],
        items: &[Expr],
        free: &[usize],
        others: usize,
        used: &[bool],
        rest: bool,
        b: &mut Slots,
        k: K,
    ) -> Result<bool> {
        let slot = if is_ellipsis(p) {
            None
        } else {
            self.pattern.slot(p)
        };
        let taking = |js: &[usize]| {
            let mut u = used.to_vec();
            for &j in js {
                u[j] = true;
            }
            u
        };
        if let Some(slot) = slot
            && let Some(bound) = b[slot].clone()
        {
            let mut taken = Vec::new();
            for part in bound.args() {
                match free
                    .iter()
                    .copied()
                    .find(|&j| !taken.contains(&j) && items[j] == *part)
                {
                    Some(j) => taken.push(j),
                    None => return Ok(false),
                }
            }
            return self.ac(s, ps, done, items, &taking(&taken), rest, b, k);
        }
        let last = done.iter().all(|&d| d);
        // The last pattern argument of a whole match takes every free one.
        let smallest = if last && !rest { free.len() } else { 0 };
        for size in smallest..=free.len() - others {
            let mut pos: Vec<usize> = (0..size).collect();
            loop {
                self.budget.spend(1)?;
                let js: Vec<usize> = pos.iter().map(|&q| free[q]).collect();
                let admitted = match slot {
                    Some(_) => {
                        let mut all = true;
                        for &j in &js {
                            if !self.admits(p, &items[j])? {
                                all = false;
                                break;
                            }
                        }
                        all
                    }
                    None => true,
                };
                if admitted {
                    let u = taking(&js);
                    let found = match slot {
                        None => self.ac(s, ps, done, items, &u, rest, b, k)?,
                        Some(slot) => {
                            let group: Vec<Expr> = js.iter().map(|&j| items[j].clone()).collect();
                            b[slot] = Some(p.context().tuple(&group)?);
                            let found = self.ac(s, ps, done, items, &u, rest, b, k);
                            b[slot] = None;
                            found?
                        }
                    };
                    if found {
                        return Ok(true);
                    }
                }
                let Some(t) =
                    (0..size).find(|&t| pos[t] + 1 < pos.get(t + 1).copied().unwrap_or(free.len()))
                else {
                    break;
                };
                pos[t] += 1;
                for (q, position) in pos[..t].iter_mut().enumerate() {
                    *position = q;
                }
            }
        }
        Ok(false)
    }
}

/// Whether `condition` (if any) holds for a match of `matched`.
fn accepted(
    search: &Search<'_, '_>,
    condition: Option<&Condition>,
    matched: &Expr,
    bindings: &Bindings,
) -> Result<bool> {
    let Some(condition) = condition else {
        return Ok(true);
    };
    let mut hooks = search.restrictions.borrow_mut();
    condition.holds(matched, bindings, &mut **hooks)
}

/// Call `found` with the bindings of each match of `pattern` against the
/// whole `subject` for which `condition` (if any) holds, in the documented
/// order, until it returns `true`. Returns whether it did.
pub fn each_match(
    pattern: &Pattern,
    condition: Option<&Condition>,
    subject: &Expr,
    restrictions: &mut dyn Restrictions,
    budget: &Budget,
    found: &mut dyn FnMut(Bindings) -> Result<bool>,
) -> Result<bool> {
    let search = Search::new(pattern, restrictions, budget);
    let mut slots = vec![None; pattern.variables().len()];
    search.mat(pattern.root(), subject, &mut slots, &mut |b: &mut Slots| {
        let bindings = pattern.bindings(b);
        if !accepted(&search, condition, subject, &bindings)? {
            return Ok(false);
        }
        found(bindings)
    })
}

/// The first match of `pattern` against the whole `subject` for which
/// `condition` (if any) holds.
pub fn first_match(
    pattern: &Pattern,
    condition: Option<&Condition>,
    subject: &Expr,
    restrictions: &mut dyn Restrictions,
    budget: &Budget,
) -> Result<Option<Bindings>> {
    let mut first = None;
    each_match(
        pattern,
        condition,
        subject,
        restrictions,
        budget,
        &mut |b| {
            first = Some(b);
            Ok(true)
        },
    )?;
    Ok(first)
}

/// Like [`each_match`], then (for a pattern with variables whose head is
/// commutative, like the subject's) each match of part of `subject`:
/// `found` receives the matched part, the subject arguments left over and
/// the bindings. A whole match has no arguments left over. `condition`
/// (if any) must hold for each.
pub fn each_part_match(
    pattern: &Pattern,
    condition: Option<&Condition>,
    subject: &Expr,
    restrictions: &mut dyn Restrictions,
    budget: &Budget,
    found: &mut dyn FnMut(&Expr, &[Expr], Bindings) -> Result<bool>,
) -> Result<bool> {
    let search = Search::new(pattern, restrictions, budget);
    let root = pattern.root();
    let mut slots = vec![None; pattern.variables().len()];
    if search.mat(root, subject, &mut slots, &mut |b: &mut Slots| {
        let bindings = pattern.bindings(b);
        if !accepted(&search, condition, subject, &bindings)? {
            return Ok(false);
        }
        found(subject, &[], bindings)
    })? {
        return Ok(true);
    }
    let (ps, ss) = (root.args(), subject.args());
    if pattern.is_literal()
        || !same_head(root, subject)
        || !commutative(subject)
        || !commutative(root)
        || !associative(subject)
        || ps.len() >= ss.len()
    {
        return Ok(false);
    }
    search.ac(
        subject,
        ps,
        &vec![false; ps.len()],
        ss,
        &vec![false; ss.len()],
        true,
        &mut slots,
        &mut |b: &mut Slots| {
            let rest = search.rest.borrow().clone();
            let part = combine(
                subject,
                ss.iter().filter(|x| !rest.contains(x)).cloned().collect(),
            )?;
            let bindings = pattern.bindings(b);
            if !accepted(&search, condition, &part, &bindings)? {
                return Ok(false);
            }
            found(&part, &rest, bindings)
        },
    )
}
