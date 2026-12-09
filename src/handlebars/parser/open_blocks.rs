use std::collections::HashMap;

use crate::handlebars::ast::{Expression, Original};

/// The paths of the blocks whose closing tags have not been read yet, the
/// innermost last. When recovering, it counts the open blocks by their
/// `original` value, so that it checks whether a closing tag closes any of
/// them without reading every path.
#[derive(Debug)]
pub(super) struct OpenBlocks {
    paths: Vec<Expression>,
    counts: HashMap<OriginalKey, usize>,
    /// Whether to keep `counts`, which only recovery reads.
    count_originals: bool,
}

/// An `original` value that can be hashed. Two keys are equal when the
/// values are equal by JavaScript's `===`.
#[derive(Debug, PartialEq, Eq, Hash)]
enum OriginalKey {
    String(String),
    /// The bits of the number, with `-0` stored as `0`.
    Number(u64),
    Boolean(bool),
    Undefined,
    Null,
}

impl OriginalKey {
    /// The key of a value, or `None` for `NaN`, which equals nothing.
    fn new(original: Original) -> Option<OriginalKey> {
        Some(match original {
            Original::String(text) => OriginalKey::String(text.to_owned()),
            Original::Number(number) if number.is_nan() => return None,
            Original::Number(0.0) => OriginalKey::Number(0.0f64.to_bits()),
            Original::Number(number) => OriginalKey::Number(number.to_bits()),
            Original::Boolean(value) => OriginalKey::Boolean(value),
            Original::Undefined => OriginalKey::Undefined,
            Original::Null => OriginalKey::Null,
        })
    }
}

impl OpenBlocks {
    pub(super) fn new(count_originals: bool) -> OpenBlocks {
        OpenBlocks {
            paths: Vec::new(),
            counts: HashMap::new(),
            count_originals,
        }
    }

    pub(super) fn push(&mut self, path: Expression) {
        if self.count_originals {
            if let Some(key) = OriginalKey::new(path.original()) {
                *self.counts.entry(key).or_default() += 1;
            }
        }
        self.paths.push(path);
    }

    pub(super) fn pop(&mut self) -> Option<Expression> {
        let path = self.paths.pop()?;
        if !self.count_originals {
            return Some(path);
        }
        if let Some(count) =
            OriginalKey::new(path.original()).and_then(|key| self.counts.get_mut(&key))
        {
            *count -= 1;
        }
        Some(path)
    }

    pub(super) fn last(&self) -> Option<&Expression> {
        self.paths.last()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Whether an open block's path has the same `original` value. It needs
    /// `count_originals`.
    pub(super) fn contains_original(&self, original: Original) -> bool {
        OriginalKey::new(original)
            .and_then(|key| self.counts.get(&key))
            .is_some_and(|&count| count > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_as_javascript_compares_them() {
        assert_eq!(
            OriginalKey::new(Original::Number(-0.0)),
            OriginalKey::new(Original::Number(0.0))
        );
        assert_eq!(OriginalKey::new(Original::Number(f64::NAN)), None);
        assert_ne!(
            OriginalKey::new(Original::Number(1.0)),
            OriginalKey::new(Original::String("1"))
        );
    }
}
