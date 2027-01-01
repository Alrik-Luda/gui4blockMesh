//! The dialogs that stay open beside the others: Variables and Mesh quality.

use super::*;
use crate::app::element_section::Edit;
use crate::app::variables_window::VariableEdit;

/// The pictures of the dialogs.
pub(super) fn all() -> Vec<Shot> {
    vec![
        Shot {
            name: "variables",
            steps: variables(),
        },
        Shot {
            name: "mesh-quality",
            steps: mesh_quality(),
        },
    ]
}

/// Three variables, one point's x given by one of them, and the Variables dialog.
fn variables() -> Vec<Step> {
    steps(vec![
        open(PITZ),
        with(|stage| {
            // Three variables, one point's x given by one of them, then the dialog open.
            let rows = [("H", "25.4"), ("L", "290"), ("nInlet", "round(H/2)")];
            for (index, (name, expression)) in rows.into_iter().enumerate() {
                for edit in [
                    VariableEdit::Add,
                    VariableEdit::Name(index, name.to_string()),
                    VariableEdit::Expression(index, expression.to_string()),
                ] {
                    stage.app.apply_variable_edit(edit);
                }
            }
            let outlet = patch_faces(stage, "outlet")[0][0];
            stage
                .app
                .apply_element_edit(Edit::BindCoordinate(outlet, 0, "L".into()));
            (stage.app.pick.selection).replace(ElementKind::Point, &[outlet]);
        }),
        act(InputAction::Variables),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ])
}

/// A channel with a step, two corners of its top pulled so far that the cells under them lean
/// over, and the Mesh quality dialog, with the block of a cell in its list picked.
fn mesh_quality() -> Vec<Step> {
    let mut all = open_flat(PITZ);
    all.extend([
        with(|stage| {
            let model = &stage.app.document.as_ref().expect("open").model;
            let top = model.iter_vertices().fold(f64::MIN, |top, (_, vertex)| {
                if (vertex.world_position.x - 0.206).abs() < 1e-6 {
                    top.max(vertex.world_position.y)
                } else {
                    top
                }
            });
            let pulled: Vec<_> = (model.iter_vertices())
                .map(|(id, vertex)| (id, vertex.world_position))
                .filter(|(_, at)| (at.x - 0.206).abs() < 1e-6 && (at.y - top).abs() < 1e-6)
                .collect();
            assert_eq!(pulled.len(), 2, "the two corners over the outlet's start");
            for (id, at) in pulled {
                let to = at - DVec3::X * 0.12;
                stage.app.apply_element_edit(Edit::PointTo(id, to));
            }
            stage.app.pick.selection.clear();
            stage.app.step_tree.open = None;
        }),
        act(InputAction::MeshQuality),
        Step::Wait(0.6),
        with(|stage| {
            stage.app.finish_quality_job();
            assert!(
                !stage.app.marked_cells().is_empty(),
                "there are worst cells"
            );
        }),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ]);
    steps(all)
}
