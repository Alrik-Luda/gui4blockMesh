//! The syntax of a STEP file (ISO 10303-21): numbered entities, each a name with arguments.
//!
//! Opening a file only notes where each entity stands; one is taken apart when it is asked
//! for. So a file of a hundred megabytes needs little more memory than its own size.

use std::collections::HashMap;

use text_src::{Message, report};

use crate::StepError;

/// One argument of an entity.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `$` (not given) or `*` (follows from others).
    None,
    /// A whole or real number.
    Number(f64),
    /// A text in quotes.
    Text(String),
    /// A word between dots, without them: `T`, `F`, `MILLI`.
    Enum(String),
    /// Another entity, by its number.
    Ref(u64),
    /// A list in brackets.
    List(Vec<Value>),
    /// A value with its type: `LENGTH_MEASURE(25.4)`.
    Typed(String, Vec<Value>),
}

impl Value {
    /// The number, also inside a type.
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Typed(_, args) => args.first()?.number(),
            _ => None,
        }
    }

    /// The entity referred to.
    pub fn entity(&self) -> Option<u64> {
        match self {
            Value::Ref(id) => Some(*id),
            _ => None,
        }
    }

    /// The members of a list; nothing for anything else.
    pub fn list(&self) -> &[Value] {
        match self {
            Value::List(items) => items,
            _ => &[],
        }
    }

    /// The entities a list refers to.
    pub fn entities(&self) -> Vec<u64> {
        self.list().iter().filter_map(Value::entity).collect()
    }

    /// False for `.F.`, true for everything else, as `.T.` is the usual case.
    pub fn is_true(&self) -> bool {
        !matches!(self, Value::Enum(word) if word == "F")
    }
}

/// An entity: one name with its arguments, or several (`#5=(A()B(1.))`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entity {
    /// The names with their arguments.
    pub parts: Vec<(String, Vec<Value>)>,
}

impl Entity {
    /// The first name.
    pub fn name(&self) -> &str {
        self.parts.first().map_or("", |(name, _)| name)
    }

    /// The arguments of the part called `name`.
    pub fn part(&self, name: &str) -> Option<&[Value]> {
        (self.parts.iter())
            .find(|(part, _)| part == name)
            .map(|(_, args)| args.as_slice())
    }

    /// Argument `index` of the first part.
    pub fn arg(&self, index: usize) -> &Value {
        (self.parts.first())
            .and_then(|(_, args)| args.get(index))
            .unwrap_or(&Value::None)
    }
}

/// Where an entity stands in the file.
struct Place {
    id: u64,
    /// The first byte after the `=`.
    start: usize,
    /// The `;`.
    end: usize,
}

/// A STEP file, indexed.
pub struct Part21 {
    bytes: Vec<u8>,
    places: Vec<Place>,
    by_id: HashMap<u64, usize>,
}

impl Part21 {
    /// Notes where every entity of the file stands.
    ///
    /// # Errors
    /// Not a STEP file, or one without entities.
    pub fn new(bytes: Vec<u8>) -> Result<Self, StepError> {
        let start = bytes.iter().position(|b| !b.is_ascii_whitespace());
        let head = &bytes[start.unwrap_or(0)..];
        if !head.starts_with(b"ISO-10303-21") {
            return Err(StepError(Message::new(report::geometry::STEP_NOT_STEP)));
        }
        let mut places = Vec::new();
        let mut at = 0;
        let mut statement = 0;
        // The number and the place after the `=` of the entity being passed.
        let mut entity: Option<(u64, usize)> = None;
        while at < bytes.len() {
            match bytes[at] {
                b'\'' => at = after_text(&bytes, at),
                b'/' if bytes.get(at + 1) == Some(&b'*') => at = after_comment(&bytes, at),
                b'=' if entity.is_none() => {
                    let written = String::from_utf8_lossy(&bytes[statement..at]);
                    let id = written.rsplit('#').next().map(str::trim);
                    if let Some(id) = id.and_then(|id| id.parse().ok())
                        && written.contains('#')
                    {
                        entity = Some((id, at + 1));
                    }
                    at += 1;
                }
                b';' => {
                    if let Some((id, start)) = entity.take() {
                        places.push(Place { id, start, end: at });
                    }
                    at += 1;
                    statement = at;
                }
                _ => at += 1,
            }
        }
        if places.is_empty() {
            return Err(StepError(Message::new(report::geometry::STEP_EMPTY)));
        }
        let by_id = (places.iter().enumerate())
            .map(|(index, place)| (place.id, index))
            .collect();
        Ok(Self {
            bytes,
            places,
            by_id,
        })
    }

    /// Entity `id`; an empty one if there is none or it cannot be read.
    pub fn entity(&self, id: u64) -> Entity {
        let Some(place) = self.by_id.get(&id).map(|index| &self.places[*index]) else {
            return Entity::default();
        };
        Reader {
            bytes: &self.bytes[place.start..place.end],
            at: 0,
        }
        .entity()
    }

    /// The numbers of the entities with a part called `name`, in the file's order.
    pub fn all(&self, name: &str) -> Vec<u64> {
        (self.places.iter())
            .filter(|place| self.has_part(place, name))
            .map(|place| place.id)
            .collect()
    }

    /// True if the entity at `place` has a part called `name`.
    fn has_part(&self, place: &Place, name: &str) -> bool {
        let text = self.bytes[place.start..place.end].trim_ascii_start();
        if text.first() == Some(&b'(') {
            // Several names: worth a look inside only if the name is written there.
            let is_there = (text.windows(name.len())).any(|part| part == name.as_bytes());
            return is_there && self.entity(place.id).part(name).is_some();
        }
        text.starts_with(name.as_bytes())
            && !(text.get(name.len())).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    }
}

/// The place after the text that starts at `at`; a doubled quote belongs to it.
fn after_text(bytes: &[u8], at: usize) -> usize {
    let mut at = at + 1;
    while at < bytes.len() {
        if bytes[at] == b'\'' {
            if bytes.get(at + 1) != Some(&b'\'') {
                return at + 1;
            }
            at += 1;
        }
        at += 1;
    }
    at
}

/// The place after the comment that starts at `at`.
fn after_comment(bytes: &[u8], at: usize) -> usize {
    (bytes[at + 2..].windows(2))
        .position(|pair| pair == b"*/")
        .map_or(bytes.len(), |n| at + 2 + n + 2)
}

/// Takes one entity apart.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    /// The next byte that is neither space nor comment, without passing it.
    fn peek(&mut self) -> Option<u8> {
        loop {
            let byte = *self.bytes.get(self.at)?;
            if byte.is_ascii_whitespace() {
                self.at += 1;
            } else if byte == b'/' && self.bytes.get(self.at + 1) == Some(&b'*') {
                self.at = after_comment(self.bytes, self.at);
            } else {
                return Some(byte);
            }
        }
    }

    /// The entity.
    fn entity(&mut self) -> Entity {
        let mut parts = Vec::new();
        let has_several = self.peek() == Some(b'(');
        if has_several {
            self.at += 1;
        }
        while self.peek().is_some_and(|b| b.is_ascii_alphabetic()) {
            let name = self.word();
            let args = self.arguments();
            parts.push((name, args));
            if !has_several {
                break;
            }
        }
        Entity { parts }
    }

    /// A name: letters, digits and `_`.
    fn word(&mut self) -> String {
        let start = self.at;
        while (self.bytes.get(self.at)).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.at]).to_ascii_uppercase()
    }

    /// `( value , value … )`.
    fn arguments(&mut self) -> Vec<Value> {
        let mut values = Vec::new();
        if self.peek() != Some(b'(') {
            return values;
        }
        self.at += 1;
        loop {
            match self.peek() {
                None => return values,
                Some(b')') => {
                    self.at += 1;
                    return values;
                }
                Some(b',') => self.at += 1,
                Some(_) => values.push(self.value()),
            }
        }
    }

    /// One value; something unknown is passed over as [`Value::None`].
    fn value(&mut self) -> Value {
        let Some(byte) = self.peek() else {
            return Value::None;
        };
        match byte {
            b'#' => {
                self.at += 1;
                let written = self.while_in(|b| b.is_ascii_digit());
                written.parse().map_or(Value::None, Value::Ref)
            }
            b'\'' => {
                let start = self.at + 1;
                self.at = after_text(self.bytes, self.at);
                let end = self.at.saturating_sub(1).max(start);
                Value::Text(decoded(&self.bytes[start..end]))
            }
            b'.' if !(self.bytes.get(self.at + 1)).is_some_and(u8::is_ascii_digit) => {
                self.at += 1;
                let word = self.word();
                self.at += usize::from(self.bytes.get(self.at) == Some(&b'.'));
                Value::Enum(word)
            }
            b'(' => Value::List(self.arguments()),
            b'"' => {
                self.at += 1;
                self.while_in(|b| b != b'"');
                self.at += 1;
                Value::None
            }
            b if b.is_ascii_alphabetic() => {
                let name = self.word();
                Value::Typed(name, self.arguments())
            }
            b if b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.') => {
                let written = self.while_in(|b| {
                    b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'E' | b'e')
                });
                written.parse().map_or(Value::None, Value::Number)
            }
            _ => {
                self.at += 1;
                Value::None
            }
        }
    }

    /// The bytes from here on that `belongs` takes.
    fn while_in(&mut self, belongs: impl Fn(u8) -> bool) -> String {
        let start = self.at;
        while self.bytes.get(self.at).is_some_and(|b| belongs(*b)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned()
    }
}

/// A text as it is meant: doubled quotes, and letters written as `\X2\00E4\X0\`, `\X\E4` or
/// `\S\d`.
fn decoded(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes).replace("''", "'");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(coded) = rest.strip_prefix("\\X2\\") {
            let end = coded.find("\\X0\\").unwrap_or(coded.len());
            let units: Vec<u16> = (coded.as_bytes()[..end].chunks(4))
                .filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
                .collect();
            out.push_str(&String::from_utf16_lossy(&units));
            rest = coded.get(end + 4..).unwrap_or("");
        } else if let Some(coded) = rest.strip_prefix("\\X\\") {
            let code = coded.get(..2).and_then(|c| u8::from_str_radix(c, 16).ok());
            out.extend(code.map(char::from));
            rest = coded.get(2..).unwrap_or("");
        } else if let Some(coded) = rest.strip_prefix("\\S\\") {
            let letter = coded.chars().next();
            out.extend(letter.and_then(|c| char::from_u32(u32::from(c) + 128)));
            rest = &coded[letter.map_or(0, char::len_utf8)..];
        } else {
            out.push('\\');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(data: &str) -> Part21 {
        Part21::new(
            format!("ISO-10303-21;\nHEADER;FILE_NAME('a;b=#1');ENDSEC;DATA;{data}ENDSEC;")
                .into_bytes(),
        )
        .expect("a file")
    }

    #[test]
    fn entities_are_found_and_taken_apart() {
        let file = file(
            "#1=POINT('it''s; one',(1.,-2.5E-1,3),$,*,.T.);/* #9=NO(); */\n\
             #2 = ( A() LENGTH_UNIT() B(#1,LENGTH_MEASURE(25.4)) );#3=POINTS('');",
        );
        let point = file.entity(1);
        assert_eq!(point.name(), "POINT");
        assert_eq!(point.arg(0), &Value::Text("it's; one".into()));
        let numbers: Vec<_> = point.arg(1).list().iter().map(Value::number).collect();
        assert_eq!(numbers, [Some(1.0), Some(-0.25), Some(3.0)]);
        assert_eq!(point.arg(2), &Value::None);
        assert!(point.arg(4).is_true());
        assert_eq!(file.all("POINT"), [1], "not POINTS");
        assert_eq!(file.all("LENGTH_UNIT"), [2]);
        let b = file.entity(2);
        assert_eq!(b.part("B").unwrap()[1].number(), Some(25.4));
        assert_eq!(file.entity(9), Entity::default(), "in a comment");
    }

    #[test]
    fn letters_beyond_ascii_are_decoded() {
        assert_eq!(decoded(b"D\\X2\\00FC\\X0\\se"), "Düse");
        assert_eq!(decoded(b"D\\X\\FCse"), "Düse");
        assert_eq!(decoded(b"a\\b"), "a\\b");
    }

    #[test]
    fn other_files_are_refused() {
        assert!(Part21::new(b"solid x".to_vec()).is_err());
        assert!(Part21::new(b"ISO-10303-21;DATA;ENDSEC;".to_vec()).is_err());
    }
}
