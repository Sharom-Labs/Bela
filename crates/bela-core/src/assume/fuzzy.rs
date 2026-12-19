/// SymPy's `fuzzy_and`.
pub fn fuzzy_and(it: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut rv = Some(true);
    for v in it {
        match v {
            Some(false) => return Some(false),
            None => rv = None,
            Some(true) => {}
        }
    }
    rv
}

/// SymPy's `fuzzy_or`.
pub fn fuzzy_or(it: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut rv = Some(false);
    for v in it {
        match v {
            Some(true) => return Some(true),
            None => rv = None,
            Some(false) => {}
        }
    }
    rv
}

pub fn fuzzy_not(v: Option<bool>) -> Option<bool> {
    v.map(|b| !b)
}

/// SymPy's `_fuzzy_group(args, quick_exit)`.
pub fn fuzzy_group(it: impl IntoIterator<Item = Option<bool>>, quick_exit: bool) -> Option<bool> {
    let mut saw_other = false;
    for v in it {
        match v {
            Some(true) => continue,
            None => return None,
            Some(false) => {
                if quick_exit && saw_other {
                    return None;
                }
                saw_other = true;
            }
        }
    }
    Some(!saw_other)
}
