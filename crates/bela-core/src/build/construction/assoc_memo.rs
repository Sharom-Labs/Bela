//! AssocOp.__new__'s shared Add/Mul cache. Equal arguments can have
//! different visible Subs representatives; the first cached result wins.
use super::AssocSignature;
use super::memo::{Lru, Setting};
use crate::expr::{Context, Expr};
use std::cell::RefCell;

/// The arguments' `is_commutative` (for those that may not commute):
/// equal sums can differ in it (an Order term makes `_from_args`'s
/// `fuzzy_and` unknown, while `Add.flatten` says True), and a product's
/// flattening depends on it, so the key must tell them apart.
type Commutativity = Vec<Option<bool>>;

type Cache = Lru<Key, Expr>;

/// The cache key: the settings, the arguments (compared one by one, as
/// their `Tuple` would be), the class and signature, and commutativity,
/// with the hash computed once.
struct Key {
    hash: u64,
    data: KeyData,
}

#[derive(PartialEq, Eq, Hash)]
struct KeyData {
    setting: Setting,
    args: Box<[Expr]>,
    cls: u8,
    signature: AssocSignature,
    commutativity: Commutativity,
}

/// A borrowed [`KeyData`], to look an entry up without building its key.
/// Its hash is the one stored in the [`Key`] built from it.
struct KeyView<'a> {
    setting: &'a Setting,
    args: &'a [Expr],
    cls: u8,
    signature: &'a AssocSignature,
    commutativity: &'a [Option<bool>],
}

impl KeyView<'_> {
    /// Every field as whole words: the hasher's byte path (`u8`s, `bool`s)
    /// costs a loop per byte.
    fn hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = crate::hash::MixHasher::default();
        self.setting.hash(&mut h);
        h.write_usize(self.args.len());
        for a in self.args {
            a.hash(&mut h);
        }
        h.write_u64(u64::from(self.cls));
        match self.signature {
            AssocSignature::Default => h.write_u64(0),
            AssocSignature::Host(key) => {
                h.write_u64(1);
                key.hash_value().hash(&mut h);
            }
            AssocSignature::Uncached => h.write_u64(2),
        }
        h.write_usize(self.commutativity.len());
        for c in self.commutativity {
            h.write_u64(match c {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            });
        }
        h.finish()
    }

    fn to_key(&self, hash: u64) -> Key {
        Key {
            hash,
            data: KeyData {
                setting: self.setting.clone(),
                args: self.args.into(),
                cls: self.cls,
                signature: self.signature.clone(),
                commutativity: self.commutativity.to_vec(),
            },
        }
    }
}

/// A [`KeyView`] with its hash, compared with stored keys as `Key` is.
struct Probe<'a>(u64, KeyView<'a>);

impl std::hash::Hash for Probe<'_> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(self.0);
    }
}

impl hashbrown::Equivalent<Key> for Probe<'_> {
    fn equivalent(&self, key: &Key) -> bool {
        let (v, d) = (&self.1, &key.data);
        self.0 == key.hash
            && *v.setting == d.setting
            && *v.args == *d.args
            && v.cls == d.cls
            && *v.signature == d.signature
            && *v.commutativity == *d.commutativity
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.data == other.data
    }
}

impl Eq for Key {}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(self.hash);
    }
}

fn commutativity(args: &[Expr]) -> Commutativity {
    if !args.iter().any(Expr::maybe_nc) {
        return Vec::new();
    }
    args.iter()
        .map(|a| crate::assume::ask(a, crate::assume::Fact::Commutative))
        .collect()
}

thread_local! {
    static ASSOC: RefCell<Cache> = RefCell::default();
}

pub(super) fn memo(
    c: &Context,
    cls: u8,
    args: Vec<Expr>,
    f: impl FnOnce(Vec<Expr>) -> Expr,
) -> Expr {
    memo_with_signature(c, cls, args, AssocSignature::Default, f)
}

fn memo_with_signature(
    c: &Context,
    cls: u8,
    args: Vec<Expr>,
    signature: AssocSignature,
    f: impl FnOnce(Vec<Expr>) -> Expr,
) -> Expr {
    let f = |args| {
        let result = f(args);
        // AssocOp sorts before returning from __new__. A comparison can
        // raise, so it must happen before storing a successful cache entry.
        // Only comparing two `Subs` raises, and only noncommutative
        // products ask anything while sorting: any other order is a pure
        // function of the node, computed when first needed.
        if result.has_subs() || result.maybe_nc() {
            crate::order::sympy_args_iter(&result).for_each(|_| {});
        }
        result
    };
    // Foreign hooks need fresh dispatch; failed/interrupted operations may
    // not be memoized, just as cacheit does not cache Python exceptions.
    if matches!(signature, AssocSignature::Uncached)
        || args.iter().any(Expr::has_impure_opaque)
        || !crate::recursion::can_enter()
    {
        return f(args);
    }
    let Some(stamp) = super::func::eval_stamp() else {
        return f(args);
    };
    let commutativity = commutativity(&args);
    // Asking for commutativity can evaluate (and fail).
    if !commutativity.is_empty() && super::func::eval_stamp() != Some(stamp) {
        return f(args);
    }
    let setting = Setting::of(c);
    let view = KeyView {
        setting: &setting,
        args: &args,
        cls,
        signature: &signature,
        commutativity: &commutativity,
    };
    let hash = view.hash();
    let probe = Probe(hash, view);
    // A hit only stamps an access: nothing is evicted or retired.
    if let Some(hit) = ASSOC.with_borrow_mut(|cache| cache.get(&probe)) {
        return hit;
    }
    let key = probe.1.to_key(hash);
    let result = f(args);
    #[cfg(test)]
    let result = super::memo::profile::test_rule("assoc", result, || c.symbol("native_assoc"));
    if super::func::eval_stamp() == Some(stamp) {
        let mut retired = ASSOC.with_borrow_mut(|cache| {
            cache.insert_if_absent(key, result.clone());
            cache.take_retired()
        });
        if retired.capacity() != 0 {
            retired.clear();
            ASSOC.with_borrow_mut(|cache| cache.recycle(retired));
        }
    }
    result
}

pub(super) fn clear() {
    let entries = ASSOC.with_borrow_mut(std::mem::take);
    drop(entries);
}

impl Context {
    /// `_new_rawargs` reuses the receiver's slot except when a noncommutative
    /// receiver requests re-evaluation. None asks `_from_args` for fuzzy_and.
    pub fn rawargs_commutativity(current: Option<bool>, reeval: bool) -> Option<bool> {
        if reeval && current == Some(false) {
            None
        } else {
            current
        }
    }

    /// AssocOp._from_args, including its explicit commutativity instance slot.
    pub fn assoc_from_args(
        &self,
        class: Option<&crate::opaque::OpaqueClass>,
        args: Vec<Expr>,
        mul: bool,
        commutative: Option<bool>,
    ) -> crate::Result<Expr> {
        self.check_all(&args)?;
        let count = args.len();
        let result = if let Some(class) = class {
            self.assoc_subclass_constructor(class, args, mul, false)?
        } else {
            match count {
                0 => self.int(i64::from(mul)),
                1 => args.into_iter().next().expect("one argument"),
                _ if mul => self.mul_unevaluated(args)?,
                _ => self.add_unevaluated(args)?,
            }
        };
        Ok(if count >= 2 {
            let slot = commutative.or_else(|| {
                let mut value = Some(true);
                for arg in result.args() {
                    match crate::assume::ask(arg, crate::assume::Fact::Commutative) {
                        Some(false) => return Some(false),
                        None => value = None,
                        Some(true) => {}
                    }
                }
                value
            });
            self.with_assoc_state(result, crate::expr::AssocState::Commutative(slot))
        } else {
            result
        })
    }

    /// An inherited associative constructor. Flatten in the engine, but
    /// do not run postprocessors registered for the literal Add/Mul class.
    /// The result's owner remains the host class unless flattening collapses
    /// it to an identity or a single non-associative value.
    pub fn assoc_subclass_constructor(
        &self,
        class: &crate::opaque::OpaqueClass,
        args: Vec<Expr>,
        mul: bool,
        evaluate: bool,
    ) -> crate::Result<Expr> {
        self.check_all(&args)?;
        if class.def().assoc_is_mul() != Some(mul) {
            return Err(crate::Error::Type(
                "not an inherited associative class".into(),
            ));
        }
        let mut args = args;
        if evaluate {
            args.retain(|a| if mul { !a.is_one() } else { !a.is_zero() });
        }
        match args.len() {
            0 => return Ok(self.integer(i64::from(mul))),
            1 => return Ok(args.pop().expect("one argument")),
            _ => {}
        }
        let result = if evaluate {
            if mul {
                self.mul_uncached_postprocess(args, false)
            } else {
                self.add_uncached_postprocess(args, false)
            }
        } else if mul {
            self.ordered_assoc(args, crate::Node::Mul, 1)
        } else {
            self.ordered_assoc(args, crate::Node::Add, 0)
        };
        if let Some(error) = super::take_algorithm_error() {
            return Err(error);
        }
        if matches!(result.node(), crate::Node::Add(_) if !mul)
            || matches!(result.node(), crate::Node::Mul(_) if mul)
        {
            self.opaque(class, &crate::order::sympy_args(&result))
                .map(|owned| {
                    let slot = crate::assume::ask(&result, crate::assume::Fact::Commutative);
                    self.with_assoc_state(owned, crate::expr::AssocState::Commutative(slot))
                })
        } else {
            Ok(result)
        }
    }

    /// AssocOp.__new__, retaining the raw call's typed cache signature.
    /// Unlike _from_args/_new_rawargs, evaluate=False is still cached.
    pub fn assoc_constructor(
        &self,
        args: Vec<Expr>,
        mul: bool,
        evaluate: bool,
        signature: AssocSignature,
    ) -> crate::Result<Expr> {
        self.check_all(&args)?;
        // Internal normalization remains evaluated even inside a host's
        // evaluate(False) context. Never reuse it as an unevaluated result.
        let mode = u8::from(mul) + 2 * u8::from(!evaluate);
        let result = memo_with_signature(self, mode, args, signature, |args| {
            if evaluate {
                if mul {
                    self.mul_uncached(args)
                } else {
                    self.add_uncached(args)
                }
            } else if mul {
                self.ordered_assoc(args, crate::Node::Mul, 1)
            } else {
                self.ordered_assoc(args, crate::Node::Add, 0)
            }
        });
        if let Some(error) = super::take_algorithm_error() {
            return Err(error);
        }
        // `AssocOp.__new__` runs the constructor postprocessors on the
        // unevaluated product too (bras and kets make inner and outer
        // products).
        if mul
            && !evaluate
            && matches!(result.node(), crate::Node::Mul(_))
            && let Some(ext) = crate::ext::opaque::mul_postprocessor(result.args())
        {
            return ext.postprocess_mul(self, &result);
        }
        Ok(result)
    }
}

#[cfg(test)]
#[path = "assoc_memo/tests.rs"]
mod tests;
