//! Mathematica-style pattern matching over bela expressions.
//!
//! Patterns are compiled from FullForm left-hand sides. The matcher works on
//! bela's canonical `Add`/`Mul`/`Pow` nodes directly (no conversion), with
//! Mathematica's semantics where Rubi depends on them:
//!
//! - `Plus` and `Times` are associative-commutative (Orderless + Flat): the
//!   pattern's arguments are matched against any permutation of the
//!   subject's, and a plain blank absorbs the remaining arguments as a sum or
//!   product.
//! - Optional blanks (`a_.`) take the head's default when nothing is left:
//!   0 in `Plus`, 1 in `Times` and in a `Power` exponent.
//! - A repeated pattern name must bind the same expression.
//! - `x_Symbol` checks the head.
//!
//! Matching is continuation-passing: every successful binding calls the
//! continuation, which checks conditions and evaluates the right-hand side;
//! when it declines, the matcher backtracks into the next alternative, as
//! Mathematica does for a failed `/;`.

use bela_core::raw::{FunctionRef, function_class};
use bela_core::{Compound, Context, Expr, Func, Node, Special};

use crate::term::Term;
use crate::{NativeFail as Fail, with_stack};

#[derive(Clone, Debug)]
pub enum Pat {
    Lit(Expr),
    Var {
        id: usize,
        default: Option<Expr>,
        head: Option<HeadTest>,
    },
    Plus(Vec<Pat>),
    Times(Vec<Pat>),
    Power(Box<Pat>, Box<Pat>),
    Fun(Func, Vec<Pat>),
    /// A named, undefined native function; distinct from built-in functions.
    Apply(String, Vec<Pat>),
    /// A blank in function position, bound to the actual function class.
    ApplyHead(Box<Pat>, Box<Pat>),
    /// An unevaluated unary derivative with respect to its own argument.
    Derivative(Box<Pat>, Box<Pat>, Box<Pat>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadTest {
    Symbol,
    Integer,
    Rational,
}

/// The coarse class of an expression's top node, the first level of rule
/// selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    Number,
    Symbol,
    Add,
    Mul,
    Pow,
    Func(Func),
    Other,
}

pub fn class_of(e: &Expr) -> Class {
    match e.node() {
        Node::Number(_) | Node::Special(_) => Class::Number,
        Node::Symbol(_) => Class::Symbol,
        Node::Add(_) => Class::Add,
        Node::Mul(_) => Class::Mul,
        Node::Pow(_) | Node::Func(Func::Exp, _) => Class::Pow,
        Node::Func(f, _) => Class::Func(*f),
        _ => Class::Other,
    }
}

impl Pat {
    fn is_optional(&self) -> bool {
        matches!(
            self,
            Pat::Var {
                default: Some(_),
                ..
            }
        )
    }

    /// Index level 1: for a `Times` pattern, the class sets of its required
    /// structured factors. Each must be met by some factor of the subject.
    pub fn required_factor_classes(&self) -> Vec<Vec<Class>> {
        match self {
            Pat::Times(ps) => ps
                .iter()
                .filter(|p| !p.is_optional())
                .filter_map(Pat::classes)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The subject classes this pattern can match; `None` means any.
    pub fn classes(&self) -> Option<Vec<Class>> {
        match self {
            Pat::Lit(e) => Some(vec![class_of(e)]),
            Pat::Var {
                head: Some(HeadTest::Symbol),
                ..
            } => Some(vec![Class::Symbol]),
            Pat::Var { head: Some(_), .. } => Some(vec![Class::Number]),
            Pat::Var { .. } => None,
            Pat::Fun(f, _) => Some(vec![Class::Func(*f)]),
            Pat::Apply(_, _) | Pat::ApplyHead(_, _) | Pat::Derivative(_, _, _) => {
                Some(vec![Class::Other])
            }
            Pat::Power(b, e) => {
                let mut v = vec![Class::Pow, Class::Number];
                if e.is_optional() {
                    v.extend(b.classes()?);
                }
                Some(v)
            }
            Pat::Times(ps) | Pat::Plus(ps) => {
                let own = if matches!(self, Pat::Times(_)) {
                    Class::Mul
                } else {
                    Class::Add
                };
                let required: Vec<&Pat> = ps.iter().filter(|p| !p.is_optional()).collect();
                let mut v = vec![own];
                // With one required argument the others may all default, so
                // the pattern also matches whatever that argument matches.
                if required.len() <= 1 {
                    v.extend(required.first()?.classes()?);
                }
                Some(v)
            }
        }
    }
}

/// Compile state for one rule: pattern-variable names to slots.
#[derive(Default, Debug, Clone)]
pub struct Vars {
    pub names: Vec<String>,
}

impl Vars {
    pub fn id(&mut self, name: &str) -> usize {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return i;
        }
        self.names.push(name.to_string());
        self.names.len() - 1
    }
}

/// Mathematica evaluates a rule's left-hand side when the rule is defined:
/// `1/(u^(3/2) v^(3/2))` is stored as `u^(-3/2) v^(-3/2)` and `1/u^m` as
/// `u^(-m)`. Rubi's patterns rely on that, so normalize the same way.
pub fn normalize(t: Term) -> Term {
    let Term::App(head, args) = t else {
        return t;
    };
    let args: Vec<Term> = args.into_iter().map(normalize).collect();
    match (head.sym(), args.len()) {
        (Some("Sqrt"), 1) => {
            let mut args = args;
            args.push(half());
            Term::app("Power", args)
        }
        (Some("Power"), 2) => {
            let [b, e] = <[Term; 2]>::try_from(args).expect("two arguments");
            power(b, e)
        }
        (Some("Times"), _) => times(args),
        _ => Term::App(head, args),
    }
}

/// `b^e` of normalized terms.
fn power(b: Term, e: Term) -> Term {
    let Some(k) = int_lit(&e) else {
        return Term::app("Power", vec![b, e]);
    };
    match b {
        Term::App(head, args) if head.sym() == Some("Times") => {
            times(args.into_iter().map(|f| power(f, e.clone())).collect())
        }
        Term::App(head, mut args) if head.sym() == Some("Power") && args.len() == 2 => {
            let inner = args.pop().expect("an exponent");
            args.push(match inner {
                Term::App(head, mut factors)
                    if head.sym() == Some("Times")
                        && factors.first().and_then(int_lit).is_some() =>
                {
                    let j = int_lit(&factors[0]).expect("an integer");
                    factors[0] = Term::Num((j * k).to_string());
                    Term::App(head, factors)
                }
                inner => match int_lit(&inner) {
                    Some(j) => Term::Num((j * k).to_string()),
                    None => Term::app("Times", vec![Term::Num(k.to_string()), inner]),
                },
            });
            Term::App(head, args)
        }
        b => Term::app("Power", vec![b, e]),
    }
}

/// A product with the factors of products in it.
fn times(args: Vec<Term>) -> Term {
    let mut out = Vec::with_capacity(args.len());
    for a in args {
        match a {
            Term::App(head, inner) if head.sym() == Some("Times") => out.extend(inner),
            a => out.push(a),
        }
    }
    Term::app("Times", out)
}

fn half() -> Term {
    Term::app(
        "Times",
        vec![
            Term::Num("1".into()),
            Term::app("Power", vec![Term::Num("2".into()), Term::Num("-1".into())]),
        ],
    )
}

fn int_lit(t: &Term) -> Option<i64> {
    match t {
        Term::Num(s) => s.parse().ok(),
        _ => None,
    }
}

/// Compile a (normalized) pattern term. `lit` evaluates pattern-free
/// subterms to literal expressions; `default` is the enclosing head's value
/// for optional blanks.
pub fn compile(
    t: &Term,
    vars: &mut Vars,
    default: Option<&Expr>,
    c: &Context,
    lit: &dyn Fn(&Term) -> Result<Expr, Fail>,
) -> Result<Pat, Fail> {
    let mut derivative_pattern = false;
    t.walk(&mut |t| {
        derivative_pattern |= t
            .unary_derivative()
            .is_some_and(|(_, function, _)| function.is("Pattern"));
    });
    compile_inner(t, vars, default, c, lit, derivative_pattern)
}

fn compile_inner(
    t: &Term,
    vars: &mut Vars,
    default: Option<&Expr>,
    c: &Context,
    lit: &dyn Fn(&Term) -> Result<Expr, Fail>,
    derivative_pattern: bool,
) -> Result<Pat, Fail> {
    if !t.contains_pattern() {
        return Ok(Pat::Lit(lit(t)?));
    }
    if let Some((order, function, argument)) = t.unary_derivative()
        && function.is("Pattern")
    {
        return Ok(Pat::Derivative(
            Box::new(compile_inner(
                order,
                vars,
                None,
                c,
                lit,
                derivative_pattern,
            )?),
            Box::new(compile_inner(
                function,
                vars,
                None,
                c,
                lit,
                derivative_pattern,
            )?),
            Box::new(compile_inner(
                argument,
                vars,
                None,
                c,
                lit,
                derivative_pattern,
            )?),
        ));
    }
    // A derivative identity can bind f both under Derivative and in f[x].
    // Leave standalone function-head blanks dormant: admitting those would
    // change coverage and search order for unrelated rule families.
    if derivative_pattern
        && let Term::App(head, args) = t
        && head.is("Pattern")
        && let [arg] = args.as_slice()
    {
        return Ok(Pat::ApplyHead(
            Box::new(compile_inner(head, vars, None, c, lit, derivative_pattern)?),
            Box::new(compile_inner(arg, vars, None, c, lit, derivative_pattern)?),
        ));
    }
    let one = c.integer(1);
    let zero = c.integer(0);
    match t.head() {
        Some("Optional") => {
            let d = if t.args().len() > 1 {
                Some(lit(&t.args()[1])?)
            } else {
                default.cloned()
            };
            let Some(d) = d else {
                return Err(Fail::Unsupported("optional without default".into()));
            };
            match compile_inner(&t.args()[0], vars, None, c, lit, derivative_pattern)? {
                Pat::Var { id, head, .. } => Ok(Pat::Var {
                    id,
                    default: Some(d),
                    head,
                }),
                _ => Err(Fail::Unsupported("optional non-blank".into())),
            }
        }
        Some("Pattern") => {
            let name = t.args()[0]
                .sym()
                .ok_or_else(|| Fail::Unsupported("pattern name".into()))?;
            let id = vars.id(name);
            let blank = &t.args()[1];
            if !blank.is("Blank") {
                return Err(Fail::Unsupported(format!("pattern {blank}")));
            }
            let head = match blank.args().first().and_then(Term::sym) {
                None => None,
                Some("Symbol") => Some(HeadTest::Symbol),
                Some("Integer") => Some(HeadTest::Integer),
                Some("Rational") => Some(HeadTest::Rational),
                Some(h) => return Err(Fail::Unsupported(format!("blank head {h}"))),
            };
            Ok(Pat::Var {
                id,
                default: None,
                head,
            })
        }
        Some("Plus") => Ok(Pat::Plus(
            t.args()
                .iter()
                .map(|a| compile_inner(a, vars, Some(&zero), c, lit, derivative_pattern))
                .collect::<Result<_, _>>()?,
        )),
        Some("Times") => Ok(Pat::Times(
            t.args()
                .iter()
                .map(|a| compile_inner(a, vars, Some(&one), c, lit, derivative_pattern))
                .collect::<Result<_, _>>()?,
        )),
        Some("Power") => Ok(Pat::Power(
            Box::new(compile_inner(
                &t.args()[0],
                vars,
                None,
                c,
                lit,
                derivative_pattern,
            )?),
            Box::new(compile_inner(
                &t.args()[1],
                vars,
                Some(&one),
                c,
                lit,
                derivative_pattern,
            )?),
        )),
        Some("Exp") if t.args().len() == 1 => Ok(Pat::Power(
            Box::new(Pat::Lit(c.special(Special::E))),
            Box::new(compile_inner(
                &t.args()[0],
                vars,
                Some(&one),
                c,
                lit,
                derivative_pattern,
            )?),
        )),
        // Numeric constructors are atomic native numbers, never undefined
        // functions with a coincidentally equal name. Their structural pattern
        // adapters remain explicit gaps rather than matching Node::Apply.
        Some("Complex" | "Rational" | "System`Complex" | "System`Rational") => Err(
            Fail::Unsupported(format!("numeric constructor pattern {t}")),
        ),
        Some("Gamma") if t.args().len() == 2 => Ok(Pat::Fun(
            Func::Uppergamma,
            t.args()
                .iter()
                .map(|a| compile_inner(a, vars, None, c, lit, derivative_pattern))
                .collect::<Result<_, _>>()?,
        )),
        Some("Gamma") if t.args().len() == 3 => Err(Fail::Unsupported(
            "interval Gamma pattern (native difference)".into(),
        )),
        Some("PolyGamma") if t.args().len() == 1 => Ok(Pat::Fun(
            Func::Polygamma,
            vec![
                Pat::Lit(c.zero()),
                compile_inner(&t.args()[0], vars, None, c, lit, derivative_pattern)?,
            ],
        )),
        Some("ProductLog") if t.args().len() == 2 => {
            let argument = compile_inner(&t.args()[1], vars, None, c, lit, derivative_pattern)?;
            // Native branch zero is canonicalized to the unary form.
            if matches!(&t.args()[0], Term::Num(n) if n == "0") {
                Ok(Pat::Fun(Func::LambertW, vec![argument]))
            } else {
                let branch = compile_inner(&t.args()[0], vars, None, c, lit, derivative_pattern)?;
                Ok(Pat::Fun(Func::LambertW, vec![argument, branch]))
            }
        }
        Some(h) => match crate::functions::func_of(h) {
            Some(f) => Ok(Pat::Fun(
                f,
                t.args()
                    .iter()
                    .map(|a| compile_inner(a, vars, None, c, lit, derivative_pattern))
                    .collect::<Result<_, _>>()?,
            )),
            None => Ok(Pat::Apply(
                h.into(),
                t.args()
                    .iter()
                    .map(|a| compile_inner(a, vars, None, c, lit, derivative_pattern))
                    .collect::<Result<_, _>>()?,
            )),
        },
        None => Err(Fail::Unsupported(format!("pattern {t}"))),
    }
}

pub type Binds = Vec<Option<Expr>>;
pub type K<'a> = &'a mut dyn FnMut(&mut Binds) -> Result<bool, Fail>;

pub struct Matcher<'c> {
    pub c: &'c Context,
    /// For each name whether its value must not contain the expression.
    constant: Option<(&'c [bool], &'c Expr)>,
    /// The steps of associative-commutative matching so far.
    steps: std::cell::Cell<usize>,
}

impl<'c> Matcher<'c> {
    pub fn new(c: &'c Context) -> Self {
        Matcher {
            c,
            constant: None,
            steps: Default::default(),
        }
    }

    /// Bind the `names` marked here only to values free of `x`: what the
    /// condition of a rule asks of them, asked before all others are bound.
    pub fn with_constant(self, names: &'c [bool], x: &'c Expr) -> Self {
        Matcher {
            constant: Some((names, x)),
            ..self
        }
    }

    fn may_bind(&self, id: usize, value: &Expr) -> bool {
        fn free_of(e: &Expr, x: &Expr) -> bool {
            e != x && e.args().iter().all(|a| free_of(a, x))
        }
        self.constant
            .is_none_or(|(names, x)| !names.get(id).copied().unwrap_or(false) || free_of(value, x))
    }

    pub fn mat(&self, p: &Pat, s: &Expr, b: &mut Binds, k: K) -> Result<bool, Fail> {
        match p {
            Pat::Lit(e) => {
                // A shared definition source can hold its literals in a
                // different interner. Compare in the subject's context.
                if e == s
                    || (!self.c.owns(e)
                        && e.structural_hash() == s.structural_hash()
                        && self.c.import(e).map_err(Fail::Engine)? == *s)
                {
                    k(b)
                } else {
                    Ok(false)
                }
            }
            Pat::Var { id, head, .. } => {
                if let Some(v) = &b[*id] {
                    return if v == s { k(b) } else { Ok(false) };
                }
                if let Some(h) = head
                    && !head_ok(*h, s)
                {
                    return Ok(false);
                }
                if !self.may_bind(*id, s) {
                    return Ok(false);
                }
                b[*id] = Some(s.clone());
                let r = k(b);
                b[*id] = None;
                r
            }
            Pat::Power(bp, ep) => {
                if let Node::Pow([sb, se]) = s.node() {
                    let (sb, se) = (sb.clone(), se.clone());
                    if self.mat(bp, &sb, b, &mut |b: &mut Binds| self.mat(ep, &se, b, k))? {
                        return Ok(true);
                    }
                }
                // Native adapters may supply Func::Exp rather than Pow(E, _).
                // Wolfram's Exp[z] has FullForm Power[E,z] in either case.
                if let Node::Func(Func::Exp, args) = s.node()
                    && args.len() == 1
                {
                    let base = self.c.special(Special::E);
                    let exponent = args[0].clone();
                    if self.mat(bp, &base, b, &mut |b: &mut Binds| {
                        self.mat(ep, &exponent, b, k)
                    })? {
                        return Ok(true);
                    }
                }
                // x_^m_. also matches x itself, with m -> 1.
                if let Pat::Var {
                    default: Some(d), ..
                } = &**ep
                {
                    let d = self.c.import(d).map_err(Fail::Engine)?;
                    return self.mat(bp, s, b, &mut |b: &mut Binds| self.mat(ep, &d, b, k));
                }
                // u^(-m) style exponents against a literal: handled above.
                Ok(false)
            }
            Pat::Times(ps) | Pat::Plus(ps) => {
                if ps.len() > u64::BITS as usize {
                    return Err(Fail::Unsupported(
                        "associative pattern has more than 64 arguments".into(),
                    ));
                }
                let times = matches!(p, Pat::Times(_));
                let items: Vec<Expr> = match (s.node(), times) {
                    (Node::Mul(a), true) | (Node::Add(a), false) => a.to_vec(),
                    _ => vec![s.clone()],
                };
                // A Times pattern with a literal numeric factor matched
                // against a bare number: n_ * k matches s with n -> s/k.
                if times
                    && let Node::Number(_) = s.node()
                    && ps.len() == 2
                    && let (Pat::Lit(kf), var @ Pat::Var { .. }) = (&ps[0], &ps[1])
                    && kf.is_number()
                {
                    let factor = self.c.import(kf).map_err(Fail::Engine)?;
                    let q = self.c.div(s, &factor).map_err(Fail::Engine)?;
                    return self.mat(var, &q, b, k);
                }
                let used = vec![false; items.len()];
                self.ac(ps, 0, &items, used, times, b, k)
            }
            Pat::Fun(f, ps) => {
                if let Node::Func(g, args) = s.node()
                    && g == f
                    && args.len() == ps.len()
                {
                    let args = args.to_vec();
                    return self.seq(ps, &args, 0, b, k);
                }
                Ok(false)
            }
            Pat::ApplyHead(function, argument) => {
                let Node::Apply(head, args) = s.node() else {
                    return Ok(false);
                };
                let [arg] = args.as_ref() else {
                    return Ok(false);
                };
                self.match_unary_head(function, argument, head, arg, b, k)
            }
            Pat::Derivative(order, function, argument) => {
                let Node::Compound(Compound::Derivative, args) = s.node() else {
                    return Ok(false);
                };
                let [applied, pair] = args.as_ref() else {
                    return Ok(false);
                };
                let Node::Apply(head, xs) = applied.node() else {
                    return Ok(false);
                };
                let ([arg], [variable, count]) = (xs.as_ref(), pair.args()) else {
                    return Ok(false);
                };
                // Never reinterpret a derivative with respect to a different
                // variable as a derivative of the function's sole argument.
                if arg != variable
                    || !matches!(count.node(), Node::Number(bela_core::Number::Integer(_)))
                {
                    return Ok(false);
                }
                self.mat(order, count, b, &mut |b| {
                    self.match_unary_head(function, argument, head, arg, b, k)
                })
            }
            Pat::Apply(name, ps) => {
                if let Node::Apply(head, args) = s.node()
                    && head.name() == name
                    && args.len() == ps.len()
                {
                    return self.seq(ps, args, 0, b, k);
                }
                Ok(false)
            }
        }
    }

    fn match_unary_head(
        &self,
        function: &Pat,
        argument: &Pat,
        head: &bela_core::function::FunctionHead,
        arg: &Expr,
        b: &mut Binds,
        k: K,
    ) -> Result<bool, Fail> {
        // Host-backed functions can have custom evaluation/derivative hooks;
        // the source identities apply to ordinary, inert function classes.
        if !head.is_undefined() || head.def().is_some() {
            return Ok(false);
        }
        let class = function_class(self.c, &FunctionRef::Head(head.clone()));
        self.mat(function, &class, b, &mut |b| self.mat(argument, arg, b, k))
    }

    /// Match `ps[i..]` against `ss[i..]` in order.
    pub fn seq(
        &self,
        ps: &[Pat],
        ss: &[Expr],
        i: usize,
        b: &mut Binds,
        k: K,
    ) -> Result<bool, Fail> {
        if i == ps.len() {
            return k(b);
        }
        with_stack(|| {
            self.mat(&ps[i], &ss[i], b, &mut |b: &mut Binds| {
                self.seq(ps, ss, i + 1, b, k)
            })
        })
    }

    /// Associative-commutative matching of the patterns not yet in `done`
    /// (a bitmask) against the unused subject items.
    #[allow(clippy::too_many_arguments)]
    fn ac(
        &self,
        ps: &[Pat],
        done: u64,
        items: &[Expr],
        used: Vec<bool>,
        times: bool,
        b: &mut Binds,
        k: K,
    ) -> Result<bool, Fail> {
        // The rest of the pattern is matched from inside, so all of it is on the
        // stack at once.
        with_stack(|| self.ac_step(ps, done, items, used, times, b, k))
    }

    #[allow(clippy::too_many_arguments)]
    fn ac_step(
        &self,
        ps: &[Pat],
        done: u64,
        items: &[Expr],
        used: Vec<bool>,
        times: bool,
        b: &mut Binds,
        k: K,
    ) -> Result<bool, Fail> {
        // One pattern can match in very many ways. A step takes less than the
        // evaluation of a guard, whose steps count one by one.
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        if steps.is_multiple_of(4) {
            bela_core::interrupt::check_work().map_err(Fail::Engine)?;
        }
        let left: Vec<usize> = (0..ps.len()).filter(|i| done & (1 << i) == 0).collect();
        let free: Vec<usize> = (0..items.len()).filter(|&j| !used[j]).collect();
        if left.is_empty() {
            return if free.is_empty() { k(b) } else { Ok(false) };
        }
        // Choose the next pattern: bound plain variables first (they are
        // determined), then structured patterns, then unbound blanks, and
        // optional blanks last.
        let rank = |i: usize| -> u8 {
            match &ps[i] {
                Pat::Var {
                    id,
                    head: None,
                    default,
                } => {
                    if b[*id].is_some() {
                        0
                    } else if default.is_some() {
                        4
                    } else {
                        3
                    }
                }
                Pat::Lit(_) => 0,
                _ => 1,
            }
        };
        let i = *left.iter().min_by_key(|&&i| rank(i)).unwrap();
        let p = &ps[i];
        let done2 = done | (1 << i);
        let last = left.len() == 1;
        let identity = if times {
            self.c.integer(1)
        } else {
            self.c.integer(0)
        };

        if let Pat::Var {
            id,
            head: None,
            default,
        } = p
        {
            if let Some(v) = b[*id].clone() {
                // A bound blank consumes the items equal to its value (or,
                // Flat, the items making up its sum/product).
                if let Some(j) = free.iter().copied().find(|&j| items[j] == v) {
                    let mut u = used.clone();
                    u[j] = true;
                    return self.ac(ps, done2, items, u, times, b, k);
                }
                let parts: Vec<Expr> = match (v.node(), times) {
                    (Node::Mul(a), true) | (Node::Add(a), false) => a.to_vec(),
                    _ => vec![],
                };
                if !parts.is_empty() {
                    let mut u = used.clone();
                    let mut ok = true;
                    for part in &parts {
                        match free.iter().copied().find(|&j| !u[j] && items[j] == *part) {
                            Some(j) => u[j] = true,
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        return self.ac(ps, done2, items, u, times, b, k);
                    }
                }
                if v == identity && default.is_some() {
                    return self.ac(ps, done2, items, used, times, b, k);
                }
                return Ok(false);
            }
            if last {
                // The final blank absorbs everything left.
                let value = if free.is_empty() {
                    match default {
                        Some(d) => self.c.import(d).map_err(Fail::Engine)?,
                        None => return Ok(false),
                    }
                } else if free.len() == 1 {
                    items[free[0]].clone()
                } else {
                    let xs: Vec<Expr> = free.iter().map(|&j| items[j].clone()).collect();
                    (if times {
                        self.c.mul(xs)
                    } else {
                        self.c.add(xs)
                    })
                    .map_err(Fail::Engine)?
                };
                if !self.may_bind(*id, &value) {
                    return Ok(false);
                }
                let mut u = used.clone();
                for &j in &free {
                    u[j] = true;
                }
                b[*id] = Some(value);
                let r = self.ac(ps, done2, items, u, times, b, k);
                b[*id] = None;
                return r;
            }
            // Not last: take one item, then (Flat) larger subsets of the
            // items, smallest first, or the default.
            for &j in &free {
                if !self.may_bind(*id, &items[j]) {
                    continue;
                }
                let mut u = used.clone();
                u[j] = true;
                b[*id] = Some(items[j].clone());
                let r = self.ac(ps, done2, items, u, times, b, k);
                b[*id] = None;
                if r? {
                    return Ok(true);
                }
            }
            if free.len() > 2 && free.len() <= 8 {
                let n = free.len();
                let mut masks: Vec<u32> = (1u32..(1 << n) - 1)
                    .filter(|m| m.count_ones() >= 2)
                    .collect();
                masks.sort_by_key(|m| m.count_ones());
                for mask in masks {
                    let pick: Vec<usize> = (0..n)
                        .filter(|i| mask & (1 << i) != 0)
                        .map(|i| free[i])
                        .collect();
                    let xs: Vec<Expr> = pick.iter().map(|&j| items[j].clone()).collect();
                    let v = if times {
                        self.c.mul(xs)
                    } else {
                        self.c.add(xs)
                    }
                    .map_err(Fail::Engine)?;
                    if !self.may_bind(*id, &v) {
                        continue;
                    }
                    let mut u = used.clone();
                    for &j in &pick {
                        u[j] = true;
                    }
                    b[*id] = Some(v);
                    let r = self.ac(ps, done2, items, u, times, b, k);
                    b[*id] = None;
                    if r? {
                        return Ok(true);
                    }
                }
            }
            if let Some(d) = default {
                b[*id] = Some(self.c.import(d).map_err(Fail::Engine)?);
                let r = self.ac(ps, done2, items, used, times, b, k);
                b[*id] = None;
                return r;
            }
            return Ok(false);
        }

        for &j in &free {
            let mut u = used.clone();
            u[j] = true;
            let item = items[j].clone();
            let ok = self.mat(p, &item, b, &mut |b: &mut Binds| {
                self.ac(ps, done2, items, u.clone(), times, b, k)
            })?;
            if ok {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn head_ok(h: HeadTest, s: &Expr) -> bool {
    match (h, s.node()) {
        (HeadTest::Symbol, Node::Symbol(_)) => true,
        (HeadTest::Integer, Node::Number(n)) => {
            n.as_fraction().is_some_and(|(_, d)| d == 1i64.into())
        }
        (HeadTest::Rational, Node::Number(n)) => n.as_fraction().is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::function::FunctionHead;

    fn named(c: &Context, name: &str, args: &[Expr]) -> Expr {
        let head = FunctionHead::undefined(name, &[]).unwrap();
        c.apply_unevaluated(&head, args).unwrap()
    }

    fn pattern(c: &Context, source: &str) -> (Pat, Vars) {
        let term = crate::term::parse(source).unwrap();
        let mut vars = Vars::default();
        let pat = compile(&term, &mut vars, None, c, &|t| match t {
            Term::Sym(s) => Ok(c.symbol(s)),
            Term::Num(s) => Ok(c.integer(s.parse::<i64>().unwrap())),
            _ => Err(Fail::Unsupported(format!("test literal {t}"))),
        })
        .unwrap();
        (pat, vars)
    }

    /// Matching goes one level deeper for each operand and each nested pattern.
    #[test]
    fn a_nested_pattern_has_enough_stack() {
        const DEPTH: usize = 150;
        let c = Context::new();
        let source = format!(
            "{}Pattern[u,Blank[]]{}",
            "g[".repeat(DEPTH),
            "]".repeat(DEPTH)
        );
        let (nested, vars) = pattern(&c, &source);
        let mut subject = c.symbol("x");
        for _ in 0..DEPTH {
            subject = named(&c, "g", &[subject]);
        }
        let matcher = Matcher::new(&c);
        let mut b = vec![None; vars.names.len()];
        let found = stacker::grow(96 * 1024, || {
            matcher.mat(&nested, &subject, &mut b, &mut |_| Ok(true))
        });
        assert!(found.unwrap());
    }

    #[test]
    fn shared_patterns_rehome_literals_and_defaults() {
        let deck = Context::new();
        let c = Context::new();
        let matcher = Matcher::new(&c);
        let mut empty = vec![];
        let literal = Pat::Lit(deck.integer(2));
        assert!(
            matcher
                .mat(&literal, &c.integer(2), &mut empty, &mut |_| Ok(true))
                .unwrap()
        );
        assert!(
            !matcher
                .mat(&literal, &c.integer(3), &mut empty, &mut |_| Ok(true))
                .unwrap()
        );

        let (pow, _) = pattern(
            &deck,
            "Power[Pattern[x,Blank[]],Optional[Pattern[n,Blank[]]]]",
        );
        let mut binds = vec![None, None];
        let x = c.symbol("x");
        assert!(
            matcher
                .mat(&pow, &x, &mut binds, &mut |b| {
                    assert_eq!(b.as_slice(), &[Some(x.clone()), Some(c.one())]);
                    Ok(true)
                })
                .unwrap()
        );

        let (times, _) = pattern(&deck, "Times[2,Pattern[x,Blank[]]]");
        assert!(
            matcher
                .mat(&times, &c.integer(6), &mut vec![None], &mut |b| {
                    assert_eq!(b[0], Some(c.integer(3)));
                    Ok(true)
                })
                .unwrap()
        );
    }

    #[test]
    fn oversized_ac_pattern_is_rejected_before_using_the_state_mask() {
        let c = Context::new();
        let p = Pat::Plus(vec![Pat::Lit(c.zero()); 65]);
        let matched = Matcher::new(&c).mat(&p, &c.zero(), &mut vec![], &mut |_| {
            panic!("oversized pattern cannot match")
        });
        assert!(matches!(matched, Err(Fail::Unsupported(reason)) if reason.contains("64")));
    }

    #[test]
    fn a_long_sum_is_matched_with_little_stack() {
        // Every term is matched from inside the match of the one before.
        let run = || {
            let c = Context::new();
            let terms: Vec<_> = (0..60).map(|i| c.symbol(&format!("x{i}"))).collect();
            let sum = c.add(terms.clone()).unwrap();
            let p = Pat::Plus(terms.into_iter().map(Pat::Lit).collect());
            Matcher::new(&c)
                .mat(&p, &sum, &mut vec![], &mut |_| Ok(true))
                .unwrap()
        };
        let thread = std::thread::Builder::new().stack_size(256 * 1024);
        assert!(thread.spawn(run).unwrap().join().unwrap());
    }

    #[test]
    fn native_named_application_preserves_head_scope_arity_and_arguments() {
        let c = Context::new();
        let (pat, vars) = pattern(&c, "Rubi`sin[Pattern[u,Blank[]]]");
        let x = c.symbol("x");
        assert_eq!(pat.classes(), Some(vec![Class::Other]));
        let matching = named(&c, "Rubi`sin", std::slice::from_ref(&x));
        let mut binds = vec![None; vars.names.len()];
        let mut accepted = None;
        assert!(
            Matcher::new(&c)
                .mat(&pat, &matching, &mut binds, &mut |bs| {
                    accepted = bs[vars.names.iter().position(|s| s == "u").unwrap()].clone();
                    Ok(true)
                })
                .unwrap()
        );
        assert_eq!(accepted, Some(x.clone()));
        for other in [
            named(&c, "sin", std::slice::from_ref(&x)),
            named(&c, "Rubi`cos", std::slice::from_ref(&x)),
            named(&c, "Rubi`sin", &[x.clone(), x.clone()]),
            c.func(Func::Sin, &[x]).unwrap(),
        ] {
            assert!(
                !Matcher::new(&c)
                    .mat(&pat, &other, &mut binds, &mut |_| Ok(true))
                    .unwrap()
            );
        }
    }

    #[test]
    fn unary_derivative_matches_order_and_function_identity() {
        let c = Context::new();
        let x = c.symbol("x");
        let f = FunctionHead::undefined("f", &[]).unwrap();
        let same_name = FunctionHead::undefined_with_nargs("f", &[], Some(&[1])).unwrap();
        let applied = c.apply(&f, std::slice::from_ref(&x)).unwrap();
        let d = c
            .derivative(&applied, &[(x.clone(), c.integer(3))], false)
            .unwrap();
        let (pat, vars) = pattern(
            &c,
            "Derivative[Pattern[n,Blank[]]][Pattern[f,Blank[]]][Pattern[x,Blank[]]]",
        );
        let mut binds = vec![None; vars.names.len()];
        let matcher = Matcher::new(&c);
        let f_slot = vars.names.iter().position(|v| v == "f").unwrap();
        assert!(
            matcher
                .mat(&pat, &d, &mut binds, &mut |b| {
                    assert_eq!(
                        b[f_slot],
                        Some(function_class(&c, &FunctionRef::Head(f.clone())))
                    );
                    Ok(true)
                })
                .unwrap()
        );
        assert!(
            !matcher
                .mat(&pat, &applied, &mut binds, &mut |_| Ok(true))
                .unwrap()
        );
        binds[f_slot] = Some(function_class(&c, &FunctionRef::Head(same_name)));
        assert!(
            !matcher
                .mat(&pat, &d, &mut binds, &mut |_| Ok(true))
                .unwrap()
        );
    }

    #[test]
    fn native_numeric_constructor_is_not_an_undefined_function_pattern() {
        let c = Context::new();
        for name in ["Complex", "Rational", "System`Complex", "System`Rational"] {
            let term =
                crate::term::parse(&format!("{name}[Pattern[a,Blank[]],Pattern[b,Blank[]]]"))
                    .unwrap();
            let mut vars = Vars::default();
            assert!(compile(&term, &mut vars, None, &c, &|_| unreachable!()).is_err());
        }
        let (pat, vars) = pattern(&c, "Global`Complex[Pattern[a,Blank[]],Pattern[b,Blank[]]]");
        let subject = named(&c, "Global`Complex", &[c.integer(1), c.integer(2)]);
        assert!(
            Matcher::new(&c)
                .mat(
                    &pat,
                    &subject,
                    &mut vec![None; vars.names.len()],
                    &mut |_| Ok(true)
                )
                .unwrap()
        );
    }

    #[test]
    fn native_named_application_backtracks_inside_its_arguments() {
        let c = Context::new();
        let (pat, vars) = pattern(&c, "Private`f[Plus[Pattern[a,Blank[]],Pattern[b,Blank[]]]]");
        let x = c.symbol("x");
        let y = c.symbol("y");
        let sum = c.add(vec![x, y]).unwrap();
        let subject = named(&c, "Private`f", &[sum]);
        let mut binds = vec![None; vars.names.len()];
        let mut seen = vec![];
        assert!(
            !Matcher::new(&c)
                .mat(&pat, &subject, &mut binds, &mut |bs| {
                    seen.push(bs.to_vec());
                    Ok(false)
                })
                .unwrap()
        );
        assert_eq!(seen.len(), 2);
        assert_ne!(seen[0], seen[1]);
        assert!(binds.iter().all(Option::is_none));
    }

    #[test]
    fn names_marked_constant_are_bound_only_to_values_free_of_the_variable() {
        let c = Context::new();
        let (x, a) = (c.symbol("x"), c.symbol("a"));
        let (sum, vars) = pattern(&c, "Plus[Pattern[p,Blank[]],Pattern[q,Blank[]]]");
        let subject = c.add(vec![a.clone(), x.clone()]).unwrap();
        let mut constant = vec![false; 2];
        constant[vars.names.iter().position(|n| n == "p").unwrap()] = true;
        let matches = |m: Matcher| {
            let mut found = vec![];
            m.mat(&sum, &subject, &mut vec![None; 2], &mut |b| {
                found.push(b.clone());
                Ok(false)
            })
            .unwrap();
            found
        };
        assert_eq!(matches(Matcher::new(&c)).len(), 2);
        let found = matches(Matcher::new(&c).with_constant(&constant, &x));
        assert_eq!(found.len(), 1);
        let p = constant.iter().position(|&k| k).unwrap();
        assert_eq!(found[0][p], Some(a));
    }
}
