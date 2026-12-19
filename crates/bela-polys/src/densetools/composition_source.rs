//! Composition over source trees, without padding missing polynomial levels.
use super::reversion::RevertHost;
use crate::densebasic::Dmp;
use crate::domain::Dom;

pub trait ComposeHost: RevertHost {
    fn length(&self, value: &Self::Scalar) -> Result<usize, Self::Error>;
    fn item(&self, value: &Self::Scalar, index: usize) -> Result<Self::Scalar, Self::Error>;
    fn trailing(&self, value: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn slice(
        &self,
        value: &Self::Scalar,
        start: usize,
        stop: Option<usize>,
    ) -> Result<Self::Scalar, Self::Error>;
    fn items(&self, value: &Self::Scalar) -> Result<Vec<Self::Scalar>, Self::Error>;
    fn list(&self, items: Vec<Self::Scalar>) -> Self::Scalar;
    fn convert(&self, value: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    /// Only intrinsic, already canonical carriers; this must not run protocols.
    fn canonical(&self, value: &Self::Scalar, level: usize) -> Option<Dmp>;
    fn publish(&self, value: Dmp) -> Self::Scalar;
    fn domain(&self) -> &Dom;
    fn inplace(
        &self,
        operation: &str,
        a: &Self::Scalar,
        b: &Self::Scalar,
    ) -> Result<Option<Self::Scalar>, Self::Error>;
    fn type_error_message<'a>(&self, error: &'a Self::Error) -> Option<&'a str>;
    fn type_error(&self, message: String) -> Self::Error;
}

type R<H> = Result<<H as RevertHost>::Scalar, <H as RevertHost>::Error>;

fn augmented_message(message: &str, operation: &str) -> Option<String> {
    let prefix = format!("unsupported operand type(s) for {operation}:");
    message
        .strip_prefix(&prefix)
        .map(|types| format!("unsupported operand type(s) for {operation}=:{types}"))
}
fn assign<H: ComposeHost>(h: &H, operation: &str, a: &H::Scalar, b: &H::Scalar) -> R<H> {
    if let Some(value) = h.inplace(operation, a, b)? {
        return Ok(value);
    }
    let result = if operation == "+" {
        h.add(a, b)
    } else {
        h.mul(a, b)
    };
    result.map_err(|error| {
        if let Some(message) = h
            .type_error_message(&error)
            .and_then(|m| augmented_message(m, operation))
        {
            h.type_error(message)
        } else {
            error
        }
    })
}

fn zero<H: ComposeHost>(h: &H, level: i64) -> H::Scalar {
    let mut value = h.list(vec![]);
    for _ in 0..level {
        value = h.list(vec![value]);
    }
    value
}
fn zero_p<H: ComposeHost>(h: &H, f: &H::Scalar, level: i64) -> Result<bool, H::Error> {
    let mut value = f.clone();
    let mut remaining = level;
    while remaining != 0 {
        if h.length(&value)? != 1 {
            return Ok(false);
        }
        value = h.item(&value, 0)?;
        remaining = remaining.saturating_sub(1);
    }
    Ok(!h.truth(&value)?)
}
fn degree<H: ComposeHost>(h: &H, f: &H::Scalar, level: i64) -> Result<isize, H::Error> {
    if zero_p(h, f, level)? {
        Ok(-1)
    } else {
        Ok(h.length(f)? as isize - 1)
    }
}
fn strip<H: ComposeHost>(h: &H, f: H::Scalar, level: i64) -> R<H> {
    if level != 0 && zero_p(h, &f, level)? {
        return Ok(f);
    }
    if level == 0 && (!h.truth(&f)? || h.truth(&h.item(&f, 0)?)?) {
        return Ok(f);
    }
    let mut count = 0;
    for coefficient in h.items(&f)? {
        let empty = if level == 0 {
            !h.truth(&coefficient)?
        } else {
            zero_p(h, &coefficient, level.saturating_sub(1))?
        };
        if !empty {
            break;
        }
        count += 1;
    }
    if level != 0 && count == h.length(&f)? {
        Ok(zero(h, level))
    } else {
        h.slice(&f, count, None)
    }
}
fn add<H: ComposeHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: i64) -> R<H> {
    if level == 0 {
        if !h.truth(f)? {
            return Ok(g.clone());
        }
        if !h.truth(g)? {
            return Ok(f.clone());
        }
    }
    let df = degree(h, f, level)?;
    if df < 0 {
        return Ok(g.clone());
    }
    let dg = degree(h, g, level)?;
    if dg < 0 {
        return Ok(f.clone());
    }
    let difference = df.abs_diff(dg);
    let (prefix, f, g) = if df > dg {
        (
            h.slice(f, 0, Some(difference))?,
            h.slice(f, difference, None)?,
            g.clone(),
        )
    } else if dg > df {
        (
            h.slice(g, 0, Some(difference))?,
            f.clone(),
            h.slice(g, difference, None)?,
        )
    } else {
        (h.list(vec![]), f.clone(), g.clone())
    };
    let mut tail = Vec::new();
    for (a, b) in h.items(&f)?.into_iter().zip(h.items(&g)?) {
        tail.push(if level == 0 {
            h.add(&a, &b)?
        } else {
            add(h, &a, &b, level.saturating_sub(1))?
        });
    }
    let tail = h.list(tail);
    if df == dg {
        strip(h, tail, level)
    } else {
        h.add(&prefix, &tail)
    }
}
fn ground_mul<H: ComposeHost>(h: &H, f: &H::Scalar, c: &H::Scalar, level: i64) -> R<H> {
    if level == 0 && (!h.truth(f)? || !h.truth(c)?) {
        return Ok(h.list(vec![]));
    }
    let mut output = Vec::new();
    for coefficient in h.items(f)? {
        output.push(if level == 0 {
            h.mul(&coefficient, c)?
        } else {
            ground_mul(h, &coefficient, c, level.saturating_sub(1))?
        });
    }
    Ok(h.list(output))
}
fn square<H: ComposeHost>(h: &H, f: &H::Scalar, level: i64) -> R<H> {
    let df = if level == 0 {
        h.length(f)? as isize - 1
    } else {
        degree(h, f, level)?
    };
    if df < 0 {
        return Ok(if level == 0 {
            h.list(vec![])
        } else {
            f.clone()
        });
    }
    let df = df as usize;
    let mut output = Vec::new();
    for i in 0..=2 * df {
        let lo = i.saturating_sub(df);
        let count = i.min(df) - lo + 1;
        let middle = lo + count / 2;
        let mut c = if level == 0 {
            h.zero()
        } else {
            zero(h, level.saturating_sub(1))
        };
        for j in lo..middle {
            let a = h.item(f, j)?;
            let b = h.item(f, i - j)?;
            let product = if level == 0 {
                h.mul(&a, &b)?
            } else {
                multiply(h, &a, &b, level.saturating_sub(1))?
            };
            c = if level == 0 {
                assign(h, "+", &c, &product)?
            } else {
                add(h, &c, &product, level.saturating_sub(1))?
            };
        }
        c = if level == 0 {
            assign(h, "+", &c, &c)?
        } else {
            ground_mul(h, &c, &h.two(), level.saturating_sub(1))?
        };
        if count % 2 == 1 {
            let middle = h.item(f, middle)?;
            let product = if level == 0 {
                h.square(&middle)?
            } else {
                square(h, &middle, level.saturating_sub(1))?
            };
            c = if level == 0 {
                assign(h, "+", &c, &product)?
            } else {
                add(h, &c, &product, level.saturating_sub(1))?
            };
        }
        output.push(c);
    }
    strip(h, h.list(output), level)
}
pub(crate) fn multiply<H: ComposeHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: i64) -> R<H> {
    if let Ok(level) = usize::try_from(level) {
        if let (Some(f), Some(g)) = (h.canonical(f, level), h.canonical(g, level)) {
            return Ok(h.publish(crate::densearith::dmp_mul(&f, &g, level, h.domain())));
        }
    }
    if h.equal(f, g)? {
        return square(h, f, level);
    }
    if level == 0 && (!h.truth(f)? || !h.truth(g)?) {
        return Ok(h.list(vec![]));
    }
    let df = degree(h, f, level)?;
    if df < 0 {
        return Ok(f.clone());
    }
    let dg = degree(h, g, level)?;
    if dg < 0 {
        return Ok(g.clone());
    }
    let (df, dg) = (df as usize, dg as usize);
    let mut output = Vec::new();
    for i in 0..=df + dg {
        let mut c = if level == 0 {
            h.zero()
        } else {
            zero(h, level.saturating_sub(1))
        };
        for j in i.saturating_sub(dg)..=df.min(i) {
            let a = h.item(f, j)?;
            let b = h.item(g, i - j)?;
            let product = if level == 0 {
                h.mul(&a, &b)?
            } else {
                multiply(h, &a, &b, level.saturating_sub(1))?
            };
            c = if level == 0 {
                assign(h, "+", &c, &product)?
            } else {
                add(h, &c, &product, level.saturating_sub(1))?
            };
        }
        output.push(c);
    }
    strip(h, h.list(output), level)
}
fn add_constant<H: ComposeHost>(h: &H, f: &H::Scalar, c: &H::Scalar, level: i64) -> R<H> {
    let empty = if level == 0 {
        !h.truth(c)?
    } else {
        zero_p(h, c, level.saturating_sub(1))?
    };
    if empty {
        return Ok(f.clone());
    }
    let n = h.length(f)?;
    if n == 0 {
        return h.add(&h.list(vec![c.clone()]), f);
    }
    let tail = h.item(f, n - 1)?;
    let sum = if level == 0 {
        h.add(&tail, c)?
    } else {
        add(h, &tail, c, level.saturating_sub(1))?
    };
    if n == 1 {
        let result = h.add(&h.list(vec![sum]), &h.slice(f, 1, None)?)?;
        return strip(h, result, level);
    }
    let prefix = h.slice(f, 0, Some(n - 1))?;
    // Keep both concatenations: tuple/list mixtures fail at the source boundary.
    let result = h.add(&prefix, &h.list(vec![sum]))?;
    h.add(&result, &h.slice(f, n, None)?)
}
fn evaluate<H: ComposeHost>(h: &H, f: &H::Scalar, a: &H::Scalar) -> R<H> {
    if !h.truth(a)? {
        let trailing = if h.truth(f)? {
            h.trailing(f)?
        } else {
            h.zero()
        };
        return h.convert(&trailing);
    }
    let mut result = h.zero();
    for coefficient in h.items(f)? {
        result = assign(h, "*", &result, a)?;
        result = assign(h, "+", &result, &coefficient)?;
    }
    Ok(result)
}

/// Horner composition observes only the subtrees reached by source arithmetic.
/// A constant/zero outer polynomial must not force conversion of its argument.
pub fn compose<H: ComposeHost>(h: &H, f: &H::Scalar, g: &H::Scalar, level: i64) -> R<H> {
    if level == 0 {
        if h.length(g)? <= 1 {
            let point = if h.truth(g)? { h.item(g, 0)? } else { h.zero() };
            let value = evaluate(h, f, &point)?;
            return strip(h, h.list(vec![value]), 0);
        }
        if !h.truth(f)? {
            return Ok(h.list(vec![]));
        }
    } else if zero_p(h, f, level)? {
        return Ok(f.clone());
    }
    let first = h.item(f, 0)?;
    let mut result = h.list(vec![first]);
    let coefficients = h.items(&h.slice(f, 1, None)?)?;
    if coefficients.is_empty() {
        return Ok(result);
    }
    if let Ok(level) = usize::try_from(level) {
        if let (Some(f), Some(g)) = (h.canonical(f, level), h.canonical(g, level)) {
            return Ok(h.publish(super::dmp_compose(&f, &g, level, h.domain())));
        }
    }
    for coefficient in coefficients {
        result = multiply(h, &result, g, level)?;
        result = add_constant(h, &result, &coefficient, level)?;
    }
    Ok(result)
}

#[cfg(test)]
#[path = "composition_source/tests.rs"]
mod tests;
