//! Content/primitive traversal before canonical dense coefficient projection.
use crate::densebasic::Dmp;
use crate::densetools::composition_source::ComposeHost;
use crate::densetools::integer_source::FactorHost;
use crate::domain::{Coef, Dom, PolyError};
use num_bigint::BigInt;

/// Container protocols used by dense zero tests and dictionary traversal.
/// Separate from coefficient decoding: even an invalid scalar is read only
/// when the source algorithm reaches it.
pub trait TreeHost {
    type Value: Clone;
    type Error;
    fn tree_length(&self, value: &Self::Value) -> Result<usize, Self::Error>;
    fn tree_item(&self, value: &Self::Value, index: usize) -> Result<Self::Value, Self::Error>;
    fn tree_truth(&self, value: &Self::Value) -> Result<bool, Self::Error>;
}
impl<H: ComposeHost> TreeHost for H {
    type Value = H::Scalar;
    type Error = H::Error;
    fn tree_length(&self, value: &H::Scalar) -> Result<usize, H::Error> {
        self.length(value)
    }
    fn tree_item(&self, value: &H::Scalar, index: usize) -> Result<H::Scalar, H::Error> {
        self.item(value, index)
    }
    fn tree_truth(&self, value: &H::Scalar) -> Result<bool, H::Error> {
        self.truth(value)
    }
}
fn zero_p<H: TreeHost>(h: &H, f: &H::Value, mut level: i64) -> Result<bool, H::Error> {
    let mut f = f.clone();
    while level != 0 {
        if h.tree_length(&f)? != 1 {
            return Ok(false);
        }
        f = h.tree_item(&f, 0)?;
        level = level.saturating_sub(1);
    }
    Ok(!h.tree_truth(&f)?)
}
/// The observable traversal performed by dmp_to_dict in multi-deflation.
/// No padding, coefficient conversion, or eager validation of another tree.
fn dictionary_walk<H: TreeHost>(h: &H, f: &H::Value, level: i64) -> Result<(), H::Error> {
    if level != 0 {
        // The zero=False guard still evaluates dmp_zero_p before degree
        // performs its independent zero test.
        zero_p(h, f, level)?;
    }
    let length = if level == 0 {
        h.tree_truth(f)?;
        h.tree_length(f)?
    } else if zero_p(h, f, level)? {
        0
    } else {
        h.tree_length(f)?
    };
    for index in (0..length).rev() {
        let coefficient = h.tree_item(f, index)?;
        if level == 0 {
            h.tree_truth(&coefficient)?;
        } else {
            dictionary_walk(h, &coefficient, level.saturating_sub(1))?;
        }
    }
    Ok(())
}

pub trait EuclidHost: FactorHost {
    fn repr_source(&self, value: &Self::Scalar) -> Result<String, Self::Error>;
    fn equal_source(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<bool, Self::Error>;
    fn intrinsic_integer(&self, value: &Self::Scalar) -> Result<Option<BigInt>, Self::Error>;
    fn rational_input(
        &self,
        value: &Self::Scalar,
    ) -> Result<crate::pythonrational::Input, Self::Error>;
    fn nominal_type(&self, value: &Self::Scalar) -> String;
    fn ordinary_multiply(
        &self,
        a: &Self::Scalar,
        b: &Self::Scalar,
    ) -> Result<Self::Scalar, Self::Error>;
    fn nonnegative(&self, value: &Self::Scalar) -> Result<bool, Self::Error>;
}
#[derive(Debug)]
pub enum SourceError<E> {
    Protocol(E),
    Algebra(PolyError),
    Rational(crate::pythonrational::Error),
    DivisionFailed(String),
}
impl<E> From<E> for SourceError<E> {
    fn from(e: E) -> Self {
        Self::Protocol(e)
    }
}
type R<H> = Result<
    <H as crate::densetools::reversion::RevertHost>::Scalar,
    SourceError<<H as crate::densetools::reversion::RevertHost>::Error>,
>;

fn lc<H: EuclidHost>(h: &H, f: &H::Scalar) -> Result<H::Scalar, H::Error> {
    if h.truth(f)? {
        h.item(f, 0)
    } else {
        Ok(h.zero())
    }
}
fn ground_lc<H: EuclidHost>(h: &H, f: &H::Scalar, mut level: i64) -> Result<H::Scalar, H::Error> {
    let mut f = f.clone();
    while level != 0 {
        if !h.truth(&f)? {
            if level < 0 {
                // The source would repeatedly take the LC of domain zero.
                return Err(h.type_error(
                    "ground leading coefficient does not terminate at a negative level".into(),
                ));
            }
            return Ok(h.zero());
        }
        f = h.item(&f, 0)?;
        level = level.saturating_sub(1);
    }
    lc(h, &f)
}
fn one_p<H: EuclidHost>(h: &H, f: &H::Scalar, mut level: i64) -> Result<bool, H::Error> {
    if !h.truth(&h.one())? {
        return zero_p(h, f, level);
    }
    let mut f = f.clone();
    while level != 0 {
        if let Dom::FF(field) = h.domain() {
            if h.nominal_type(&f) == "ModularInteger" {
                return Err(h.type_error(format!(
                    "object of type '{}' has no len()",
                    field.source_dtype_name()
                )));
            }
        }
        if h.length(&f)? != 1 {
            return Ok(false);
        }
        f = h.item(&f, 0)?;
        level = level.saturating_sub(1);
    }
    h.equal_source(&f, &h.list(vec![h.one()]))
}
fn project<H: EuclidHost>(h: &H, f: &H::Scalar, level: usize) -> Result<Dmp, H::Error> {
    let values = h.items(f)?;
    if level == 0 {
        values
            .iter()
            .map(|c| match h.intrinsic_integer(c)? {
                Some(n) => Ok(h.domain().from_int(n)),
                None => h.decode(c),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Dmp::L)
    } else {
        values
            .iter()
            .map(|c| project(h, c, level - 1))
            .collect::<Result<Vec<_>, _>>()
            .map(Dmp::N)
    }
}
fn negate<H: EuclidHost>(h: &H, f: &H::Scalar, level: usize) -> R<H> {
    let mut result = vec![];
    for c in h.items(f)? {
        result.push(if level == 0 {
            h.neg(&c)?
        } else {
            negate(h, &c, level - 1)?
        });
    }
    Ok(h.list(result))
}
fn scalar_content<H: EuclidHost>(h: &H, f: &H::Scalar) -> Result<Coef, SourceError<H::Error>> {
    let k = h.domain();
    let mut content = k.zero();
    for c in h.items(f)? {
        let c = if *k == Dom::ZZ {
            Coef::Int(h.index_value(&c)?)
        } else {
            // RationalField numerator/denominator protocols, not conversion.
            let numerator = h.index_value(&h.attribute(&c, "numerator")?)?;
            let denominator = h.index_value(&h.attribute(&c, "denominator")?)?;
            if denominator == BigInt::from(0) {
                return Err(SourceError::Algebra(PolyError::ZeroDivision));
            }
            Coef::Rat(num_rational::BigRational::new(numerator, denominator))
        };
        content = k.try_gcd(&content, &c).map_err(SourceError::Algebra)?;
        if *k != Dom::QQ && k.is_one(&content) {
            break;
        }
    }
    Ok(content)
}
fn domain_quotient<H: EuclidHost>(h: &H, a: &H::Scalar, b: &H::Scalar) -> R<H> {
    if *h.domain() != Dom::QQ {
        return Ok(h.div(a, b)?);
    }
    use crate::pythonrational::{Input, construct};
    let (a, _) = construct(h.rational_input(a)?, None).map_err(SourceError::Rational)?;
    let (b, _) = construct(h.rational_input(b)?, None).map_err(SourceError::Rational)?;
    let (q, _) = construct(
        Input::Integer(a.numer() * b.denom()),
        Some(Input::Integer(a.denom() * b.numer())),
    )
    .map_err(SourceError::Rational)?;
    Ok(h.coefficient(&Coef::Rat(q)))
}
fn divide_ground<H: EuclidHost>(h: &H, f: &H::Scalar, divisor: &H::Scalar, level: usize) -> R<H> {
    let mut result = vec![];
    for c in h.items(f)? {
        result.push(if level == 0 {
            domain_quotient(h, &c, divisor)?
        } else {
            divide_ground(h, &c, divisor, level - 1)?
        });
    }
    Ok(h.list(result))
}
fn ordinary_multiply<H: EuclidHost>(
    h: &H,
    a: &H::Scalar,
    b: &H::Scalar,
) -> Result<H::Scalar, H::Error> {
    h.ordinary_multiply(a, b).map_err(|error| {
        if h.type_error_message(&error).is_some_and(|message| {
            message.starts_with("unsupported operand type(s) for *:")
                && matches!(
                    h.nominal_type(a).as_str(),
                    "list" | "tuple" | "str" | "bytes"
                )
        }) {
            h.type_error(format!(
                "can't multiply sequence by non-int of type '{}'",
                h.nominal_type(b)
            ))
        } else {
            error
        }
    })
}
fn monic<H: EuclidHost>(h: &H, f: &H::Scalar) -> R<H> {
    if !h.truth(f)? {
        return Ok(f.clone());
    }
    let c = lc(h, f)?;
    if h.equal_source(&c, &h.one())? {
        return Ok(f.clone());
    }
    let mut values = vec![];
    for a in h.items(f)? {
        values.push(domain_quotient(h, &a, &c)?);
    }
    Ok(h.list(values))
}
fn degree<H: EuclidHost>(h: &H, f: &H::Scalar) -> Result<isize, H::Error> {
    if h.truth(f)? {
        Ok(h.length(f)? as isize - 1)
    } else {
        Ok(-1)
    }
}
fn strip<H: EuclidHost>(h: &H, values: Vec<H::Scalar>) -> R<H> {
    let mut index = 0;
    while index < values.len() && !h.truth(&values[index])? {
        index += 1;
    }
    Ok(h.list(values[index..].to_vec()))
}
// Pseudo-remainders retain ordinary coefficient multiplication. In particular
// nested lists are not silently converted into ground field coefficients.
fn pseudo_remainder<H: EuclidHost>(h: &H, f: &H::Scalar, g: &H::Scalar) -> R<H> {
    let (mut dr, dg) = (degree(h, f)?, degree(h, g)?);
    if !h.truth(g)? {
        return Err(SourceError::Algebra(PolyError::ZeroDivision));
    }
    if dr < dg {
        return Ok(f.clone());
    }
    let lc_g = lc(h, g)?;
    let mut remaining = dr - dg + 1;
    let mut r = f.clone();
    while dr >= dg {
        let lc_r = lc(h, &r)?;
        let shift = (dr - dg) as usize;
        let a = if h.truth(&lc_g)? {
            h.items(&r)?
                .iter()
                .map(|c| ordinary_multiply(h, c, &lc_g))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            vec![]
        };
        let b = if h.truth(&lc_r)? {
            let mut b = h
                .items(g)?
                .iter()
                .map(|c| ordinary_multiply(h, c, &lc_r))
                .collect::<Result<Vec<_>, _>>()?;
            b.extend((0..shift).map(|_| h.zero()));
            b
        } else {
            vec![]
        };
        let mut values = vec![];
        if a.len() >= b.len() {
            let offset = a.len() - b.len();
            values.extend_from_slice(&a[..offset]);
            for (a, b) in a[offset..].iter().zip(&b) {
                values.push(h.sub(a, b)?);
            }
        } else {
            let offset = b.len() - a.len();
            for b in &b[..offset] {
                values.push(h.neg(b)?);
            }
            for (a, b) in a.iter().zip(&b[offset..]) {
                values.push(h.sub(a, b)?);
            }
        }
        r = strip(h, values)?;
        remaining -= 1;
        let next = degree(h, &r)?;
        if next >= dr {
            return Err(SourceError::Algebra(PolyError::Value(
                "polynomial division did not reduce degree".into(),
            )));
        }
        dr = next;
    }
    for _ in 0..remaining {
        r = h.list(
            h.items(&r)?
                .iter()
                .map(|c| ordinary_multiply(h, c, &lc_g))
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    Ok(r)
}
pub fn gcd<H: EuclidHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: usize) -> R<H> {
    let k = h.domain();
    if level > 0 {
        dictionary_walk(h, f, level as i64)?;
        dictionary_walk(h, g, level as i64)?;
        let (zero_f, zero_g) = (zero_p(h, f, level as i64)?, zero_p(h, g, level as i64)?);
        let contain_one =
            !k.is_field() && (one_p(h, f, level as i64)? || one_p(h, g, level as i64)?);
        if zero_f && zero_g {
            return Ok(h.publish(crate::densebasic::dmp_zero(level)));
        }
        if zero_f || zero_g {
            let a = if zero_f { g } else { f };
            let leading = ground_lc(h, a, level as i64)?;
            if k.is_field() {
                if h.equal_source(&leading, &h.one())? {
                    return Ok(a.clone());
                }
                return divide_ground(h, a, &leading, level);
            }
            return if k.is_ff() || h.nonnegative(&leading)? {
                Ok(a.clone())
            } else {
                negate(h, a, level)
            };
        }
        if contain_one {
            return Ok(h.publish(crate::densebasic::dmp_one(level, k)));
        }
        if crate::polyconfig::flag("USE_SIMPLIFY_GCD") && h.length(f)? == 1 && h.length(g)? == 1 {
            let result = gcd(h, &h.item(f, 0)?, &h.item(g, 0)?, level - 1)?;
            // Source simplification returns cofactors too. Their divisions
            // are observable even when the caller only selects the GCD.
            for polynomial in [f, g] {
                for coefficient in h.items(polynomial)? {
                    quotient(h, &coefficient, &result, level - 1)?;
                }
            }
            return Ok(h.list(vec![result]));
        }
    } else {
        let (zero_f, zero_g) = (!h.truth(f)?, !h.truth(g)?);
        if zero_f && zero_g {
            return Ok(h.list(vec![]));
        }
        if zero_f || zero_g {
            let a = if zero_f { g } else { f };
            if k.is_field() {
                return monic(h, a);
            }
            return if h.nonnegative(&lc(h, a)?)? {
                Ok(a.clone())
            } else {
                negate(h, a, 0)
            };
        }
        if *k == Dom::ZZ || (*k == Dom::QQ && crate::polyconfig::flag("USE_HEU_GCD")) {
            if *k == Dom::QQ {
                for polynomial in [f, g] {
                    for coefficient in h.items(polynomial)? {
                        h.index_value(&h.attribute(&coefficient, "denominator")?)?;
                    }
                }
            }
            let df = degree(h, f)?;
            let dg = degree(h, g)?;
            let fc = scalar_content(h, f)?;
            let gc = scalar_content(h, g)?;
            if df == 0 || dg == 0 {
                let content = if *k == Dom::QQ {
                    k.one()
                } else {
                    k.try_gcd(&fc, &gc).map_err(SourceError::Algebra)?
                };
                return Ok(h.list(vec![h.coefficient(&content)]));
            }
        } else if k.is_ff()
            && k.is_field()
            && (h.canonical(f, 0).is_none() || h.canonical(g, 0).is_none())
        {
            let (mut a, mut b) = (f.clone(), g.clone());
            if degree(h, &a)? < degree(h, &b)? {
                std::mem::swap(&mut a, &mut b);
            }
            while h.truth(&b)? {
                let r = pseudo_remainder(h, &a, &b)?;
                a = b;
                b = r;
            }
            return monic(h, &a);
        }
    }
    let (f, g) = (project(h, f, level)?, project(h, g, level)?);
    crate::euclidtools::dmp_gcd(&f, &g, level, k)
        .map(|p| h.publish(p))
        .map_err(SourceError::Algebra)
}
/// Format the source exception from an unreduced polynomial division step.
pub fn division_failure_message(f: &str, g: &str, domain: &Dom) -> String {
    let advice = if domain.is_ex() {
        "You may want to use a different simplification algorithm. Note that in general it's not possible to guarantee to detect zero in this domain."
    } else if !domain.is_exact() {
        "Your working precision or tolerance of computations may be set improperly. Adjust those parameters of the coefficient domain and try again."
    } else {
        "Zero detection is guaranteed in this coefficient domain. This may indicate a bug in SymPy or the domain is user defined and doesn't implement zero detection properly."
    };
    format!(
        "couldn't reduce degree in a polynomial division algorithm when dividing {f} by {g}. This can happen when it's not possible to detect zero in the coefficient domain. The domain of computation is {}. {advice}",
        domain.name()
    )
}
fn quotient<H: EuclidHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: usize) -> R<H> {
    if level == 0 {
        let (mut dr, dg) = (degree(h, f)?, degree(h, g)?);
        if !h.truth(g)? {
            return Err(SourceError::Algebra(PolyError::ZeroDivision));
        }
        let mut q = vec![];
        let mut r = f.clone();
        if dr < dg {
            return Ok(h.list(q));
        }
        let lc_g = lc(h, g)?;
        loop {
            let lc_r = lc(h, &r)?;
            if !h.domain().is_field() && h.truth(&h.remainder(&lc_r, &lc_g)?)? {
                break;
            }
            let c = if h.domain().is_field() {
                domain_quotient(h, &lc_r, &lc_g)?
            } else {
                h.floor_div(&lc_r, &lc_g)?
            };
            let shift = (dr - dg) as usize;
            if h.truth(&c)? {
                if shift >= q.len() {
                    let mut prefix = vec![c.clone()];
                    prefix.extend((q.len()..shift).map(|_| h.zero()));
                    prefix.extend(q);
                    q = prefix;
                } else {
                    let i = q.len() - shift - 1;
                    q[i] = h.add(&q[i], &c)?;
                    q = h.items(&strip(h, q)?)?;
                }
            }
            let mut b = if h.truth(&c)? {
                h.items(g)?
                    .iter()
                    .map(|x| ordinary_multiply(h, x, &c))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                vec![]
            };
            if !b.is_empty() {
                b.extend((0..shift).map(|_| h.zero()));
            }
            // dup_sub(r, []) returns r untouched; stripping it would repair
            // an unstripped leading zero and hide the source failure.
            if !b.is_empty() {
                let a = h.items(&r)?;
                let offset = a.len() - b.len();
                let mut values = a[..offset].to_vec();
                for (a, b) in a[offset..].iter().zip(&b) {
                    values.push(h.sub(a, b)?);
                }
                r = strip(h, values)?;
            }
            let next = degree(h, &r)?;
            if next < dg {
                break;
            }
            if next >= dr {
                return Err(SourceError::DivisionFailed(division_failure_message(
                    &h.repr_source(f)?,
                    &h.repr_source(g)?,
                    h.domain(),
                )));
            }
            dr = next;
        }
        return Ok(h.list(q));
    }
    let (f, g) = (project(h, f, level)?, project(h, g, level)?);
    crate::densearith::dmp_quo(&f, &g, level, h.domain())
        .map(|p| h.publish(p))
        .map_err(SourceError::Algebra)
}
/// The field LCM evaluates the raw product before GCD or coefficient decoding.
/// Once both source reads succeed, reuse the existing quotient/monic kernels.
pub fn field_lcm<H: EuclidHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: i64) -> R<H> {
    let product = crate::densetools::composition_source::multiply(h, f, g, level)?;
    let divisor = signed_gcd(h, f, g, level)?;
    let level = nonnegative_level(h, level)?;
    let (product, divisor) = (project(h, &product, level)?, project(h, &divisor, level)?);
    let quotient = crate::densearith::dmp_quo(&product, &divisor, level, h.domain())
        .map_err(SourceError::Algebra)?;
    crate::densetools::dmp_ground_monic(&quotient, level, h.domain())
        .map(|p| h.publish(p))
        .map_err(SourceError::Algebra)
}
// Negative levels have no ground leaf. Preserve the observable deflation
// reads before rejecting a tree that cannot reach the typed GCD kernel.
pub fn signed_gcd<H: EuclidHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: i64) -> R<H> {
    if let Ok(level) = usize::try_from(level) {
        return gcd(h, f, g, level);
    }
    dictionary_walk(h, f, level)?;
    dictionary_walk(h, g, level)?;
    Err(h
        .type_error("polynomial GCD has no ground coefficients at a negative level".into())
        .into())
}
fn nonnegative_level<H: EuclidHost>(h: &H, level: i64) -> Result<usize, H::Error> {
    usize::try_from(level)
        .map_err(|_| h.type_error("negative level has no ground coefficients".into()))
}
pub fn content<H: EuclidHost>(h: &H, f: &H::Scalar, level: i64) -> R<H> {
    let mut cont = lc(h, f)?;
    let v = level.saturating_sub(1);
    if zero_p(h, f, level)? {
        return Ok(cont);
    }
    for coefficient in h.items(&h.slice(f, 1, None)?)? {
        cont = signed_gcd(h, &cont, &coefficient, v)?;
        if one_p(h, &cont, v)? {
            break;
        }
    }
    let leading = ground_lc(h, &cont, v)?;
    if !h.domain().is_ff() && h.less(&leading, &h.integer_scalar(&BigInt::from(0)))? {
        negate(h, &cont, nonnegative_level(h, v)?)
    } else {
        Ok(cont)
    }
}
type ContentAndPrimitive<S> = (S, S);

pub fn primitive<H: EuclidHost>(
    h: &H,
    f: &H::Scalar,
    level: i64,
) -> Result<ContentAndPrimitive<H::Scalar>, SourceError<H::Error>> {
    let cont = content(h, f, level)?;
    if zero_p(h, f, level)? || one_p(h, &cont, level.saturating_sub(1))? {
        return Ok((cont, f.clone()));
    }
    let v = nonnegative_level(h, level.saturating_sub(1))?;
    let mut result = vec![];
    for c in h.items(f)? {
        result.push(quotient(h, &c, &cont, v)?);
    }
    Ok((cont, h.list(result)))
}

#[cfg(test)]
#[path = "source/tests.rs"]
mod tests;
