//! The elements of the scene as the selection names them, and the names and colours of patches
//! and regions.

use super::ModelScene;
use crate::selection::{ElementKind, Selection};
use crate::viewport::camera::DEFAULT_FOCAL_LENGTH_PX;
use crate::viewport::scene::faces::FaceRole;
use crate::viewport::scene::palette::{
    DEFAULT_PATCH_COLOUR, INTERNAL_FACE_COLOUR, LOOSE_FACE_COLOUR, patch_colour,
};
use crate::viewport::scene::surface::face_key;
use glam::DVec2;
use mesh_model::{ElementKey, VertexId};
use std::collections::HashMap;
use text_src::{Message, status};

impl ModelScene {
    /// How many elements of `kind` are selected, as (picked or part of something picked,
    /// implied). Points have no implied ones.
    pub fn count_selected(&self, kind: ElementKind, selection: &Selection) -> (usize, usize) {
        if kind == ElementKind::Point {
            return (selection.points().len(), 0);
        }
        self.elements_of(kind)
            .iter()
            .filter(|e| selection.contains_all(e))
            .fold((0, 0), |(covered, implied), e| {
                if selection.is_covered(kind, e) {
                    (covered + 1, implied)
                } else {
                    (covered, implied + 1)
                }
            })
    }

    /// The elements of `kind` that lie wholly inside `rect` in the view drawn last in `slot`,
    /// each as its points. With `include_hidden` (X-ray) every point counts. Without it,
    /// points, lines and faces count only if all their points are visible (points hidden
    /// behind faces in Surface do not); a block counts if all its corners are inside, seen
    /// or not, and at least one is seen, since its back corners are always behind its own
    /// faces.
    pub fn elements_in_rect(
        &self,
        slot: usize,
        rect: egui::Rect,
        kind: ElementKind,
        include_hidden: bool,
    ) -> Vec<Vec<VertexId>> {
        let Some(Some(drawn)) = self.drawn.get(slot) else {
            return Vec::new();
        };
        let projected = || -> HashMap<VertexId, egui::Pos2> {
            let camera = &drawn.key.camera;
            let centre = drawn.key.rect.center();
            let centre = DVec2::new(centre.x as f64, centre.y as f64);
            self.points
                .iter()
                .filter_map(|p| {
                    let s = camera.project_world_to_screen(
                        p.position,
                        centre,
                        DEFAULT_FOCAL_LENGTH_PX,
                    )?;
                    Some((p.id, egui::pos2(s.x as f32, s.y as f32)))
                })
                .collect()
        };
        let visible = || -> HashMap<VertexId, egui::Pos2> {
            drawn
                .point_marks
                .iter()
                .chain(&drawn.highlighted_marks)
                .map(|mark| (self.points[mark.index].id, mark.screen))
                .collect()
        };
        let all_inside = |points: &[VertexId], on_screen: &HashMap<VertexId, egui::Pos2>| {
            !points.is_empty()
                && points
                    .iter()
                    .all(|id| on_screen.get(id).is_some_and(|s| rect.contains(*s)))
        };
        let elements = self.elements_of(kind).into_iter();
        if include_hidden {
            let on_screen = projected();
            elements.filter(|e| all_inside(e, &on_screen)).collect()
        } else if kind == ElementKind::Block {
            let (on_screen, seen) = (projected(), visible());
            elements
                .filter(|e| all_inside(e, &on_screen) && e.iter().any(|id| seen.contains_key(id)))
                .collect()
        } else {
            let on_screen = visible();
            elements.filter(|e| all_inside(e, &on_screen)).collect()
        }
    }

    /// Every element of `kind` that is not hidden, each as its sorted distinct points (as the
    /// selection keys them).
    pub fn elements_of(&self, kind: ElementKind) -> Vec<Vec<VertexId>> {
        match kind {
            ElementKind::Point => (self.points.iter())
                .filter(|p| !self.hidden.points.contains(&p.id))
                .map(|p| vec![p.id])
                .collect(),
            ElementKind::Line => (self.lines.iter())
                .map(|l| face_key([l.ends.0, l.ends.1]))
                .filter(|key| !self.hidden.lines.contains(key))
                .collect(),
            ElementKind::Face => (self.faces.iter())
                .map(|f| face_key(f.corners.iter().copied()))
                .filter(|key| !self.hidden.faces.contains(key))
                .collect(),
            ElementKind::Block => (self.blocks.iter())
                .map(|b| b.corners.clone())
                .filter(|key| !self.hidden.blocks.contains(key))
                .collect(),
        }
    }

    /// What a report about `key` selects: the element itself, or all faces of a patch.
    /// `None` for what has no element (the model settings) or is not in the scene.
    pub fn selection_of(&self, key: &ElementKey) -> Option<(ElementKind, Vec<Vec<VertexId>>)> {
        match key {
            ElementKey::Vertex(id) => self
                .point_index
                .contains_key(id)
                .then(|| (ElementKind::Point, vec![vec![*id]])),
            ElementKey::Line(id) => {
                let line = &self.lines[*self.line_index.get(id)?];
                Some((
                    ElementKind::Line,
                    vec![face_key([line.ends.0, line.ends.1])],
                ))
            }
            ElementKey::Face(id) => {
                let face = &self.faces[*self.face_index.get(id)?];
                Some((
                    ElementKind::Face,
                    vec![face_key(face.corners.iter().copied())],
                ))
            }
            ElementKey::Block(id) => {
                let block = self.blocks.iter().find(|b| b.id == *id)?;
                Some((ElementKind::Block, vec![block.corners.clone()]))
            }
            ElementKey::Patch(name) => {
                let is_default = self
                    .default_patch
                    .as_ref()
                    .is_some_and(|(default, _)| default == name);
                let group = match self.patches.iter().position(|p| p.name == *name) {
                    Some(index) => FaceRole::Patch(index),
                    None if is_default => FaceRole::DefaultPatch,
                    None => return None,
                };
                Some((ElementKind::Face, self.faces_with_role(&group)))
            }
            ElementKey::Settings => None,
        }
    }

    /// The name of the patch at `index` of the patch order, if there is one.
    pub fn patch_name(&self, index: usize) -> Option<&str> {
        self.patches.get(index).map(|p| p.name.as_str())
    }

    /// The names of the patches, in their order.
    pub fn patch_names(&self) -> Vec<String> {
        self.patches.iter().map(|p| p.name.clone()).collect()
    }

    /// The faces with `role` (a patch, a patch group, the default patch, internal or loose
    /// faces), each as its sorted distinct corners: what a click on a legend row selects.
    pub fn faces_with_role(&self, role: &FaceRole) -> Vec<Vec<VertexId>> {
        let is_in_group = |face_role: &FaceRole, group: &str| match face_role {
            FaceRole::Patch(index) => self.patches[*index].groups.iter().any(|g| g == group),
            _ => false,
        };
        self.faces
            .iter()
            .filter(|f| match role {
                FaceRole::Group(group) => is_in_group(&f.role, group),
                _ => f.role == *role,
            })
            .map(|f| face_key(f.corners.iter().copied()))
            .collect()
    }

    /// What a face belongs to, in words.
    pub(super) fn owner_of(&self, role: &FaceRole) -> String {
        let message = match role {
            FaceRole::Patch(index) => {
                let patch = &self.patches[*index];
                Message::new(status::element::OWNER_PATCH)
                    .with("name", &patch.name)
                    .with("patch_type", &patch.type_word)
            }
            FaceRole::DefaultPatch => match &self.default_patch {
                Some((name, type_word)) => Message::new(status::element::OWNER_DEFAULT_PATCH)
                    .with("name", name)
                    .with("patch_type", type_word),
                None => Message::new(status::element::OWNER_DEFAULT_FACES),
            },
            FaceRole::Internal => Message::new(status::element::OWNER_INTERNAL),
            FaceRole::Loose => Message::new(status::element::OWNER_LOOSE),
            FaceRole::Group(group) => {
                Message::new(status::element::OWNER_GROUP).with("group", group)
            }
        };
        message.resolve()
    }

    /// The region names, sorted.
    pub fn region_names(&self) -> &[String] {
        &self.regions
    }

    /// Each region with its block count, and the blocks in no region (`None`, always, even
    /// with none), in legend order; regions without blocks are left out.
    pub fn region_counts(&self) -> Vec<(Option<usize>, usize)> {
        let mut counts: Vec<(Option<usize>, usize)> = (0..self.regions.len())
            .map(|i| {
                let n = self.blocks.iter().filter(|b| b.region == Some(i)).count();
                (Some(i), n)
            })
            .collect();
        counts.retain(|(_, n)| *n > 0);
        counts.push((
            None,
            self.blocks.iter().filter(|b| b.region.is_none()).count(),
        ));
        counts
    }

    /// The colour of the face at `face_index` before lighting: by its role, or, colouring by
    /// region, an outer face of one block by that block's region.
    pub(super) fn face_colour(
        &self,
        face_index: usize,
        role: &FaceRole,
        by_region: bool,
    ) -> egui::Color32 {
        if by_region
            && matches!(role, FaceRole::Patch(_) | FaceRole::DefaultPatch)
            && let [block] = self.blocks_of_face[face_index].as_slice()
        {
            return match self.blocks[*block].region {
                Some(region) => patch_colour(region),
                None => DEFAULT_PATCH_COLOUR,
            };
        }
        self.base_colour(role)
    }

    /// The colour of a face cell before lighting.
    pub(super) fn base_colour(&self, role: &FaceRole) -> egui::Color32 {
        match role {
            FaceRole::Patch(index) => patch_colour(*index),
            FaceRole::DefaultPatch => DEFAULT_PATCH_COLOUR,
            FaceRole::Loose => LOOSE_FACE_COLOUR,
            FaceRole::Internal | FaceRole::Group(_) => INTERNAL_FACE_COLOUR,
        }
    }

    /// The patch groups, in the order they first appear in the patch order.
    pub fn group_names(&self) -> Vec<String> {
        let mut groups: Vec<String> = Vec::new();
        for patch in &self.patches {
            for group in &patch.groups {
                if !groups.contains(group) {
                    groups.push(group.clone());
                }
            }
        }
        groups
    }
}
