//! Variables, expressions and compiled dimensions through a written dictionary and back.

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportOptions};
use mesh_model::*;

/// A 2 × 1 × 1 box in millimetres.
const BOX: &str = "units [mm];
vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (4 2 2) simpleGrading (1 1 1));";

/// The point at `index` in file order.
fn point(model: &BlockMeshModel, index: usize) -> VertexId {
    model.iter_vertices().nth(index).unwrap().0
}

/// A coordinate binding.
fn bound(expression: &str, value: f64) -> Option<Bound> {
    Some(Bound {
        expression: expression.to_string(),
        value,
    })
}

/// The box with `L = 2`, `W #calc "L/2"`, the bottom right points' x bound to `L`, the
/// cells along x bound to `2*L`, and the top edges' lengths along x given by `L`.
fn parametric_box() -> BlockMeshModel {
    let mut model = OpenFoam14.read(BOX, &foam_dict::NoIncludes).unwrap().model;
    let block = model.iter_blocks().next().unwrap().0;
    let mut settings = model.settings().clone();
    settings.variables = vec![
        Variable {
            name: "L".into(),
            expression: "2".into(),
        },
        Variable {
            name: "W".into(),
            expression: "L/2".into(),
        },
    ];
    for index in [1, 2] {
        settings
            .point_expressions
            .insert(point(&model, index), [bound("L", 2e-3), None, None]);
    }
    settings
        .point_expressions
        .entry(point(&model, 2))
        .or_default()[1] = bound("W", 1e-3);
    settings
        .cell_expressions
        .insert(block, [bound("2*L", 4.0), None, None]);
    for (a, b) in [(4, 5), (7, 6)] {
        let mut relation = Relation::new(
            RelationKind::DistanceAlong(Axis::X),
            vec![],
            vec![point(&model, a), point(&model, b)],
        )
        .with_value(2e-3);
        relation.expression = Some("L".into());
        settings.relations.push(relation);
    }
    History::new()
        .execute(
            &mut model,
            "parametric",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    model
}

#[test]
fn variables_are_written_at_the_top_and_used_where_they_are_bound() {
    let model = parametric_box();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    let text = &written.text;
    for expected in [
        "L 2;",
        "W #calc \"${L}/2\";",
        "($L 0 0)",
        "($L $W 0)",
        "gui4bm_d_5_x #calc \"0 + ($L)\";",
        "($gui4bm_d_5_x 0 1)",
        "gui4bm_b0_x1 #calc \"2*$L\";",
        "($gui4bm_b0_x1 2 2)",
        "expr:L",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    // The variables come before anything that uses them.
    assert!(text.find("L 2;").unwrap() < text.find("vertices").unwrap());
}

#[test]
fn variables_bindings_and_dimension_expressions_are_read_back() {
    let model = parametric_box();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap()
        .model;
    let settings = read.settings();
    let names: Vec<(&str, &str)> = settings
        .variables
        .iter()
        .map(|v| (v.name.as_str(), v.expression.as_str()))
        .collect();
    assert_eq!(names, [("L", "2"), ("W", "L/2")]);
    let expression_at = |index: usize, axis: usize| {
        settings
            .point_expressions
            .get(&point(&read, index))
            .and_then(|b| b[axis].as_ref())
            .map(|b| b.expression.clone())
    };
    assert_eq!(expression_at(1, 0).as_deref(), Some("L"));
    assert_eq!(expression_at(2, 0).as_deref(), Some("L"));
    assert_eq!(expression_at(2, 1).as_deref(), Some("W"));
    // A compiled dimension's coordinate comes back as the dimension, not as a binding.
    assert_eq!(expression_at(5, 0), None);
    let cells = settings.cell_expressions.values().next().unwrap();
    assert_eq!(cells[0].as_ref().unwrap().expression, "2*L");
    assert_eq!(cells[0].as_ref().unwrap().value, 4.0);
    let expressions: Vec<Option<&str>> = settings
        .relations
        .iter()
        .map(|r| r.expression.as_deref())
        .collect();
    assert_eq!(expressions, [Some("L"), Some("L")]);
    // The positions are the same as before.
    for ((_, a), (_, b)) in model.iter_vertices().zip(read.iter_vertices()) {
        assert!((a.world_position - b.world_position).length() < 1e-12);
    }
    // Nothing of it is kept as an unknown entry.
    assert!(settings.passthrough_entries.is_empty(), "{settings:?}");
}

#[test]
fn evaluating_expressions_writes_numbers_only() {
    let model = parametric_box();
    let written = OpenFoam14
        .write(
            &model,
            &ExportOptions {
                evaluates_expressions: true,
                ..ExportOptions::default()
            },
        )
        .unwrap();
    let text = &written.text;
    assert!(!text.contains('$'), "{text}");
    assert!(!text.contains("#calc"), "{text}");
    assert!(!text.contains("L 2;"), "{text}");
    assert!(text.contains("(2 1 0)"), "{text}");
    assert!(text.contains("(4 2 2)"), "{text}");
}

#[test]
fn a_relation_expression_with_brackets_survives_the_comment() {
    let mut model = parametric_box();
    let mut settings = model.settings().clone();
    settings.relations[0].expression = Some("(L + W) * 2 / 3".into());
    History::new()
        .execute(
            &mut model,
            "edit",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(written.text.contains("expr:[L+W]*2/3"), "{}", written.text);
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap()
        .model;
    assert_eq!(
        read.settings().relations[0].expression.as_deref(),
        Some("(L+W)*2/3")
    );
}

#[test]
fn an_export_in_another_unit_scales_each_use_of_a_variable() {
    let model = parametric_box();
    let written = OpenFoam14
        .write(
            &model,
            &ExportOptions {
                scaling: Some(Scaling::Units("m".into())),
                ..ExportOptions::default()
            },
        )
        .unwrap();
    // `L` stays 2 (mm, the dictionary's own unit); its uses are scaled to metres.
    assert!(written.text.contains("L 2;"), "{}", written.text);
    assert!(
        written.text.contains("#calc \"($L)*0.001\""),
        "{}",
        written.text
    );
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap()
        .model;
    for ((_, a), (_, b)) in model.iter_vertices().zip(read.iter_vertices()) {
        assert!(
            (a.world_position - b.world_position).length() < 1e-12,
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn a_hand_written_file_keeps_its_expressions_where_they_are_used() {
    let text = "n 3; m 3.0;
half #calc \"$n / 2\";
vertices ((0 0 0) (#calc \"$n / 2\" 0 0) ($half 1 0) (0 1 0) (0 0 1) ($half 0 1) ($half 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (#calc \"$n * 4\" $n #calc \"$m * 2\") simpleGrading (1 1 1));";
    let output = OpenFoam14.read(text, &foam_dict::NoIncludes).unwrap();
    let settings = output.model.settings();
    let expressions: Vec<&str> = settings
        .variables
        .iter()
        .map(|v| v.expression.as_str())
        .collect();
    assert_eq!(expressions, ["3", "3.0", "n / 2"]);
    let x = settings.point_expressions[&point(&output.model, 1)][0]
        .as_ref()
        .unwrap();
    assert_eq!((x.expression.as_str(), x.value), ("n / 2", 1.0));
    let cells = settings.cell_expressions.values().next().unwrap();
    let cells: Vec<(&str, f64)> = cells
        .iter()
        .flatten()
        .map(|b| (b.expression.as_str(), b.value))
        .collect();
    assert_eq!(cells, [("n * 4", 12.0), ("n", 3.0), ("m * 2", 6.0)]);
    let written = OpenFoam14
        .write(&output.model, &ExportOptions::default())
        .unwrap()
        .text;
    for expected in [
        "n 3;",
        "m 3.0;",
        "half #calc \"$n / 2\";",
        "#calc \"$n * 4\";",
        // blockMesh would refuse the decimal count as it stood.
        "#calc \"label(round($m * 2))\";",
    ] {
        assert!(written.contains(expected), "{expected}\n{written}");
    }
    let again = OpenFoam14
        .read(&written, &foam_dict::NoIncludes)
        .unwrap()
        .model;
    assert_eq!(again.settings().variables, settings.variables);
    let counts = again.settings().cell_expressions.values().next().unwrap();
    assert_eq!(counts[2].as_ref().unwrap().expression, "m * 2");
}
