//! User-defined functions: SymPy's undefined functions (`Function("f")`)
//! and `Function` subclasses.
//!
//! A [`FunctionHead`] identifies a function. Applied to arguments it makes a
//! [`Node::Apply`](crate::Node::Apply) node. An undefined function has no
//! behavior of its own; a defined one carries a [`FunctionDef`], which the
//! Python and C bindings implement by calling back into user code.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use num_complex::Complex64;

use crate::assume::Fact;
use crate::expr::{Context, Expr};
use crate::hash::{hash_bytes, mix};

/// The behavior of a user-defined function, as a SymPy `Function` subclass
/// defines it. Every method has a default that leaves the function
/// unevaluated or the fact unknown.
pub trait FunctionDef: Send + Sync {
    /// Engine-owned declaration data, if this is a native declaration rather
    /// than a compatibility function or callback. The owning subsystem
    /// supplies and interprets the carrier.
    fn native_declaration(&self) -> Option<&(dyn std::any::Any + Send + Sync)> {
        None
    }

    /// The definition, if this is a defined function: a head whose
    /// meaning is a definition, unfolded by the operations that need it.
    fn defined(&self) -> Option<&crate::defined_function::DefinedFunction> {
        None
    }

    /// Input premises for this application. A proved out-of-domain argument
    /// is an error; an undecided argument contributes an explicit condition.
    fn input_conditions(&self, _ctx: &Context, _args: &[Expr]) -> crate::Result<Vec<Expr>> {
        Ok(Vec::new())
    }

    /// Whether every method is native code that may run on any thread
    /// without the host (a definition made by bela itself). A host-backed
    /// definition (a Python `Function` subclass, a C callback) keeps the
    /// default, so expressions applying it stay on the calling thread.
    fn is_native(&self) -> bool {
        false
    }

    /// All hooks depend only on their inputs. This does NOT imply thread safety.
    fn is_pure(&self) -> bool {
        self.is_native()
    }

    /// Opt into the eval memo only when the binding also reports failures
    /// through the engine's evaluation stamp. An individually pure eval
    /// need not make the other hooks pure. Legacy native/C definitions
    /// keep their original callback/error-channel behavior by default.
    fn eval_is_pure(&self) -> bool {
        false
    }

    /// `cls.eval(*args)`: the value of `f(*args)`, or `None` to leave it
    /// unevaluated.
    fn eval(&self, _ctx: &Context, _args: &[Expr]) -> Option<Expr> {
        None
    }

    /// An explicit, fallible release of held syntax, after its arguments
    /// have been evaluated. Ordinary construction still uses `eval`.
    fn doit(&self, _ctx: &Context, _args: &[Expr]) -> Option<crate::Result<Expr>> {
        None
    }

    /// `f(*args)._eval_is_<fact>()`.
    fn fact(&self, _args: &[Expr], _fact: Fact) -> Option<bool> {
        None
    }

    /// `f(*args).fdiff(i + 1)`: the partial derivative with respect to
    /// argument `i`, or `None` for SymPy's default (a `Derivative`, or a
    /// `Subs` of one).
    fn fdiff(&self, _ctx: &Context, _args: &[Expr], _i: usize) -> Option<Expr> {
        None
    }

    /// The class's own `f(*args)._eval_derivative(s)`, which comes before
    /// the chain rule; `None` without one.
    fn eval_derivative(&self, _e: &Expr, _s: &Expr) -> Option<Expr> {
        None
    }

    /// An applied function class's custom `free_symbols` property.
    /// `None` uses the ordinary argument traversal.
    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// The numerical value at numerical arguments.
    fn value(&self, _args: &[Complex64]) -> Option<Complex64> {
        None
    }

    /// `e._eval_evalf(prec)` of an application `e` (binary precision): the
    /// class's own, or its `_imp_` implementation at the evaluated
    /// arguments; `None` to leave it unevaluated.
    fn evalf(&self, _e: &Expr, _prec: u32) -> Option<Expr> {
        None
    }

    /// The class's `precedence` attribute (for the printers), if it has
    /// one.
    fn precedence(&self) -> Option<u32> {
        None
    }

    /// `e._sympystr(printer)` of an application `e`, if the class defines
    /// it.
    fn str(&self, _e: &Expr) -> Option<String> {
        None
    }

    /// `e.inverse(argindex=1)` of an application `e`, if the class defines
    /// `inverse`.
    fn inverse_class(&self, _e: &Expr) -> Option<Inverse> {
        None
    }

    /// `f(arg).inverse()(rhs)` for a one-argument class with an `inverse`
    /// method (as `solve`'s `_invert` uses it), or `None` without one.
    fn inverse(&self, _ctx: &Context, _rhs: &Expr) -> Option<crate::Result<Expr>> {
        None
    }
}

/// The class a function's `inverse` method names.
#[derive(Clone)]
pub enum Inverse {
    /// A built-in function.
    Func(crate::Func),
    /// A user-defined function.
    Head(FunctionHead),
}

/// A user-defined function. Heads compare by identity: two undefined
/// functions with the same name and assumptions are the same head (SymPy
/// caches `Function("f")`), while every defined function is distinct.
#[derive(Clone)]
pub struct FunctionHead(pub(crate) Arc<HeadInner>);

pub(crate) struct HeadInner {
    id: u64,
    /// The hash of its applications: for an undefined function made from what
    /// it is, so that it is the same in every process.
    hash: u64,
    name: Box<str>,
    given: Box<[(Fact, bool)]>,
    assumptions: Box<[(Fact, bool)]>,
    nargs: Option<Box<[usize]>>,
    /// Whether `nargs` is in increasing order, so that a long one can be
    /// searched quickly.
    sorted_nargs: bool,
    def: Option<Box<dyn FunctionDef>>,
    /// The built-in function this one subclasses (`class R(Abs)`), whose
    /// evaluation, assumptions and derivative it inherits.
    base: Option<crate::Func>,
    /// An undefined function with methods of its own (`Function("f",
    /// fdiff=...)`): still SymPy's `AppliedUndef`.
    undefined: bool,
}

/// The hash of an undefined function, from all that tells it from others.
fn undefined_hash((name, assumptions, commutative, nargs): &UndefinedKey) -> u64 {
    let hash = hash_bytes(u64::from(*commutative), name.as_bytes());
    let hash = assumptions.iter().fold(hash, |h, (fact, value)| {
        mix(h, (*fact as u64) << 1 | u64::from(*value))
    });
    nargs.as_ref().map_or(hash, |counts| {
        counts.iter().fold(mix(hash, 1), |h, n| mix(h, *n as u64))
    })
}

impl HeadInner {
    fn accepts(&self, count: usize) -> bool {
        self.nargs.as_ref().is_none_or(|n| match self.sorted_nargs {
            true => n.binary_search(&count).is_ok(),
            false => n.contains(&count),
        })
    }
}

/// Name, deduced assumptions, whether commutativity was given (SymPy keeps it
/// in `_kwargs` only then, so `Function("f", commutative=True) != Function("f")`)
/// and nargs.
type UndefinedKey = (Box<str>, Box<[(Fact, bool)]>, bool, Option<Box<[usize]>>);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static UNDEFINED: Mutex<Option<HashMap<UndefinedKey, Weak<HeadInner>>>> = Mutex::new(None);

impl FunctionHead {
    /// SymPy's `Function(name, **assumptions)`: an undefined function,
    /// shared by every call with the same name and assumptions.
    pub fn undefined(name: &str, given: &[(Fact, bool)]) -> crate::Result<FunctionHead> {
        Self::undefined_with_nargs(name, given, None)
    }

    /// [`FunctionHead::undefined`] accepting only `nargs` arguments
    /// (`Function("f", nargs=2)`), or any number for `None`.
    pub fn undefined_with_nargs(
        name: &str,
        given: &[(Fact, bool)],
        nargs: Option<&[usize]>,
    ) -> crate::Result<FunctionHead> {
        let assumptions = crate::assume::closure(given)?;
        let nargs: Option<Box<[usize]>> = nargs.map(Into::into);
        let commutative = given.iter().any(|(f, _)| *f == Fact::Commutative);
        let key: UndefinedKey = (
            name.into(),
            assumptions.clone().into(),
            commutative,
            nargs.clone(),
        );
        let mut cache = UNDEFINED.lock().unwrap_or_else(|e| e.into_inner());
        let cache = cache.get_or_insert_with(HashMap::new);
        if let Some(h) = cache.get(&key).and_then(Weak::upgrade) {
            return Ok(FunctionHead(h));
        }
        // At every doubling, so that many functions don't take quadratic time.
        if cache.len().is_power_of_two() {
            cache.retain(|_, w| w.strong_count() > 0);
        }
        let head = Arc::new(HeadInner {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            hash: undefined_hash(&key),
            name: name.into(),
            given: given.into(),
            assumptions: assumptions.into(),
            sorted_nargs: nargs.as_ref().is_some_and(|n| n.is_sorted()),
            nargs,
            def: None,
            base: None,
            undefined: true,
        });
        cache.insert(key, Arc::downgrade(&head));
        Ok(FunctionHead(head))
    }

    /// A defined function, as a SymPy `Function` subclass. `nargs` lists
    /// the allowed argument counts (`None` for any); `given` are class-level
    /// assumptions such as `is_real = True`.
    pub fn new(
        name: &str,
        nargs: Option<&[usize]>,
        given: &[(Fact, bool)],
        def: Box<dyn FunctionDef>,
    ) -> crate::Result<FunctionHead> {
        Self::subclassing(name, nargs, given, def, None)
    }

    /// [`FunctionHead::new`] for a subclass of the built-in function
    /// `base` (SymPy's `class R(Abs)`): what `def` leaves undefined comes
    /// from `base`, with the results' new applications of `base` made
    /// applications of this function (SymPy's `cls(...)` in `eval`).
    pub fn subclassing(
        name: &str,
        nargs: Option<&[usize]>,
        given: &[(Fact, bool)],
        def: Box<dyn FunctionDef>,
        base: Option<crate::Func>,
    ) -> crate::Result<FunctionHead> {
        let assumptions = crate::assume::closure(given)?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Ok(FunctionHead(Arc::new(HeadInner {
            id,
            hash: id,
            name: name.into(),
            given: given.into(),
            assumptions: assumptions.into(),
            sorted_nargs: nargs.is_some_and(<[usize]>::is_sorted),
            nargs: nargs.map(Into::into),
            def: Some(def),
            base,
            undefined: false,
        })))
    }

    /// An undefined function (SymPy's `UndefinedFunction`) whose class
    /// has methods (`fdiff`, `eval`) given as keywords of `Function`: a
    /// head of its own, with `def` calling them.
    pub fn undefined_with_def(
        name: &str,
        nargs: Option<&[usize]>,
        given: &[(Fact, bool)],
        def: Box<dyn FunctionDef>,
    ) -> crate::Result<FunctionHead> {
        let assumptions = crate::assume::closure(given)?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Ok(FunctionHead(Arc::new(HeadInner {
            id,
            hash: id,
            name: name.into(),
            given: given.into(),
            assumptions: assumptions.into(),
            sorted_nargs: nargs.is_some_and(<[usize]>::is_sorted),
            nargs: nargs.map(Into::into),
            def: Some(def),
            base: None,
            undefined: true,
        })))
    }

    /// What the hashes of its applications start with.
    pub(crate) fn application_hash(&self) -> u64 {
        self.0.hash
    }

    /// The built-in function this one subclasses, if any.
    pub fn base(&self) -> Option<crate::Func> {
        self.0.base
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// A process-unique identity.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Whether this is an undefined function (`Function("f")`).
    pub fn is_undefined(&self) -> bool {
        self.0.undefined
    }

    /// The allowed argument counts, or `None` for any (SymPy's `Naturals0`).
    pub fn nargs(&self) -> Option<&[usize]> {
        self.0.nargs.as_deref()
    }

    /// The assumptions as given.
    pub fn given(&self) -> &[(Fact, bool)] {
        &self.0.given
    }

    /// The deduced assumptions of every application.
    pub fn assumptions(&self) -> &[(Fact, bool)] {
        &self.0.assumptions
    }

    /// Whether applying this function may call the host (it has a
    /// definition that isn't native).
    pub fn needs_host(&self) -> bool {
        self.0.def.as_ref().is_some_and(|d| !d.is_native())
    }

    pub fn def(&self) -> Option<&dyn FunctionDef> {
        self.0.def.as_deref()
    }

    /// The declaration of a native abstract function, if present.
    pub fn native_declaration(&self) -> Option<&(dyn std::any::Any + Send + Sync)> {
        self.def()?.native_declaration()
    }

    /// Conditions attached to the original application arguments, kept out
    /// of the expression's ordinary printed form and argument list.
    pub fn input_conditions(&self, ctx: &Context, args: &[Expr]) -> crate::Result<Vec<Expr>> {
        self.def()
            .map_or_else(|| Ok(Vec::new()), |def| def.input_conditions(ctx, args))
    }

    /// Transfer ownership to a raw pointer, for the C API.
    #[doc(hidden)]
    pub fn into_raw(self) -> *const std::ffi::c_void {
        Arc::into_raw(self.0).cast()
    }

    /// # Safety
    /// `p` must come from [`FunctionHead::into_raw`] and not have been
    /// reclaimed.
    #[doc(hidden)]
    pub unsafe fn from_raw(p: *const std::ffi::c_void) -> FunctionHead {
        FunctionHead(unsafe { Arc::from_raw(p.cast()) })
    }

    /// A new handle from a borrowed raw pointer.
    ///
    /// # Safety
    /// `p` must come from [`FunctionHead::into_raw`] and still be live.
    #[doc(hidden)]
    pub unsafe fn clone_from_raw(p: *const std::ffi::c_void) -> FunctionHead {
        let p = p.cast::<HeadInner>();
        unsafe {
            Arc::increment_strong_count(p);
            FunctionHead(Arc::from_raw(p))
        }
    }
}

impl PartialEq for FunctionHead {
    fn eq(&self, o: &Self) -> bool {
        self.0.id == o.0.id
    }
}

impl Eq for FunctionHead {}

impl std::hash::Hash for FunctionHead {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.id.hash(h);
    }
}

impl std::fmt::Debug for FunctionHead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FunctionHead({:?}, {})", self.0.name, self.0.id)
    }
}

impl Context {
    /// Apply a user-defined function, as SymPy's `f(*args)`: evaluates
    /// through the head's `eval` if it has one.
    pub fn apply(&self, head: &FunctionHead, args: &[Expr]) -> crate::Result<Expr> {
        if let Some(n) = head.nargs() {
            if !head.0.accepts(args.len()) {
                return Err(crate::Error::FunctionArity {
                    name: head.name().into(),
                    expected: n.to_vec(),
                    got: args.len(),
                });
            }
        }
        self.check_all(args)?;
        head.input_conditions(self, args)?;
        Ok(self.apply_(head, args.to_vec()))
    }

    /// `f(*args, evaluate=False)`.
    pub fn apply_unevaluated(&self, head: &FunctionHead, args: &[Expr]) -> crate::Result<Expr> {
        if let Some(n) = head.nargs() {
            if !head.0.accepts(args.len()) {
                return Err(crate::Error::FunctionArity {
                    name: head.name().into(),
                    expected: n.to_vec(),
                    got: args.len(),
                });
            }
        }
        self.check_all(args)?;
        head.input_conditions(self, args)?;
        Ok(self.intern(crate::Node::Apply(head.clone(), args.into())))
    }

    pub fn apply_(&self, head: &FunctionHead, args: Vec<Expr>) -> Expr {
        if let Some(def) = head.def() {
            let result = if def.eval_is_pure() {
                crate::pure::eval(self, head.id(), &args, || def.eval(self, &args))
            } else {
                def.eval(self, &args)
            };
            if let Some(r) = result {
                if self.owns(&r) {
                    return r;
                }
            }
        }
        if let Some(f) = head.base() {
            let r = self.func_(f, args.clone());
            return self.rewrap_base_result(head, &r, &args);
        }
        // Function.__new__: evaluate numerically when every argument is a
        // float (or a complex number with float parts), as for a built-in
        // function (a characteristic curve's `_eval_evalf`; an undefined
        // function's evalf is itself).
        let should: Vec<i64> = args.iter().map(|a| self.should_evalf(a)).collect();
        let node = self.intern(crate::Node::Apply(head.clone(), args.into()));
        if should.iter().min().is_some_and(|&p| p > 0) && !head.is_undefined() {
            let pr = *should.iter().max().expect("arguments");
            let n = crate::build::evalf::prec_to_dps(pr);
            if let Ok(v) = self.evalf(&node, n, &crate::build::evalf::EvalfOptions::default()) {
                return v;
            }
        }
        node
    }

    /// The application of the built-in function `head` subclasses to the
    /// arguments of `e`, an application of `head`, or None for a head
    /// without one.
    pub fn as_base(&self, e: &Expr) -> Option<Expr> {
        match e.node() {
            crate::Node::Apply(h, args) => {
                let f = h.base()?;
                Some(self.intern(crate::Node::Func(f, args.clone())))
            }
            _ => None,
        }
    }

    /// A result `r` computed for `base(*args)` as one for `head(*args)`:
    /// the applications of `head`'s base in `r` that are not part of
    /// `args` become applications of `head`, as `cls(...)` makes them in
    /// SymPy's methods.
    pub fn rewrap_base_result(&self, head: &FunctionHead, r: &Expr, args: &[Expr]) -> Expr {
        let Some(f) = head.base() else {
            return r.clone();
        };
        let given: crate::hash::ExprSet = crate::traverse::post_order(args).into_iter().collect();
        let mut map = crate::hash::ExprMap::default();
        for n in crate::traverse::post_order(std::slice::from_ref(r)) {
            if let crate::Node::Func(g, a) = n.node()
                && *g == f
                && !given.contains(&n)
            {
                let a: Vec<Expr> = a
                    .iter()
                    .map(|x| map.get(x).cloned().unwrap_or_else(|| x.clone()))
                    .collect();
                let new = self.intern(crate::Node::Apply(head.clone(), a.into()));
                map.insert(n, new);
            }
        }
        if map.is_empty() {
            return r.clone();
        }
        self.xreplace_one(r, &map)
    }
}

impl crate::Func {
    /// SymPy's `nargs` of the function class: the argument counts it
    /// accepts, or `None` for any (`Naturals0`). It can differ from
    /// [`Func::arity`](crate::Func::arity), the counts bela builds:
    /// `log(x, b)` is `log(x)/log(b)`.
    pub fn nargs(self) -> Option<&'static [usize]> {
        use crate::Func as F;
        match self {
            F::Atan2
            | F::Mod
            | F::Binomial
            | F::RisingFactorial
            | F::FallingFactorial
            | F::Polygamma
            | F::ChebyshevT
            | F::ChebyshevU
            | F::ChebyshevTRoot
            | F::ChebyshevURoot
            | F::Legendre
            | F::Hermite
            | F::HermiteProb
            | F::Laguerre
            | F::Erf2
            | F::Erf2inv
            | F::OwensT
            | F::Expint
            | F::Lowergamma
            | F::Uppergamma
            | F::Polylog
            | F::PeriodicArgument
            | F::PrincipalBranch
            | F::EllipticF
            | F::Rem
            | F::Multigamma
            | F::Hypot
            | F::Logaddexp
            | F::Logaddexp2
            | F::Powm1
            | F::Isign
            | F::Dsign
            | F::Cmplx
            | F::LegendreSymbol
            | F::JacobiSymbol
            | F::KroneckerSymbol => Some(&[2]),
            F::Fma | F::Merge => Some(&[3]),
            // `nargs` isn't set: any number.
            F::NpMinimum | F::NpMaximum | F::FFunction | F::F95Function => None,
            f if f.is_bessel() => Some(&[2]),
            F::Marcumq
            | F::Mathieus
            | F::Mathieuc
            | F::Mathieusprime
            | F::Mathieucprime
            | F::SingularityFunction => Some(&[3]),
            F::EllipticE => Some(&[1, 2]),
            F::EllipticPi => Some(&[2, 3]),
            F::BesseliTractable | F::BesselkTractable => None,
            F::Log
            | F::Heaviside
            | F::DiracDelta
            | F::Zeta
            | F::Beta
            | F::Harmonic
            | F::Fibonacci
            | F::Tribonacci
            | F::Bernoulli
            | F::Euler
            | F::Genocchi
            | F::DirichletEta
            | F::Stieltjes
            | F::LambertW
            | F::DivisorSigma
            | F::UdivisorSigma => Some(&[1, 2]),
            F::Min
            | F::Max
            | F::Piecewise
            | F::Eis
            | F::Lerchphi
            | F::Meijerg
            | F::ExpPolar
            | F::LeviCivita => None,
            F::Gegenbauer | F::AssocLegendre | F::AssocLaguerre | F::Hyper => Some(&[3]),
            F::Jacobi | F::Betainc | F::BetaincRegularized | F::Ynm | F::Znm => Some(&[4]),
            F::Appellf1 => Some(&[6]),
            F::Bell => Some(&[1, 2, 3]),
            F::KroneckerDelta => Some(&[2, 3]),
            _ => Some(&[1]),
        }
    }
}
