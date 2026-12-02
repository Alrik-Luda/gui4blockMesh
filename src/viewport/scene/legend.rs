//! The legend in the top corner of the information side of the viewport: the regions with
//! their colour and number of blocks, then each patch with its colour, type
//! and number of faces, plus the default patch (which takes the faces in no patch), loose
//! faces and, in X-ray, the internal faces.

use crate::ui::help::HelpHover;
use diagnostics::Severity;

use super::faces::FaceRole;
use super::palette::{
    DEFAULT_PATCH_COLOUR, INTERNAL_FACE_COLOUR, LOOSE_FACE_COLOUR, LOOSE_STRIPE_COLOUR,
    patch_colour,
};
use super::{DisplayMode, ModelScene, ViewOptions};
use crate::reports::severity_colour;
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use text_src::{Message, ReportId, help, labels, report, status};

/// Most rows shown; further patches are summed up in one line.
const MAX_LEGEND_ROWS: usize = 12;
/// Side of a colour swatch, in points.
const SWATCH_SIZE: f32 = 11.0;

/// One row of the legend.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendRow {
    /// Swatch colours: one, or two split diagonally (a group shows its first two patches).
    pub colours: Vec<egui::Color32>,
    /// Patch name or description.
    pub label: String,
    /// Type and face count, shown weaker.
    pub detail: String,
    /// True for faces that need attention: those going to blockMesh's `defaultFaces` (type
    /// `empty`) because the dictionary names no `defaultPatch`.
    pub is_warning: bool,
    /// True for a patch of the dictionary; false for the default patch, loose faces and
    /// internal faces, which are always listed.
    pub is_patch: bool,
    /// The faces the row stands for; a click on the row selects them.
    pub role: FaceRole,
    /// How far the row is indented: 1 for a patch listed under its group.
    pub depth: u8,
}

/// One row of the region part of the legend.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionRow {
    /// The colour the region's faces get when colouring by region.
    pub colour: egui::Color32,
    /// Region name, or "default region".
    pub label: String,
    /// Block count, shown weaker.
    pub detail: String,
    /// The region; `None` for the blocks in no region.
    pub region: Option<String>,
}

/// What the user did in the legend this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum LegendEvent {
    /// A click on a row: select its faces (`Shift` held: add or take them out).
    Select(FaceRole),
    /// "Edit…" from a row's right-click menu: a patch, or the default patch.
    Edit(FaceRole),
    /// "Delete patch" from a patch row's right-click menu.
    Delete(FaceRole),
    /// "Assign group" from a patch row's right-click menu: put the patch into this group.
    AssignGroup(FaceRole, String),
    /// "New group…" from a patch row's right-click menu: name a new group for the patch.
    NewGroup(FaceRole),
    /// A click on a region row: select its blocks (`Shift` held: add them); `None` for the
    /// blocks in no region.
    SelectRegion(Option<String>),
    /// The pointer rests on a region row this frame: highlight its blocks.
    HoverRegion(Option<String>),
}

/// The items of an "Assign group" menu: each existing group, or "(empty)" when there is
/// none (a new group comes from "New group…" beside it). Returns the group chosen this frame.
pub fn group_menu_items(ui: &mut egui::Ui, groups: &[String]) -> Option<String> {
    if groups.is_empty() {
        ui.label(egui::RichText::new(text_src::label(labels::common::EMPTY)).weak());
        return None;
    }
    let mut chosen = None;
    for group in groups {
        if ui.button(group).clicked() {
            chosen = Some(group.clone());
        }
    }
    chosen
}

impl ModelScene {
    /// The region rows for the current options: every region and the default region (the
    /// blocks in none, always listed, like the default patch), with their colours and block
    /// counts; empty when no faces are drawn.
    pub fn region_rows(&self, options: &ViewOptions) -> Vec<RegionRow> {
        if !options.mode.draws_faces() || self.faces.is_empty() {
            return Vec::new();
        }
        self.region_counts()
            .into_iter()
            .map(|(region, n_blocks)| RegionRow {
                colour: region.map_or(DEFAULT_PATCH_COLOUR, patch_colour),
                label: region.map_or_else(
                    || text_src::label(labels::legend::DEFAULT_REGION).to_string(),
                    |i| self.region_names()[i].clone(),
                ),
                detail: counted(report::count::BLOCKS, n_blocks),
                region: region.map(|i| self.region_names()[i].clone()),
            })
            .collect()
    }

    /// The legend rows for the current options; empty when no faces are drawn.
    pub fn legend_rows(&self, options: &ViewOptions) -> Vec<LegendRow> {
        if !options.mode.draws_faces() || self.faces.is_empty() {
            return Vec::new();
        }
        let count = |role: &FaceRole| self.faces.iter().filter(|f| f.role == *role).count();
        let patch_row = |index: usize, depth: u8| {
            let patch = &self.patches[index];
            LegendRow {
                colours: vec![patch_colour(index)],
                label: patch.name.clone(),
                detail: {
                    let has_couples = !patch.non_conformal_partners.is_empty();
                    let message_id = match (&patch.partner, has_couples) {
                        (None, false) => status::legend::PATCH,
                        (Some(_), false) => status::legend::PATCH_WITH_PARTNER,
                        (None, true) => status::legend::PATCH_NON_CONFORMAL,
                        (Some(_), true) => status::legend::PATCH_WITH_PARTNER_NON_CONFORMAL,
                    };
                    let mut message = Message::new(message_id)
                        .with("patch_type", &patch.type_word)
                        .with_text(
                            "faces",
                            Message::new(report::count::FACES).with("n", patch.n_faces),
                        );
                    if let Some(partner) = &patch.partner {
                        message = message.with("partner", partner);
                    }
                    if has_couples {
                        message = message.with_text(
                            "couples",
                            text_src::joined_names(
                                &patch.non_conformal_partners,
                                report::common::LIST_COMMA,
                            )
                            .expect("not empty"),
                        );
                    }
                    message.resolve()
                },
                is_warning: false,
                is_patch: true,
                role: FaceRole::Patch(index),
                depth,
            }
        };
        let shown: Vec<usize> = (0..self.patches.len())
            .filter(|i| self.patches[*i].n_faces > 0)
            .collect();
        let mut groups: Vec<&str> = Vec::new();
        for index in &shown {
            for group in &self.patches[*index].groups {
                if !groups.contains(&group.as_str()) {
                    groups.push(group);
                }
            }
        }
        let mut rows: Vec<LegendRow> = Vec::new();
        for group in groups {
            let members: Vec<usize> = shown
                .iter()
                .copied()
                .filter(|i| self.patches[*i].groups.iter().any(|g| g == group))
                .collect();
            let n_faces: usize = members.iter().map(|i| self.patches[*i].n_faces).sum();
            rows.push(LegendRow {
                colours: members.iter().take(2).map(|i| patch_colour(*i)).collect(),
                label: group.to_string(),
                detail: Message::new(status::legend::GROUP)
                    .with_text(
                        "patches",
                        Message::new(report::count::PATCHES).with("n", members.len()),
                    )
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", n_faces),
                    )
                    .resolve(),
                is_warning: false,
                is_patch: true,
                role: FaceRole::Group(group.to_string()),
                depth: 0,
            });
            rows.extend(members.iter().map(|i| patch_row(*i, 1)));
        }
        rows.extend(
            shown
                .iter()
                .filter(|i| self.patches[**i].groups.is_empty())
                .map(|i| patch_row(*i, 0)),
        );
        // The default patch is always listed, even without faces, so it is always there to edit.
        let n_default = count(&FaceRole::DefaultPatch);
        {
            let (name, type_word) = self
                .default_patch
                .clone()
                .unwrap_or_else(|| ("defaultFaces".to_string(), "empty".to_string()));
            rows.push(LegendRow {
                colours: vec![DEFAULT_PATCH_COLOUR],
                label: name,
                detail: Message::new(status::legend::DEFAULT_PATCH)
                    .with("patch_type", &type_word)
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", n_default),
                    )
                    .resolve(),
                // Faces going to blockMesh's `empty` defaultFaces need attention; none do not.
                is_warning: self.default_patch.is_none() && n_default > 0,
                is_patch: false,
                role: FaceRole::DefaultPatch,
                depth: 0,
            });
        }
        let n_loose = count(&FaceRole::Loose);
        if n_loose > 0 {
            rows.push(LegendRow {
                colours: vec![LOOSE_FACE_COLOUR],
                label: text_src::label(labels::legend::LOOSE).to_string(),
                detail: Message::new(status::legend::LOOSE)
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", n_loose),
                    )
                    .resolve(),
                is_warning: false,
                is_patch: false,
                role: FaceRole::Loose,
                depth: 0,
            });
        }
        let n_internal = count(&FaceRole::Internal);
        if options.mode == DisplayMode::XRay && options.show_internal_faces && n_internal > 0 {
            rows.push(LegendRow {
                colours: vec![INTERNAL_FACE_COLOUR],
                label: text_src::label(labels::legend::INTERNAL).to_string(),
                detail: counted(report::count::FACES, n_internal),
                is_warning: false,
                is_patch: false,
                role: FaceRole::Internal,
                depth: 0,
            });
        }
        rows
    }
}

/// Draws the legend at the top of the information side of the viewport and returns what was
/// done with it this frame: a click on a row selects its faces; a right-click opens a menu
/// to select, edit (a patch or the default patch) or delete (a patch).
pub fn show_legend(
    ctx: &egui::Context,
    overlay: &mut OverlayLayout,
    region_rows: &[RegionRow],
    rows: &[LegendRow],
    groups: &[String],
    colours_by_region: bool,
) -> Option<LegendEvent> {
    if rows.is_empty() && region_rows.is_empty() {
        return None;
    }
    let id = egui::Id::new("patch_legend");
    let place = overlay.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top);
    let mut clicked = None;
    egui::Area::new(id).fixed_pos(place.min).show(ctx, |ui| {
        crate::ui::help::window_area(ui, text_src::help::legend::WINDOW);
        egui::Frame::popup(ui.style())
            .multiply_with_opacity(0.9)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                // Selectable labels would take the click for text selection, so a click on a
                // patch name would not select its faces.
                ui.style_mut().interaction.selectable_labels = false;
                let warning_colour = severity_colour(ui.visuals(), Severity::Warning);
                if !region_rows.is_empty() {
                    let heading = if colours_by_region {
                        text_src::label(labels::legend::REGIONS_COLOURING_FACES_F3)
                    } else {
                        text_src::label(labels::legend::REGIONS_F3_COLOURS_FACES_BY)
                    };
                    ui.label(egui::RichText::new(heading).small().weak());
                    for row in region_rows {
                        let response = ui
                            .horizontal(|ui| {
                                draw_swatch(ui, &[row.colour], false);
                                ui.label(egui::RichText::new(&row.label).small().strong());
                                ui.label(egui::RichText::new(&row.detail).small().weak());
                            })
                            .response
                            .interact(egui::Sense::click());
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            if clicked.is_none() {
                                clicked = Some(LegendEvent::HoverRegion(row.region.clone()));
                            }
                        }
                        if response.help(help::legend::SELECT_REGION).clicked() {
                            clicked = Some(LegendEvent::SelectRegion(row.region.clone()));
                        }
                    }
                    ui.separator();
                    let heading = if colours_by_region {
                        text_src::label(labels::legend::PATCHES_F3_COLOURS_FACES_BY)
                    } else {
                        text_src::label(labels::legend::PATCHES_COLOURING_FACES_F3)
                    };
                    ui.label(egui::RichText::new(heading).small().weak());
                }
                let (shown, n_hidden) = rows_to_show(rows);
                let mut show_row = |ui: &mut egui::Ui, row: &LegendRow| {
                    let response = ui
                        .horizontal(|ui| {
                            ui.add_space(14.0 * f32::from(row.depth));
                            draw_swatch(ui, &row.colours, row.role == FaceRole::Loose);
                            let label = egui::RichText::new(&row.label).small();
                            ui.label(if row.is_warning {
                                label.color(warning_colour)
                            } else {
                                label.strong()
                            });
                            ui.label(egui::RichText::new(&row.detail).small().weak());
                        })
                        .response
                        .interact(egui::Sense::click());
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let response = response.help(help::legend::SELECT_PATCH_FACES);
                    if response.clicked() {
                        clicked = Some(LegendEvent::Select(row.role.clone()));
                    }
                    response.context_menu(|ui| {
                        if ui
                            .button(text_src::label(labels::legend::SELECT_FACES))
                            .clicked()
                        {
                            clicked = Some(LegendEvent::Select(row.role.clone()));
                        }
                        match row.role {
                            FaceRole::Patch(_) => {
                                if ui
                                    .button(text_src::label(labels::legend::EDIT_PATCH))
                                    .clicked()
                                {
                                    clicked = Some(LegendEvent::Edit(row.role.clone()));
                                }
                                ui.menu_button(
                                    text_src::label(labels::common::ASSIGN_GROUP),
                                    |ui| {
                                        if let Some(group) = group_menu_items(ui, groups) {
                                            clicked = Some(LegendEvent::AssignGroup(
                                                row.role.clone(),
                                                group,
                                            ));
                                        }
                                    },
                                );
                                if ui
                                    .button(text_src::label(labels::common::NEW_GROUP))
                                    .clicked()
                                {
                                    clicked = Some(LegendEvent::NewGroup(row.role.clone()));
                                }
                                if ui
                                    .button(text_src::label(labels::legend::DELETE_PATCH))
                                    .clicked()
                                {
                                    clicked = Some(LegendEvent::Delete(row.role.clone()));
                                }
                            }
                            FaceRole::DefaultPatch => {
                                if ui
                                    .button(text_src::label(labels::legend::EDIT_DEFAULT_PATCH))
                                    .clicked()
                                {
                                    clicked = Some(LegendEvent::Edit(row.role.clone()));
                                }
                            }
                            FaceRole::Internal | FaceRole::Loose | FaceRole::Group(_) => {}
                        }
                    });
                };
                for row in shown.iter().filter(|r| r.is_patch) {
                    show_row(ui, row);
                }
                if n_hidden > 0 {
                    let text = Message::new(status::legend::MORE_PATCHES)
                        .with_text(
                            "patches",
                            Message::new(report::count::MORE_PATCHES).with("n", n_hidden),
                        )
                        .resolve();
                    ui.label(egui::RichText::new(text).small().weak());
                }
                for row in shown.iter().filter(|r| !r.is_patch) {
                    show_row(ui, row);
                }
            });
    });
    clicked
}

/// A counted phrase such as "3 faces", resolved for a legend row.
fn counted(count_id: ReportId, n: usize) -> String {
    Message::new(count_id).with("n", n).resolve()
}

/// The rows that fit in the legend and how many patches are left out. Only patches are left
/// out: the default patch, loose faces and internal faces are always listed.
fn rows_to_show(rows: &[LegendRow]) -> (Vec<&LegendRow>, usize) {
    let n_other = rows.iter().filter(|r| !r.is_patch).count();
    let n_patches = rows.len() - n_other;
    let room = MAX_LEGEND_ROWS.saturating_sub(n_other);
    let n_shown_patches = if n_patches > room {
        room.saturating_sub(1)
    } else {
        n_patches
    };
    let mut kept_patches = 0;
    let shown = rows
        .iter()
        .filter(|r| {
            if !r.is_patch {
                return true;
            }
            kept_patches += 1;
            kept_patches <= n_shown_patches
        })
        .collect();
    (shown, n_patches - n_shown_patches)
}

/// A small square in one colour, or split diagonally in two; `is_striped` adds the stripes
/// of loose faces.
fn draw_swatch(ui: &mut egui::Ui, colours: &[egui::Color32], is_striped: bool) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(SWATCH_SIZE, SWATCH_SIZE), egui::Sense::hover());
    let painter = ui.painter();
    match colours {
        [first, second, ..] => {
            painter.add(egui::Shape::convex_polygon(
                vec![rect.left_top(), rect.right_top(), rect.left_bottom()],
                *first,
                egui::Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![rect.right_top(), rect.right_bottom(), rect.left_bottom()],
                *second,
                egui::Stroke::NONE,
            ));
        }
        [only] => {
            painter.rect_filled(rect, 2.0, *only);
        }
        [] => {}
    }
    if is_striped {
        let clipped = painter.with_clip_rect(rect);
        let stroke = egui::Stroke::new(1.4, LOOSE_STRIPE_COLOUR);
        for k in 0..4 {
            let offset = (k as f32 + 0.5) * SWATCH_SIZE / 2.0;
            clipped.line_segment(
                [
                    rect.left_top() + egui::vec2(offset - SWATCH_SIZE, 0.0),
                    rect.left_top() + egui::vec2(offset, SWATCH_SIZE),
                ],
                stroke,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    fn scene_of(text: &str) -> ModelScene {
        let model = dialects::openfoam14::OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model;
        ModelScene::from_model(&model)
    }

    const CUBE_WITH_ONE_PATCH: &str = "
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
          (2 0 0) (2 1 0) (2 0 1) (2 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1)
        hex (1 8 9 2 5 10 11 6) (1 1 1) simpleGrading (1 1 1));
boundary (inlet { type patch; faces ((0 4 7 3)); });
";

    #[test]
    fn the_legend_lists_patches_the_default_patch_and_in_xray_internal_faces() {
        let scene = scene_of(CUBE_WITH_ONE_PATCH);
        let surface = scene.legend_rows(&ViewOptions::default());
        let labels: Vec<&str> = surface.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            ["inlet", "defaultFaces"],
            "no row of faces without a patch"
        );
        assert_eq!(surface[0].detail, "patch, 1 face");
        assert_eq!(surface[1].detail, "empty, default patch, 9 faces");
        assert!(
            surface[1].is_warning,
            "an empty patch on a 3D mesh needs attention"
        );
        assert_eq!(surface[1].role, FaceRole::DefaultPatch);

        let xray = scene.legend_rows(&ViewOptions {
            mode: DisplayMode::XRay,
            ..ViewOptions::default()
        });
        assert_eq!(xray.last().unwrap().label, "Internal");
        assert_eq!(xray.last().unwrap().detail, "1 face");

        let skeleton = scene.legend_rows(&ViewOptions {
            mode: DisplayMode::Skeleton,
            ..ViewOptions::default()
        });
        assert!(skeleton.is_empty());
    }

    #[test]
    fn a_long_legend_leaves_out_patches_but_never_the_default_patch() {
        let row = |label: &str, is_patch: bool| LegendRow {
            colours: Vec::new(),
            label: label.to_string(),
            detail: String::new(),
            is_warning: !is_patch,
            is_patch,
            role: FaceRole::DefaultPatch,
            depth: 0,
        };
        let mut rows: Vec<LegendRow> = (0..20).map(|i| row(&format!("p{i}"), true)).collect();
        rows.push(row("defaultFaces", false));
        let (shown, n_hidden) = rows_to_show(&rows);
        assert_eq!(
            shown.len() + 1,
            MAX_LEGEND_ROWS,
            "one line says how many are left out"
        );
        assert_eq!(shown.last().unwrap().label, "defaultFaces");
        assert_eq!(n_hidden, 20 - (shown.len() - 1));
        let (all, none_hidden) = rows_to_show(&rows[..5]);
        assert_eq!((all.len(), none_hidden), (5, 0));
    }

    #[test]
    fn the_default_patch_and_the_default_region_are_always_listed() {
        let scene = scene_of(
            "
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));
boundary (all { type wall; faces ((0 4 7 3) (1 2 6 5) (0 1 5 4) (3 7 6 2) (0 3 2 1) (4 5 6 7)); });
",
        );
        let rows = scene.legend_rows(&ViewOptions::default());
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["all", "defaultFaces"]);
        assert_eq!(rows[1].detail, "empty, default patch, 0 faces");
        assert!(!rows[1].is_warning, "nothing to warn about without faces");
        let regions = scene.region_rows(&ViewOptions::default());
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].label, "default region");
        assert_eq!(regions[0].detail, "1 block");
    }

    #[test]
    fn a_default_patch_takes_the_faces_without_a_patch() {
        let scene = scene_of(&format!(
            "{CUBE_WITH_ONE_PATCH}\ndefaultPatch {{ name walls; type wall; }}\n"
        ));
        let rows = scene.legend_rows(&ViewOptions::default());
        assert_eq!(rows[1].label, "walls");
        assert_eq!(rows[1].detail, "wall, default patch, 9 faces");
        assert!(rows.iter().all(|r| !r.is_warning));
    }

    #[test]
    fn groups_head_their_patches_and_a_patch_in_two_groups_shows_under_both() {
        let scene = scene_of(
            "
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));
boundary (
    left { type wall; inGroups (walls heated); faces ((0 4 7 3)); }
    right { type wall; inGroups (walls); faces ((1 2 6 5)); }
    top { type patch; faces ((3 7 6 2)); }
);
",
        );
        let rows = scene.legend_rows(&ViewOptions::default());
        let shape: Vec<(u8, &str)> = rows
            .iter()
            .filter(|r| r.is_patch)
            .map(|r| (r.depth, r.label.as_str()))
            .collect();
        assert_eq!(
            shape,
            [
                (0, "walls"),
                (1, "left"),
                (1, "right"),
                (0, "heated"),
                (1, "left"),
                (0, "top")
            ]
        );
        assert_eq!(rows[0].detail, "group, 2 patches, 2 faces");
        assert_eq!(
            scene
                .faces_with_role(&FaceRole::Group("walls".to_string()))
                .len(),
            2
        );
    }
}
