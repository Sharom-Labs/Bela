//! An antiderivative as a sum of few functions with short coefficients.
//!
//! A reduction by steps gives the same few functions over and over, each time
//! with another coefficient that is a sum of what the steps below it gave.
//! Written out, the coefficients of ten steps can take a million characters.
use bela_core::hash::ExprMap;
use bela_core::number::Number;
use bela_core::{Context, Expr, Node};

use crate::coefficients::Coefficients;
use crate::eval::free_of;

/// An antiderivative up to this size stays as the rules give it.
const SHORT: usize = 60;
/// How many different functions are gathered at most.
const FUNCTIONS: usize = 200;

/// `e` with one coefficient for each function of `x` in it, without its terms
/// free of `x`. `None` where that isn't shorter.
pub(crate) fn gathered(c: &Context, e: &Expr, x: &Expr) -> Option<Expr> {
    if size_up_to(e, SHORT + 1) <= SHORT {
        return None;
    }
    let mut functions = Functions::default();
    functions.add(c, e, x, &c.one())?;
    let mut terms = vec![];
    let all: Vec<Expr> = functions
        .found
        .iter()
        .flat_map(|(_, all)| all.clone())
        .collect();
    let mut field = Coefficients::new(c, &all);
    for (function, coefficients) in functions.found {
        let coefficient = field.sum(&coefficients)?;
        if !coefficient.is_zero() {
            terms.push(c.mul(vec![coefficient, function]).ok()?);
        }
    }
    let new = c.add(terms).ok()?;
    let most = size_up_to(&new, usize::MAX);
    (size_up_to(e, most + 1) > most).then_some(new)
}

/// The size of `e` as a tree, or `most` where it is at least that.
fn size_up_to(e: &Expr, most: usize) -> usize {
    let mut size = 1;
    for a in e.args() {
        if size >= most {
            return most;
        }
        size += size_up_to(a, most - size);
    }
    size
}

/// The functions in the order found, with their coefficients.
#[derive(Default)]
struct Functions {
    found: Vec<(Expr, Vec<Expr>)>,
    place: ExprMap<usize>,
}

impl Functions {
    /// Adds `coefficient*e`; `None` if there are too many functions.
    fn add(&mut self, c: &Context, e: &Expr, x: &Expr, coefficient: &Expr) -> Option<()> {
        if free_of(e, x) {
            return Some(());
        }
        let factors = match e.node() {
            Node::Add(terms) => {
                for term in terms {
                    self.add(c, term, x, coefficient)?;
                }
                return Some(());
            }
            Node::Mul(factors) => factors.to_vec(),
            _ => vec![e.clone()],
        };
        let (constant, varying): (Vec<Expr>, Vec<Expr>) = factors
            .into_iter()
            .partition(|f| free_of(f, x) && !is_root(f));
        let coefficient = &if constant.is_empty() {
            coefficient.clone()
        } else {
            c.mul([vec![coefficient.clone()], constant].concat()).ok()?
        };
        // A sum of functions with a common factor; a polynomial stays whole.
        if let Some(sum) = varying.iter().position(|f| {
            matches!(f.node(), Node::Add(terms) if varying.len() == 1 || terms.iter().any(transcendental))
        }) {
            let Node::Add(terms) = varying[sum].node() else {
                return None;
            };
            for term in terms {
                let mut product = varying.clone();
                product[sum] = term.clone();
                self.add(c, &c.mul(product).ok()?, x, coefficient)?;
            }
            return Some(());
        }
        let function = c.mul(varying).ok()?;
        let place = *self.place.entry(function.clone()).or_insert_with(|| {
            self.found.push((function, vec![]));
            self.found.len() - 1
        });
        self.found[place].1.push(coefficient.clone());
        (self.found.len() <= FUNCTIONS).then_some(())
    }
}

/// Whether `e` has a power that isn't an integer. Such a factor stays with the
/// function, so that the coefficients are rational.
fn is_root(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow([_, n]) if !matches!(n.node(), Node::Number(Number::Integer(_))))
}

fn transcendental(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(..)) || e.args().iter().any(transcendental)
}
