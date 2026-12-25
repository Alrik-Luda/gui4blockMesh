//! Variables in the dictionary: written at the top, used through `$name` and `#calc`.
//!
//! The model's variables are written first, in dependency order: `L 0.29;` for a number,
//! `H #calc "2*$L";` for an expression. A point coordinate or cell count given by an
//! expression is written as `$L` (or `#neg $L`) when the expression is one variable, else as
//! `$gui4bm_…`, an entry of its own after the variables holding its `#calc` (as OpenFOAM's
//! own tutorials keep expressions in entries and use only `$name` in the lists).
//!
//! Dimensions given by an expression are compiled into the points they drive, since
//! blockMesh only knows points: the follower's coordinates become expressions of the
//! reference's (a distance along an axis exactly; a distance in space along the direction
//! the points have now; an angle with the edge's length and plane as they are now), so a
//! chain of dimensions nests, and editing a variable in the file moves the points those
//! dimensions drive. Expressions are written as typed: they mean the same in the GUI, where
//! a number without a decimal point is a whole number too ([`foam_dict::expressions`]).
//! Points that follow through other relations are written as numbers.
//!
//! Reading takes the variables back from the entries `$` refers to, and the expressions of
//! coordinates and counts written as `$name`, `#neg $name`, `#calc "…"` or `$gui4bm_v…`
//! entries; the `$gui4bm_d…` entries of compiled dimensions are not read back as bindings
//! (the dimensions come back from their comments).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use foam_dict::expressions::{
    Values, dependency_order, evaluate, from_calc, is_constant, names_in, to_calc,
};
use foam_dict::{Dict, Entry, Value};
use glam::DVec3;
use mesh_model::{BlockId, BlockMeshModel, Bound, RelationKind, Variable, VertexId};

use super::ExportPlan;
use super::format::number;

/// The start of every entry the export makes for an expression.
pub(crate) const GENERATED_PREFIX: &str = "gui4bm_";
/// The start of the entries of compiled dimensions (not read back as bindings).
const DERIVED_PREFIX: &str = "gui4bm_d_";
/// The comment before the variables, naming them, so a variable nothing uses yet is read
/// back as one: `// gui4blockMesh variables: L W`.
const VARIABLES_COMMENT: &str = "// gui4blockMesh variables:";
/// The axis names in generated entries.
const AXES: [&str; 3] = ["x", "y", "z"];

/// What the dictionary writes for the variables: the entries at the top, and the token
/// that stands for each coordinate or count given by an expression.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WrittenExpressions {
    /// The variables and generated entries, as dictionary text.
    pub(crate) header: String,
    /// The token for a point's coordinate, by point and axis.
    pub(crate) coordinates: BTreeMap<(VertexId, usize), String>,
    /// The token for a block's cell count, by block and direction.
    pub(crate) cells: BTreeMap<(BlockId, usize), String>,
}

/// The start of a cell count's `#calc` text: OpenFOAM takes a calculated count only as a
/// `label`, so an expression that gives a decimal is rounded to one.
const COUNT_CALL: &str = "label(round(";

/// The token for a coordinate given by `expression`: `$name` for one variable (or
/// `#neg $name` for its negative), else `$entry` and the entry `entry #calc "…";` added to
/// `generated`.
fn token_for(
    expression: &str,
    entry: String,
    values: &Values,
    generated: &mut Vec<(String, String)>,
) -> String {
    let trimmed = expression.trim();
    let names = names_in(trimmed);
    if names.len() == 1 {
        if trimmed == names[0] {
            return format!("${}", names[0]);
        }
        if trimmed.strip_prefix('-').map(str::trim) == Some(names[0].as_str()) {
            return format!("#neg ${}", names[0]);
        }
    }
    generated.push((entry.clone(), to_calc(trimmed, values)));
    format!("${entry}")
}

/// The token for a cell count given by `expression`: as [`token_for`] if it gives a whole
/// number, else an entry of its own with the value rounded to a `label` ([`COUNT_CALL`]).
fn count_token(
    expression: &str,
    entry: String,
    values: &Values,
    generated: &mut Vec<(String, String)>,
) -> String {
    if evaluate(expression, values).is_ok_and(|v| v.is_whole()) {
        return token_for(expression, entry, values, generated);
    }
    let calc = to_calc(expression.trim(), values);
    generated.push((entry.clone(), format!("{COUNT_CALL}{calc}))")));
    format!("${entry}")
}

/// A factor as a decimal number, so that what it multiplies becomes one.
fn factor_text(value: f64) -> String {
    let text = number(value);
    if text.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        format!("{text}.0")
    } else {
        text
    }
}

/// A number in dictionary units, as an expression's text.
fn number_text(value: f64) -> String {
    let text = number(value);
    if value < 0.0 {
        format!("({text})")
    } else {
        text
    }
}

/// The expressions of the coordinates dimensions drive (dictionary units), by point and
/// axis: each follower's coordinates as expressions of its reference's.
fn compiled_dimensions(
    model: &BlockMeshModel,
    factor: f64,
    ratio: f64,
    bound: &BTreeMap<(VertexId, usize), String>,
) -> BTreeMap<(VertexId, usize), String> {
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position / factor);
    let mut derived: BTreeMap<(VertexId, usize), String> = BTreeMap::new();
    // A coordinate as an expression: given, compiled already, or its number.
    let coordinate = |derived: &BTreeMap<(VertexId, usize), String>, id: VertexId, axis: usize| {
        bound
            .get(&(id, axis))
            .or_else(|| derived.get(&(id, axis)))
            .cloned()
            .or_else(|| position(id).map(|p| number_text(p[axis])))
    };
    // A dimension drives only coordinates nothing else gives; a follower once.
    let is_free = |derived: &BTreeMap<(VertexId, usize), String>, id: VertexId, axis: usize| {
        !bound.contains_key(&(id, axis)) && !derived.contains_key(&(id, axis))
    };
    for relation in &model.settings().relations {
        let Some(value) = &relation.expression else {
            continue;
        };
        // A length in the dictionary's own units, scaled to the written ones; an angle as is.
        let is_length = relation.kind.value_unit() == mesh_model::ValueUnit::Length;
        let value = if (ratio - 1.0).abs() < 1e-12 || !is_length {
            format!("({value})")
        } else {
            format!("({value})*{}", factor_text(ratio))
        };
        match relation.kind {
            RelationKind::DistanceAlong(axis) => {
                let (Some(&a), Some(&b)) = (relation.points.first(), relation.points.get(1)) else {
                    continue;
                };
                let axis = axis.index();
                if let Some(start) = coordinate(&derived, a, axis)
                    && is_free(&derived, b, axis)
                {
                    derived.insert((b, axis), format!("{start} + {value}"));
                }
            }
            RelationKind::Distance => {
                let (Some(&a), Some(&b)) = (relation.points.first(), relation.points.get(1)) else {
                    continue;
                };
                let (Some(pa), Some(pb)) = (position(a), position(b)) else {
                    continue;
                };
                let Some(along) = (pb - pa).try_normalize() else {
                    continue;
                };
                for axis in 0..3 {
                    if !is_free(&derived, b, axis) {
                        continue;
                    }
                    let Some(start) = coordinate(&derived, a, axis) else {
                        continue;
                    };
                    let text = if along[axis].abs() < 1e-15 {
                        start
                    } else {
                        format!("{start} + {value}*{}", number_text(along[axis]))
                    };
                    derived.insert((b, axis), text);
                }
            }
            RelationKind::Angle => {
                let (Some(one), Some(other)) = (
                    relation.edges.first().and_then(|id| model.line(*id)),
                    relation.edges.get(1).and_then(|id| model.line(*id)),
                ) else {
                    continue;
                };
                let Some(corner) = [one.start, one.end]
                    .into_iter()
                    .find(|p| *p == other.start || *p == other.end)
                else {
                    continue;
                };
                let far = |line: &mesh_model::Line| {
                    if line.start == corner {
                        line.end
                    } else {
                        line.start
                    }
                };
                let (Some(c), Some(a), Some(p)) =
                    (position(corner), position(far(one)), position(far(other)))
                else {
                    continue;
                };
                let follower = far(other);
                let (Some(u), radius) = ((a - c).try_normalize(), (p - c).length()) else {
                    continue;
                };
                let across = p - c - u * (p - c).dot(u);
                let w = across
                    .try_normalize()
                    .unwrap_or_else(|| u.any_orthonormal_vector());
                let angle = format!("{value}*constant::mathematical::pi/180");
                for axis in 0..3 {
                    if !is_free(&derived, follower, axis) {
                        continue;
                    }
                    let Some(start) = coordinate(&derived, corner, axis) else {
                        continue;
                    };
                    derived.insert(
                        (follower, axis),
                        format!(
                            "{start} + {}*(cos({angle})*{} + sin({angle})*{})",
                            number(radius),
                            number_text(u[axis]),
                            number_text(w[axis])
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    derived
}

/// What to write for the variables of `model`: `None` when it has none.
pub(crate) fn written_expressions(
    model: &BlockMeshModel,
    plan: &ExportPlan,
) -> Option<WrittenExpressions> {
    let settings = model.settings();
    if settings.variables.is_empty() {
        return None;
    }
    let pairs: Vec<(String, String)> = settings
        .variables
        .iter()
        .map(|v| (v.name.clone(), v.expression.clone()))
        .collect();
    let values = foam_dict::expressions::evaluate_variables(&pairs).unwrap_or_default();
    let order = dependency_order(&pairs).unwrap_or_else(|_| (0..pairs.len()).collect());
    let mut written = WrittenExpressions::default();
    let mut header = String::new();
    let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
    if !plan.leaves_comments_out {
        let _ = writeln!(header, "{VARIABLES_COMMENT} {}", names.join(" "));
    }
    for index in order {
        let (name, expression) = &pairs[index];
        let expression = expression.trim();
        if names_in(expression).is_empty() && expression.parse::<f64>().is_ok() {
            let _ = writeln!(header, "{name} {expression};");
        } else {
            let _ = writeln!(header, "{name} #calc \"{}\";", to_calc(expression, &values));
        }
    }
    let mut generated: Vec<(String, String)> = Vec::new();
    // Expressions are in the dictionary's own units; an export in another unit scales each
    // use of them, so the file stays true.
    let ratio = super::metres_per_dictionary_unit(&settings.scaling) / plan.factor;
    let in_written_units = |expression: &str| {
        if (ratio - 1.0).abs() < 1e-12 {
            expression.to_string()
        } else {
            format!("({expression})*{}", factor_text(ratio))
        }
    };
    let written_points: BTreeSet<VertexId> = plan.vertex_order.iter().copied().collect();
    let mut bound: BTreeMap<(VertexId, usize), String> = BTreeMap::new();
    for (point, bounds) in &settings.point_expressions {
        if !written_points.contains(point) {
            continue;
        }
        for (axis, bound_here) in bounds.iter().enumerate() {
            if let Some(Bound { expression, .. }) = bound_here {
                let expression = in_written_units(expression);
                bound.insert((*point, axis), expression.clone());
                let entry = format!("{GENERATED_PREFIX}v{}_{}", plan.label(*point), AXES[axis]);
                let token = token_for(&expression, entry, &values, &mut generated);
                written.coordinates.insert((*point, axis), token);
            }
        }
    }
    for ((point, axis), expression) in compiled_dimensions(model, plan.factor, ratio, &bound) {
        if !written_points.contains(&point) {
            continue;
        }
        let entry = format!("{DERIVED_PREFIX}{}_{}", plan.label(point), AXES[axis]);
        let token = token_for(&expression, entry, &values, &mut generated);
        written.coordinates.insert((point, axis), token);
    }
    for (index, block) in plan.blocks.iter().enumerate() {
        let Some(bounds) = settings.cell_expressions.get(&block.id) else {
            continue;
        };
        for (direction, bound_here) in bounds.iter().enumerate() {
            if let Some(Bound { expression, .. }) = bound_here {
                let entry = format!("{GENERATED_PREFIX}b{index}_x{}", direction + 1);
                let token = count_token(expression, entry, &values, &mut generated);
                written.cells.insert((block.id, direction), token);
            }
        }
    }
    for (entry, calc) in generated {
        let _ = writeln!(header, "{entry} #calc \"{calc}\";");
    }
    header.push('\n');
    written.header = header;
    Some(written)
}

/// The point text `(x y z)` of `position` (metres) with the tokens of `point`'s coordinates
/// given by expressions.
pub(crate) fn point_text(
    position: DVec3,
    factor: f64,
    point: VertexId,
    written: Option<&WrittenExpressions>,
) -> String {
    let parts: Vec<String> = (0..3)
        .map(|axis| {
            written
                .and_then(|w| w.coordinates.get(&(point, axis)))
                .cloned()
                .unwrap_or_else(|| number(position[axis] / factor))
        })
        .collect();
    format!("({})", parts.join(" "))
}

/// What the variables of a read dictionary gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ReadExpressions {
    /// The variables, in file order.
    pub(crate) variables: Vec<Variable>,
    /// The expressions of point coordinates, by point index in file order and axis.
    pub(crate) points: BTreeMap<(usize, usize), String>,
    /// The expressions of cell counts, by block index in file order and direction.
    pub(crate) cells: BTreeMap<(usize, usize), String>,
}

/// An expression from the raw values of one entry or list item, if it is not a plain
/// number: `$name`, `#neg $name`, `#calc "…"`, or a generated entry's expression. Scoped
/// names (`$domain/xMax`, `$:a.b`) are not expressions the GUI keeps. `known` are the values
/// of the variables.
fn expression_of(
    values: &[Value],
    generated: &BTreeMap<String, String>,
    known: &Values,
) -> Option<String> {
    let plain_name = |word: &str| {
        let name = word.strip_prefix('$')?;
        let is_plain = name.chars().all(|c| c.is_alphanumeric() || c == '_');
        (is_plain && !is_constant(name)).then(|| name.to_string())
    };
    match values {
        [Value::Word(word)] => {
            let name = plain_name(word)?;
            if name.starts_with(DERIVED_PREFIX) {
                return None;
            }
            Some(generated.get(&name).cloned().unwrap_or(name))
        }
        [Value::Word(neg), Value::Word(word)] if neg == "#neg" => {
            Some(format!("-{}", plain_name(word)?))
        }
        [Value::Word(calc), Value::Str(text)] if calc == "#calc" => from_calc(text, known),
        _ => None,
    }
}

/// The expression of a top-level entry that can be a variable: a number, a number in
/// degrees (`10 [deg]`, which OpenFOAM reads in radians), or an [`expression_of`].
fn variable_expression(values: &[Value], known: &Values) -> Option<String> {
    match values {
        // Its decimal point tells whether it is a whole number. One too large for OpenFOAM's
        // `label` is read as a decimal there.
        [Value::Int(i)] if i32::try_from(*i).is_ok() => Some(i.to_string()),
        [value] if value.as_f64().is_some() => Some(format!("{:?}", value.as_f64()?)),
        [value, Value::Square(unit)]
            if value.as_f64().is_some() && unit.len() == 1 && unit[0].as_word() == Some("deg") =>
        {
            Some(format!("degToRad({})", number(value.as_f64()?)))
        }
        _ => expression_of(values, &BTreeMap::new(), known),
    }
}

/// True if every name `expression` uses is one of `known`.
fn uses_only(expression: &str, known: &BTreeSet<String>) -> bool {
    names_in(expression).iter().all(|name| known.contains(name))
}

/// The names the variables comment of `text` lists.
pub(crate) fn marked_variables(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix(VARIABLES_COMMENT))
        .flat_map(|rest| rest.split_whitespace().map(str::to_string))
        .collect()
}

/// The variables among the top-level entries of `raw`: entries no blockMesh keyword uses
/// (`is_keyword`) that are variables (`is_variable`: `$` refers to them, or the export
/// marked them), whose value is a number or an expression of other variables only. Kept in
/// file order.
pub(crate) fn read_variables(
    raw: &Dict,
    is_keyword: &dyn Fn(&str) -> bool,
    is_variable: &dyn Fn(&str) -> bool,
) -> Vec<Variable> {
    // The values so far: an entry uses only those before it.
    let mut known = Values::new();
    let mut candidates: Vec<Variable> = raw
        .entries
        .iter()
        .filter_map(|entry| {
            let Entry::Values { keyword, values } = entry else {
                return None;
            };
            if is_keyword(keyword)
                || is_constant(keyword)
                || keyword.starts_with(GENERATED_PREFIX)
                || !is_variable(keyword)
            {
                return None;
            }
            let expression = variable_expression(values, &known)?;
            if let Ok(value) = evaluate(&expression, &known) {
                known.insert(keyword.clone(), value);
            }
            Some(Variable {
                name: keyword.clone(),
                expression,
            })
        })
        .collect();
    // Drop the ones using a name that is not a variable, until none does.
    loop {
        let known: BTreeSet<String> = candidates.iter().map(|v| v.name.clone()).collect();
        let before = candidates.len();
        candidates.retain(|v| uses_only(&v.expression, &known));
        if candidates.len() == before {
            return candidates;
        }
    }
}

/// Groups the raw tokens of a coordinate or count list into one value each: a directive
/// (`#neg`, `#calc`, `#eval`, …) with what follows it, else one token. `None` unless that
/// gives exactly three values (anything else is not read as bindings, never guessed at).
fn grouped(tokens: &[Value]) -> Option<Vec<Vec<Value>>> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let is_directive = matches!(&tokens[i], Value::Word(w) if w.starts_with('#'));
        let take = if is_directive { 2 } else { 1 };
        groups.push(tokens[i..(i + take).min(tokens.len())].to_vec());
        i += take;
    }
    (groups.len() == 3).then_some(groups)
}

/// The variables of `raw` (from [`read_variables`]) and the expressions of coordinates and
/// cell counts that use only them.
pub(crate) fn read_expressions(raw: &Dict, variables: Vec<Variable>) -> ReadExpressions {
    let known: BTreeSet<String> = variables.iter().map(|v| v.name.clone()).collect();
    let pairs: Vec<(String, String)> = variables
        .iter()
        .map(|v| (v.name.clone(), v.expression.clone()))
        .collect();
    let known_values = foam_dict::expressions::evaluate_variables(&pairs).unwrap_or_default();
    let mut read = ReadExpressions {
        variables,
        ..ReadExpressions::default()
    };
    let mut generated: BTreeMap<String, String> = BTreeMap::new();
    for entry in &raw.entries {
        let Entry::Values { keyword, values } = entry else {
            continue;
        };
        if !keyword.starts_with(GENERATED_PREFIX) || keyword.starts_with(DERIVED_PREFIX) {
            continue;
        }
        let Some(expression) = expression_of(values, &BTreeMap::new(), &known_values) else {
            continue;
        };
        // The rounding around a count is the export's, not the user's.
        let inner = expression
            .strip_prefix(COUNT_CALL)
            .and_then(|e| e.strip_suffix("))"))
            .map_or(expression.clone(), str::to_string);
        generated.insert(keyword.clone(), inner);
    }
    let keep = |map: &mut BTreeMap<(usize, usize), String>, key, group: &[Value]| {
        if let Some(expression) = expression_of(group, &generated, &known_values)
            && uses_only(&expression, &known)
            && !names_in(&expression).is_empty()
        {
            map.insert(key, expression);
        }
    };
    if let Some(items) = raw
        .find_values("vertices")
        .and_then(|v| v.first()?.as_list().map(<[Value]>::to_vec))
    {
        let mut index = 0;
        let mut i = 0;
        while i < items.len() {
            let coordinates = match &items[i] {
                Value::Word(w) if w == "name" => {
                    i += 2;
                    continue;
                }
                Value::Word(w) if w == "project" => {
                    i += 3;
                    match items.get(i - 2) {
                        Some(Value::List(coordinates)) => Some(coordinates),
                        _ => None,
                    }
                }
                Value::List(coordinates) => {
                    i += 1;
                    Some(coordinates)
                }
                _ => {
                    i += 1;
                    continue;
                }
            };
            if let Some(coordinates) = coordinates {
                for (axis, group) in grouped(coordinates).iter().flatten().enumerate() {
                    keep(&mut read.points, (index, axis), group);
                }
            }
            index += 1;
        }
    }
    if let Some(items) = raw
        .find_values("blocks")
        .and_then(|v| v.first()?.as_list().map(<[Value]>::to_vec))
    {
        let mut index = 0;
        let mut i = 0;
        while i < items.len() {
            if items[i].as_word() == Some("hex") {
                // hex (corners) [zone] (cells) …
                let mut j = i + 2;
                if items.get(j).and_then(Value::as_word).is_some() {
                    j += 1;
                }
                if let Some(Value::List(counts)) = items.get(j) {
                    for (direction, group) in grouped(counts).iter().flatten().enumerate() {
                        keep(&mut read.cells, (index, direction), group);
                    }
                }
                index += 1;
                i = j + 1;
            } else {
                i += 1;
            }
        }
    }
    read
}
