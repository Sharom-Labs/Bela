//! Keyword arguments of the by-name calls (`api::call`, the code printers),
//! read by name; unread names are an error, as Python's unexpected keyword
//! arguments are.

use crate::Result;
use crate::error::Error;
use crate::expr::{Expr, Node, Special};
use crate::number::Number;

pub struct Kwargs<'a> {
    func: &'a str,
    items: Vec<(&'a str, Option<Expr>)>,
}

impl<'a> Kwargs<'a> {
    pub fn new(func: &'a str, kwargs: &'a [(&'a str, Expr)]) -> Self {
        Kwargs {
            func,
            items: kwargs.iter().map(|(k, v)| (*k, Some(v.clone()))).collect(),
        }
    }

    fn take(&mut self, name: &str) -> Option<Expr> {
        self.items
            .iter_mut()
            .find(|(k, _)| *k == name)
            .and_then(|(_, v)| v.take())
    }

    fn bad(&self, name: &str, what: &str, v: &Expr) -> Error {
        Error::Type(format!(
            "{}(): keyword argument {name} must be {what}, not {v}",
            self.func
        ))
    }

    /// A boolean keyword: `true`/`false` or an integer 1/0.
    pub fn opt_bool(&mut self, name: &str) -> Result<Option<bool>> {
        let Some(v) = self.take(name) else {
            return Ok(None);
        };
        match v.node() {
            Node::Special(Special::True) => return Ok(Some(true)),
            Node::Special(Special::False) => return Ok(Some(false)),
            _ => {}
        }
        match v.as_number() {
            Some(Number::Integer(i)) if i.is_zero() => Ok(Some(false)),
            Some(Number::Integer(i)) if i.to_i64() == Some(1) => Ok(Some(true)),
            _ => Err(self.bad(name, "a boolean", &v)),
        }
    }

    pub fn bool(&mut self, name: &str, default: bool) -> Result<bool> {
        Ok(self.opt_bool(name)?.unwrap_or(default))
    }

    pub fn int(&mut self, name: &str, default: i64) -> Result<i64> {
        let Some(v) = self.take(name) else {
            return Ok(default);
        };
        match v.as_number() {
            Some(Number::Integer(i)) => i.to_i64().ok_or_else(|| self.bad(name, "small", &v)),
            _ => Err(self.bad(name, "an integer", &v)),
        }
    }

    /// A string keyword, given as a symbol of that name.
    pub fn opt_string(&mut self, name: &str) -> Result<Option<String>> {
        let Some(v) = self.take(name) else {
            return Ok(None);
        };
        match v.node() {
            Node::Symbol(_) => Ok(Some(crate::display::to_str(&v))),
            _ => Err(self.bad(name, "a string (a symbol)", &v)),
        }
    }

    pub fn string(&mut self, name: &str, default: &str) -> Result<String> {
        Ok(self
            .opt_string(name)?
            .unwrap_or_else(|| default.to_string()))
    }

    /// A keyword's value as it was given.
    pub fn opt_expr(&mut self, name: &str) -> Option<Expr> {
        self.take(name)
    }

    /// The names no option has read yet.
    pub fn unread(&self) -> Vec<&'a str> {
        self.items
            .iter()
            .filter(|(_, v)| v.is_some())
            .map(|(k, _)| *k)
            .collect()
    }

    /// Fail on a keyword no option read.
    pub fn finish(self) -> Result<()> {
        match self.items.iter().find(|(_, v)| v.is_some()) {
            Some((k, _)) => Err(Error::Type(format!(
                "{}() got an unexpected keyword argument '{k}'",
                self.func
            ))),
            None => Ok(()),
        }
    }
}
