//! Number fields that take a number, a variable or an expression.
//!
//! Every field of the program that holds a number reads its text with [`read`], in this
//! order: a number; the variables of the model and expressions of them; anything else is
//! refused with an error, and the field goes back to the value it had. [`NumberField`] is the
//! draggable field of the dialogs, [`number_text_field`] a plain one whose text a dialog
//! keeps, and [`typed_text`] the bare text field the others in the panels build on.
//!
//! The fields read the variables from the egui context, where the app puts them every frame
//! ([`provide`]), and leave their errors there for the app to show ([`take_refusals`]).
//! Variables are in the dictionary's unit, so a length calculated from them is converted to
//! the unit the field shows; an expression without a variable is in the field's own unit,
//! like a plain number.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use foam_dict::expressions::{Number, Values, evaluate, from_calc, names_in};
use text_src::numbers::{field_text, parse_field, significant};
use text_src::{Message, ReportId, help, report};

use crate::ui::help::HelpHover;

/// Significant digits of a calculated number put into a text field.
const CALCULATED_DIGITS: usize = 12;

/// What the fields need to know to read an expression.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldVariables {
    /// The value of every variable, in dictionary units.
    pub values: Values,
    /// Metres per unit of the dictionary, which the variables are in.
    pub metres_per_dictionary_unit: f64,
    /// Metres per unit lengths are shown in.
    pub metres_per_shown_unit: f64,
}

impl Default for FieldVariables {
    fn default() -> Self {
        Self {
            values: Values::new(),
            metres_per_dictionary_unit: 1.0,
            metres_per_shown_unit: 1.0,
        }
    }
}

/// What a field's number is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldUnit {
    /// A count, a ratio, an angle in degrees: variables are taken as they are.
    #[default]
    Plain,
    /// A length in the unit shown: variables are converted from the dictionary's unit.
    Length,
}

/// What was typed into a number field, worked out.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldInput {
    /// A number, or an expression without variables.
    Number(f64),
    /// An expression of variables.
    Expression {
        /// The expression, without `$`.
        text: String,
        /// What it gives, in the field's unit.
        value: f64,
    },
}

impl FieldInput {
    /// The number, in the field's unit.
    pub fn value(&self) -> f64 {
        match self {
            FieldInput::Number(value) | FieldInput::Expression { value, .. } => *value,
        }
    }

    /// The expression, if it uses variables.
    pub fn expression(&self) -> Option<&str> {
        match self {
            FieldInput::Number(_) => None,
            FieldInput::Expression { text, .. } => Some(text),
        }
    }
}

/// Reads what was typed into a number field: a number, a variable or an expression. Variables
/// may be typed with or without `$`.
///
/// # Errors
/// The refusal to show: the text and why it is neither.
pub fn read(
    variables: &FieldVariables,
    text: &str,
    unit: FieldUnit,
) -> Result<FieldInput, Message<ReportId>> {
    if let Some(number) = parse_field(text) {
        return Ok(FieldInput::Number(number));
    }
    let expression = from_calc(text, &variables.values)
        .unwrap_or_else(|| text.to_string())
        .trim()
        .to_string();
    let value = evaluate(&expression, &variables.values)
        .map(Number::value)
        .and_then(|value| {
            if value.is_finite() {
                Ok(value)
            } else {
                Err(Message::new(report::expressions::NOT_FINITE))
            }
        })
        .map_err(|reason| refusal(text, &reason.resolve()))?;
    if names_in(&expression).is_empty() {
        return Ok(FieldInput::Number(value));
    }
    let value = match unit {
        FieldUnit::Plain => value,
        FieldUnit::Length => {
            value * variables.metres_per_dictionary_unit / variables.metres_per_shown_unit
        }
    };
    Ok(FieldInput::Expression {
        text: expression,
        value,
    })
}

/// The error for `text` that a field does not take, with the reason.
pub fn refusal(text: &str, reason: &str) -> Message<ReportId> {
    Message::new(report::tools::INPUT_REFUSED)
        .with("text", text.trim())
        .with("reason", reason)
}

/// Where the context keeps the variables.
fn variables_id() -> egui::Id {
    egui::Id::new("number_field_variables")
}

/// Where the context keeps the errors not shown yet.
fn refusals_id() -> egui::Id {
    egui::Id::new("number_field_refusals")
}

/// Where the context keeps whether `Esc` was pressed.
fn escape_id() -> egui::Id {
    egui::Id::new("number_field_escape")
}

/// Hands the fields the variables of this frame. Before the app takes the key presses for
/// its shortcuts, `Esc` among them, so the fields can still tell that it left them.
pub fn provide(ctx: &egui::Context, variables: FieldVariables) {
    let is_escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    ctx.data_mut(|d| {
        d.insert_temp(variables_id(), variables);
        d.insert_temp(escape_id(), is_escape);
    });
}

/// True if `Esc` was pressed this frame: a field left with it drops what was typed.
pub fn is_escape_pressed(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(escape_id())).unwrap_or(false)
}

/// The variables handed over last.
pub fn variables_of(ctx: &egui::Context) -> FieldVariables {
    ctx.data(|d| d.get_temp(variables_id())).unwrap_or_default()
}

/// Leaves an error for the app to show.
pub fn refuse(ctx: &egui::Context, message: Message<ReportId>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<Message<ReportId>>>(refusals_id())
            .push(message);
    });
    ctx.request_repaint();
}

/// The errors left since the last call.
pub fn take_refusals(ctx: &egui::Context) -> Vec<Message<ReportId>> {
    ctx.data_mut(|d| d.remove_temp(refusals_id()))
        .unwrap_or_default()
}

/// The id of the [`typed_text`] field `key` in `ui`.
pub fn typed_text_id(ui: &egui::Ui, key: &str) -> egui::Id {
    ui.make_persistent_id(("typed_text", key))
}

/// A text field that shows `shown` and keeps what is typed until it is left: returns the text
/// once the field is left (Enter, Tab, a click elsewhere) with another text; `Esc` drops it.
/// `key` tells the fields of one `ui` apart. Text of an expression (`is_expression`) is shown
/// in the accent colour, so it stands out from a number.
pub fn typed_text(
    ui: &mut egui::Ui,
    key: &str,
    shown: &str,
    width: f32,
    is_expression: bool,
    hint: &str,
) -> (egui::Response, Option<String>) {
    let id = typed_text_id(ui, key);
    let kept: Option<String> = ui.data_mut(|d| d.remove_temp(id));
    let mut text = kept.unwrap_or_else(|| shown.to_string());
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(id)
        .hint_text(hint)
        .desired_width(width);
    if is_expression {
        field = field.text_color(ui.visuals().hyperlink_color);
    }
    let response = ui.add(field);
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return (response, None);
    }
    let is_left = response.lost_focus() && !is_escape_pressed(ui.ctx());
    let typed = (is_left && text.trim() != shown).then(|| text.trim().to_string());
    (response, typed)
}

/// A [`typed_text`] field for a number: shows `linked`, the expression that gives the value,
/// if there is one, else `value`. Returns what was typed once the field is left, if it
/// differs; text that is not a number, a variable or an expression is refused.
pub fn typed_number(
    ui: &mut egui::Ui,
    key: &str,
    value: f64,
    linked: Option<&str>,
    width: f32,
    unit: FieldUnit,
) -> Option<FieldInput> {
    number_field(ui, key, value, linked, width, unit).1
}

/// [`typed_number`] or [`confirmed_number`].
pub type TypedField =
    fn(&mut egui::Ui, &str, f64, Option<&str>, f32, FieldUnit) -> Option<FieldInput>;

/// As [`typed_number`], but `Enter` in the field also returns the number it shows already: it
/// is meant to be just that.
pub fn confirmed_number(
    ui: &mut egui::Ui,
    key: &str,
    value: f64,
    linked: Option<&str>,
    width: f32,
    unit: FieldUnit,
) -> Option<FieldInput> {
    let (field, typed) = number_field(ui, key, value, linked, width, unit);
    let is_confirmed =
        linked.is_none() && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    typed.or_else(|| is_confirmed.then_some(FieldInput::Number(value)))
}

/// The field of [`typed_number`], and what was typed.
fn number_field(
    ui: &mut egui::Ui,
    key: &str,
    value: f64,
    linked: Option<&str>,
    width: f32,
    unit: FieldUnit,
) -> (egui::Response, Option<FieldInput>) {
    let shown = linked.map_or_else(|| field_text(value), str::to_string);
    let (response, typed) = typed_text(ui, key, &shown, width, linked.is_some(), "");
    let response = if linked.is_some() {
        response.help(help::variables::BOUND_FIELD)
    } else {
        response
    };
    let Some(typed) = typed.filter(|text| !text.is_empty()) else {
        return (response, None);
    };
    let input = match read(&variables_of(ui.ctx()), &typed, unit) {
        Ok(FieldInput::Number(number))
            if linked.is_none() && (number - value).abs() <= 1e-12 * value.abs().max(1e-12) =>
        {
            None
        }
        Ok(input) => Some(input),
        Err(problem) => {
            refuse(ui.ctx(), problem);
            None
        }
    };
    (response, input)
}

/// A text field whose number a dialog keeps as text in `text`: once it is left, an expression
/// is replaced by the number it gives, and text that cannot be read by what the field held
/// before (as `Esc` does).
pub fn number_text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    unit: FieldUnit,
) -> egui::Response {
    let before = text.clone();
    let mut response = ui.add(egui::TextEdit::singleline(text).desired_width(width));
    let id = response.id.with("before");
    if response.gained_focus() {
        ui.data_mut(|d| d.insert_temp(id, before));
    }
    if !response.lost_focus() {
        return response;
    }
    let Some(before) = ui.data_mut(|d| d.remove_temp::<String>(id)) else {
        return response;
    };
    if *text == before {
        return response;
    }
    if text.trim().is_empty() || is_escape_pressed(ui.ctx()) {
        *text = before;
    } else if parse_field(text).is_none() {
        match read(&variables_of(ui.ctx()), text, unit) {
            Ok(input) => *text = significant(input.value(), CALCULATED_DIGITS),
            Err(problem) => {
                refuse(ui.ctx(), problem);
                *text = before;
            }
        }
    }
    response.mark_changed();
    response
}

/// A [`NumberField`] being typed into.
#[derive(Clone, Debug, Default)]
struct Typing {
    /// The text so far.
    text: String,
    /// The text the field opened with.
    opening_text: String,
    /// The value it opened with, which a refusal and `Esc` bring back.
    opening_value: f64,
    /// The expression it opened with.
    opening_link: Option<String>,
}

/// A number field to drag or to type into: takes a number, a variable or an expression.
///
/// While typing, the value follows as long as the text can be read and is the previous one
/// while it cannot; leaving the field with such a text is refused with an error. With a
/// [`link`](Self::link) the field keeps an expression of variables, else it calculates it
/// once.
pub struct NumberField<'a, N: Numeric> {
    value: &'a mut N,
    link: Option<&'a mut Option<String>>,
    range: RangeInclusive<f64>,
    speed: Option<f64>,
    max_decimals: Option<usize>,
    suffix: String,
    unit: FieldUnit,
}

impl<'a, N: Numeric> NumberField<'a, N> {
    /// A field for `value`.
    pub fn new(value: &'a mut N) -> Self {
        Self {
            value,
            link: None,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            speed: None,
            max_decimals: None,
            suffix: String::new(),
            unit: FieldUnit::Plain,
        }
    }

    /// Keeps an expression of variables in `link`; a number typed or dragged empties it.
    pub fn link(mut self, link: &'a mut Option<String>) -> Self {
        self.link = Some(link);
        self
    }

    /// The smallest and largest value.
    pub fn range<R: Numeric>(mut self, range: RangeInclusive<R>) -> Self {
        self.range = range.start().to_f64()..=range.end().to_f64();
        self
    }

    /// The change per point dragged.
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = Some(speed.into());
        self
    }

    /// The most decimals shown.
    pub fn max_decimals(mut self, max_decimals: usize) -> Self {
        self.max_decimals = Some(max_decimals);
        self
    }

    /// What stands behind the number.
    pub fn suffix(mut self, suffix: impl ToString) -> Self {
        self.suffix = suffix.to_string();
        self
    }

    /// Marks the value as a length in the unit shown.
    pub fn length(mut self) -> Self {
        self.unit = FieldUnit::Length;
        self
    }

    /// Sets the value, within the range and whole where it is a whole number.
    fn set(&mut self, value: f64) {
        let value = if N::INTEGRAL { value.round() } else { value };
        *self.value = N::from_f64(value.clamp(*self.range.start(), *self.range.end()));
    }

    /// Sets the value and link `typing` stands for, the previous ones if its text cannot be
    /// read: then the refusal comes back.
    fn follow(&mut self, ctx: &egui::Context, typing: &Typing) -> Option<Message<ReportId>> {
        let is_unchanged = typing.text.trim() == typing.opening_text;
        let input = (!is_unchanged && !typing.text.trim().is_empty())
            .then(|| read(&variables_of(ctx), &typing.text, self.unit));
        if let Some(Ok(input)) = &input {
            self.set(input.value());
            if let Some(link) = &mut self.link {
                **link = input.expression().map(str::to_string);
            }
            return None;
        }
        self.restore(typing);
        input.and_then(Result::err)
    }

    /// Brings back what the field opened with.
    fn restore(&mut self, typing: &Typing) {
        *self.value = N::from_f64(typing.opening_value);
        if let Some(link) = &mut self.link {
            (**link).clone_from(&typing.opening_link);
        }
    }

    /// The field while it is typed into.
    fn typing_ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> egui::Response {
        let typing_id = id.with("typing");
        let kept: Option<Typing> = ui.data_mut(|d| d.remove_temp(typing_id));
        let is_new = kept.is_none();
        let mut typing = kept.unwrap_or_else(|| {
            let value = self.value.to_f64();
            let link = self.link.as_ref().and_then(|link| (**link).clone());
            let text = link.clone().unwrap_or_else(|| field_text(value));
            Typing {
                text: text.clone(),
                opening_text: text,
                opening_value: value,
                opening_link: link,
            }
        });
        let steps = ui.input_mut(|i| {
            i.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) as f64
                - i.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) as f64
        });
        let mut is_stepped = false;
        if steps != 0.0
            && let Some(number) = parse_field(&typing.text)
        {
            let step = if N::INTEGRAL {
                1.0
            } else {
                self.speed.unwrap_or(1.0)
            };
            let to = (number + steps * step).clamp(*self.range.start(), *self.range.end());
            typing.text = field_text(to);
            is_stepped = true;
        }
        let spacing = ui.spacing();
        let (padding, size) = (spacing.button_padding, spacing.interact_size);
        let font = ui.style().drag_value_text_style.clone();
        if is_new {
            let mut state = egui::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::default(),
                    egui::text::CCursor::new(typing.text.chars().count()),
                )));
            state.store(ui.ctx(), id);
        }
        let mut response = ui.add(
            egui::TextEdit::singleline(&mut typing.text)
                .clip_text(false)
                .horizontal_align(ui.layout().horizontal_align())
                .vertical_align(ui.layout().vertical_align())
                .margin(padding)
                .min_size(size)
                .id(id)
                .desired_width(size.x - 2.0 * padding.x)
                .font(font),
        );
        if response.changed() || is_stepped {
            self.follow(ui.ctx(), &typing);
            response.mark_changed();
        }
        if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(typing_id, typing));
        } else {
            self.leave(ui, &typing);
            response.mark_changed();
        }
        response
    }

    /// The field was left with `typing`: takes it or refuses it; `Esc` drops it.
    fn leave(&mut self, ui: &egui::Ui, typing: &Typing) {
        if is_escape_pressed(ui.ctx()) {
            self.restore(typing);
        } else if let Some(problem) = self.follow(ui.ctx(), typing) {
            refuse(ui.ctx(), problem);
        }
    }
}

impl<N: Numeric> egui::Widget for NumberField<'_, N> {
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        let id = ui.next_auto_id();
        let is_enabled = ui.is_enabled();
        if is_enabled && ui.memory(|m| m.has_focus(id)) {
            return self.typing_ui(ui, id);
        }
        // Focus that went elsewhere before this field was drawn (Esc, a field above it).
        let left: Option<Typing> = ui.data_mut(|d| d.remove_temp(id.with("typing")));
        let expression = self.link.as_ref().and_then(|link| (**link).clone());
        let mut field = egui::DragValue::new(&mut *self.value)
            .range(self.range.clone())
            .suffix(&self.suffix);
        if let Some(speed) = self.speed {
            field = field.speed(speed);
        }
        if let Some(max_decimals) = self.max_decimals {
            field = field.max_decimals(max_decimals);
        }
        let standing_colour = ui.visuals().override_text_color;
        if let Some(expression) = &expression {
            let expression = expression.clone();
            field = field
                .custom_formatter(move |value, _| format!("{expression} = {}", field_text(value)));
            ui.visuals_mut().override_text_color = Some(ui.visuals().hyperlink_color);
        }
        let mut response = ui.add(field);
        ui.visuals_mut().override_text_color = standing_colour;
        if expression.is_some() {
            if response.changed()
                && let Some(link) = &mut self.link
            {
                // Dragged to another value: no longer the expression's.
                **link = None;
            }
            response = response.help(help::variables::BOUND_FIELD);
        }
        if let Some(typing) = left.filter(|_| response.lost_focus()) {
            self.leave(ui, &typing);
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> FieldVariables {
        FieldVariables {
            values: Values::from([
                ("L".to_string(), Number::Decimal(20.0)),
                ("n".to_string(), Number::Whole(3)),
            ]),
            metres_per_dictionary_unit: 1e-3,
            metres_per_shown_unit: 1e-2,
        }
    }

    #[test]
    fn numbers_variables_and_expressions_are_read_and_the_rest_is_refused() {
        let read = |text: &str, unit| read(&variables(), text, unit);
        assert_eq!(
            read(" 2,5 ", FieldUnit::Length),
            Ok(FieldInput::Number(2.5))
        );
        // 20 mm in a field in cm.
        for text in ["L", "$L", " $L "] {
            let input = read(text, FieldUnit::Length).unwrap();
            assert_eq!(input.expression(), Some("L"), "{text}");
            assert!((input.value() - 2.0).abs() < 1e-12, "{text}");
        }
        assert_eq!(read("n*4", FieldUnit::Plain).unwrap().value(), 12.0);
        // Without a variable it is the number, in the field's own unit.
        assert_eq!(
            read("10/4.0", FieldUnit::Length),
            Ok(FieldInput::Number(2.5))
        );
        // As in the dictionary: two whole numbers give a whole one.
        assert_eq!(read("10/4", FieldUnit::Length), Ok(FieldInput::Number(2.0)));
        assert_eq!(read("$n / 2", FieldUnit::Plain).unwrap().value(), 1.0);
        for wrong in ["Q", "2*Q", "2*", "$pi", "abc def", "1/0", "(L"] {
            assert!(read(wrong, FieldUnit::Plain).is_err(), "{wrong}");
        }
    }
}
