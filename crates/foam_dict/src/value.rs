//! The dictionary tree: [`Dict`], [`Entry`] and [`Value`].

/// A single value token or group inside an entry.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Integer such as a vertex label.
    Int(i64),
    /// Floating-point number.
    Float(f64),
    /// Bare word, including macro references such as `$x` and keywords such as `hex`.
    Word(String),
    /// Quoted string (content without the quotes, `\"` already unescaped).
    Str(String),
    /// Round-bracket list `( ... )`.
    List(Vec<Value>),
    /// Square-bracket list `[ ... ]`, used for dimension sets.
    Square(Vec<Value>),
    /// Nested dictionary `{ ... }` appearing as a list item or value.
    Dict(Dict),
    /// Verbatim `#{ ... #}` code block content (unsupported at runtime, kept for reporting).
    Verbatim(String),
}

impl Value {
    /// Returns the value as `f64` if it is an [`Value::Int`] or [`Value::Float`].
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// Returns the value as a non-negative index if it is a non-negative [`Value::Int`].
    pub fn as_usize(&self) -> Option<usize> {
        match self {
            Value::Int(i) => usize::try_from(*i).ok(),
            _ => None,
        }
    }

    /// Returns the word text if this is a [`Value::Word`].
    pub fn as_word(&self) -> Option<&str> {
        match self {
            Value::Word(w) => Some(w),
            _ => None,
        }
    }

    /// Returns the items if this is a round-bracket [`Value::List`].
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }
}

/// One entry of a dictionary.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// `keyword value value ... ;`
    Values {
        /// Entry keyword.
        keyword: String,
        /// Values between the keyword and the `;`.
        values: Vec<Value>,
    },
    /// `keyword { ... }`
    Dict {
        /// Entry keyword.
        keyword: String,
        /// The sub-dictionary.
        dict: Dict,
    },
    /// A directive such as `#include "file"` (no `;`, arguments end at the line end).
    Directive {
        /// Directive name including the leading `#`.
        name: String,
        /// Arguments on the same line.
        args: Vec<Value>,
    },
}

impl Entry {
    /// Returns the keyword, or `None` for a directive.
    pub fn keyword(&self) -> Option<&str> {
        match self {
            Entry::Values { keyword, .. } | Entry::Dict { keyword, .. } => Some(keyword),
            Entry::Directive { .. } => None,
        }
    }
}

/// An ordered dictionary. Entry order is preserved; duplicate keywords are kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict {
    /// Entries in source order.
    pub entries: Vec<Entry>,
}

impl Dict {
    /// Finds the first entry with `keyword`.
    pub fn find_entry(&self, keyword: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.keyword() == Some(keyword))
    }

    /// Finds the values of the first `keyword value...;` entry.
    pub fn find_values(&self, keyword: &str) -> Option<&[Value]> {
        match self.find_entry(keyword)? {
            Entry::Values { values, .. } => Some(values),
            _ => None,
        }
    }

    /// Finds the first `keyword { ... }` sub-dictionary.
    pub fn find_dict(&self, keyword: &str) -> Option<&Dict> {
        match self.find_entry(keyword)? {
            Entry::Dict { dict, .. } => Some(dict),
            _ => None,
        }
    }
}
