//! What the user has selected, and how the next click or box adds to it.
//!
//! The selection has two layers. The explicit layer holds what the user picked (clicked,
//! boxed, or chose through a report or the patch legend), per kind. The selected points are
//! the points of everything picked. An element whose points are all selected without being
//! picked is implied: two opposite faces of a block imply its four side faces and the block.
//! Elements of a picked element count with it (the lines of a picked face, the faces of a
//! picked block) and are drawn like picked ones; implied elements are drawn lighter.
//!
//! Transforms move the selected points, each once, whatever kind picked them. Tools for one
//! kind (assigning faces to a patch, extruding) use only its explicit layer, so the implied
//! side faces are never assigned by surprise; `Shift+I` makes the implied elements of a
//! kind explicit when they are wanted. Switching the filter changes neither layer. Taking a
//! point out drops every picked element that needs it.
//!
//! The filter decides which kind of element hovering and clicking find. In auto mode a
//! plain click finds a point, else a line, else a face under the cursor, and the active kind
//! follows what it found; blocks are only found with the block filter. A set filter finds
//! only its kind; the others are dimmed and cannot be hovered. `Shift` never changes the
//! kind: in auto mode it finds only the active kind, so a click that misses a point and hits
//! a line does nothing.

use std::collections::{BTreeMap, BTreeSet};

use mesh_model::VertexId;
use text_src::labels;

/// A kind of model element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ElementKind {
    /// A point (vertex).
    #[default]
    Point,
    /// A line (block edge).
    Line,
    /// A block face.
    Face,
    /// A block.
    Block,
}

impl ElementKind {
    /// The name in the singular, for the status bar.
    pub fn label(self) -> &'static str {
        match self {
            ElementKind::Point => text_src::label(labels::selection::POINT),
            ElementKind::Line => text_src::label(labels::selection::LINE),
            ElementKind::Face => text_src::label(labels::selection::FACE),
            ElementKind::Block => text_src::label(labels::selection::BLOCK),
        }
    }

    /// The name in the plural, for the menu and the status bar.
    pub fn plural(self) -> &'static str {
        match self {
            ElementKind::Point => text_src::label(labels::selection::POINTS),
            ElementKind::Line => text_src::label(labels::selection::LINES),
            ElementKind::Face => text_src::label(labels::selection::FACES),
            ElementKind::Block => text_src::label(labels::selection::BLOCKS),
        }
    }
}

/// Which kinds of element hovering and clicking find.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectionFilter {
    /// Points, lines and faces, whichever is under the cursor; the active kind follows.
    #[default]
    Auto,
    /// Only this kind; the others are dimmed.
    Only(ElementKind),
}

/// Which kinds of element hovering and clicking may find right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PickKinds {
    /// Points.
    pub points: bool,
    /// Lines.
    pub lines: bool,
    /// Faces.
    pub faces: bool,
    /// Blocks.
    pub blocks: bool,
}

impl PickKinds {
    /// Only `kind`.
    pub fn only(kind: ElementKind) -> Self {
        Self {
            points: kind == ElementKind::Point,
            lines: kind == ElementKind::Line,
            faces: kind == ElementKind::Face,
            blocks: kind == ElementKind::Block,
        }
    }

    /// What `filter` lets the cursor find. In auto mode: points, lines and faces, or only the
    /// `active` kind while `Shift` is held (adding or removing never changes the kind).
    pub fn for_filter(filter: SelectionFilter, active: ElementKind, is_shift_held: bool) -> Self {
        match filter {
            SelectionFilter::Only(kind) => Self::only(kind),
            SelectionFilter::Auto if is_shift_held => Self::only(active),
            SelectionFilter::Auto => Self {
                points: true,
                lines: true,
                faces: true,
                blocks: false,
            },
        }
    }
}

impl SelectionFilter {
    /// The kind boxes and the status bar work with: the filter's, or `active` in auto mode.
    pub fn kind(self, active: ElementKind) -> ElementKind {
        match self {
            SelectionFilter::Only(kind) => kind,
            SelectionFilter::Auto => active,
        }
    }

    /// True if elements of `kind` are drawn dimmed: a set filter dims every other kind
    /// (faces stay as they are; they carry the blocks).
    pub fn dims(self, kind: ElementKind) -> bool {
        match self {
            SelectionFilter::Auto => false,
            SelectionFilter::Only(only) => only != kind,
        }
    }
}

/// What a box does to the elements inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BoxMode {
    /// They become the selection (`B`).
    #[default]
    Replace,
    /// Each one flips: selected ones are taken out, the others added (`Shift+B`, or `Shift`
    /// held while dragging). This covers adding and removing, so there are no separate
    /// adding and removing boxes.
    Toggle,
}

impl BoxMode {
    /// The name in the status bar's tool path.
    pub fn label(self) -> &'static str {
        match self {
            BoxMode::Replace => text_src::label(labels::tools::BOX),
            BoxMode::Toggle => text_src::label(labels::tools::BOX_TOGGLE),
        }
    }
}

/// What the left mouse button does in the viewport. Navigation never uses it, so it works in
/// every tool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MouseTool {
    /// A click selects (`Shift` + click toggles one element).
    #[default]
    Select,
    /// A drag draws a selection box; stays until `B` again or `Esc`.
    Box(BoxMode),
    /// The move tool (`M`): a drag moves the selected points (or the pivot), a click selects
    /// as in the select tool; stays until `M` again or `Esc`.
    Move,
    /// The rotate tool (`R`): a drag turns the selected points about the pivot, otherwise as
    /// the move tool.
    Rotate,
    /// The scale tool (`S`): a drag scales the selected points about the pivot, otherwise as
    /// the move tool.
    Scale,
    /// The Subdivide tool (`Ctrl+R`): edges are found, a click or a drag along
    /// an edge cuts the ring of blocks it belongs to.
    Subdivide,
}

/// An element as the selection keys it: its distinct points, sorted (one for a point, two
/// for a line, up to four for a face, up to eight for a block).
pub fn element_key(points: &[VertexId]) -> Vec<VertexId> {
    let mut key = points.to_vec();
    key.sort();
    key.dedup();
    key
}

/// An interior point of a curved edge: the point of an arc or a point of a
/// spline, poly-line or B-spline, by the edge's [`element_key`] and its place among the
/// edge's handles (seen from the edge's lower point id).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ControlPoint {
    /// The edge's two points, sorted.
    pub edge: [VertexId; 2],
    /// Which handle of the edge, from its lower point id.
    pub index: usize,
}

impl ControlPoint {
    /// The control point `index` of the edge between `a` and `b` (in either order).
    pub fn new(a: VertexId, b: VertexId, index: usize) -> Self {
        Self {
            edge: if a <= b { [a, b] } else { [b, a] },
            index,
        }
    }
}

/// Position of a kind in [`Selection`]'s per-kind sets, lowest kind first.
fn rank(kind: ElementKind) -> usize {
    match kind {
        ElementKind::Point => 0,
        ElementKind::Line => 1,
        ElementKind::Face => 2,
        ElementKind::Block => 3,
    }
}

/// What is selected: the elements picked explicitly, per kind, and through them a set of
/// points. Elements whose points are all selected without being picked are implied.
///
/// The selection also remembers the order elements were picked in ([`Selection::in_pick_order`]):
/// a relation's first pick is its reference. The order is a memory, not part
/// of what is selected, so two selections of the same elements are equal whatever order
/// they were picked in.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    /// The explicitly picked elements of each kind (points, lines, faces, blocks), by
    /// [`element_key`].
    explicit: [BTreeSet<Vec<VertexId>>; 4],
    /// Every point of every explicit element.
    points: BTreeSet<VertexId>,
    /// Picked control points of curved edges. They are no model points: a
    /// transform moves them inside their edge's shape.
    control_points: BTreeSet<ControlPoint>,
    /// Picked reference planes and axes, by name. They are no model points: a move or a
    /// rotation carries them, a scale leaves them.
    references: BTreeSet<String>,
    /// When each explicit element was picked (a counter), by kind rank and key; pruned to
    /// the explicit elements whenever points are recomputed.
    picked_at: BTreeMap<(usize, Vec<VertexId>), u64>,
    /// The next value of that counter.
    next_pick: u64,
}

impl PartialEq for Selection {
    fn eq(&self, other: &Self) -> bool {
        self.explicit == other.explicit
            && self.control_points == other.control_points
            && self.references == other.references
    }
}

impl Eq for Selection {}

impl Selection {
    /// Notes that the element `key` of kind rank `rank` was picked now, unless it was
    /// picked before.
    fn stamp(&mut self, rank: usize, key: Vec<VertexId>) {
        let next = &mut self.next_pick;
        self.picked_at.entry((rank, key)).or_insert_with(|| {
            *next += 1;
            *next
        });
    }

    /// The explicit elements of the `kinds`, in the order they were picked (oldest first),
    /// each with its kind. Elements whose pick time was lost (points merged under them)
    /// come last, in key order.
    pub fn in_pick_order(&self, kinds: &[ElementKind]) -> Vec<(ElementKind, Vec<VertexId>)> {
        let mut found: Vec<(u64, ElementKind, Vec<VertexId>)> = kinds
            .iter()
            .flat_map(|kind| {
                self.explicit[rank(*kind)].iter().map(|key| {
                    let at = self
                        .picked_at
                        .get(&(rank(*kind), key.clone()))
                        .copied()
                        .unwrap_or(u64::MAX);
                    (at, *kind, key.clone())
                })
            })
            .collect();
        found.sort_by(|a, b| (a.0, rank(a.1), &a.2).cmp(&(b.0, rank(b.1), &b.2)));
        found
            .into_iter()
            .map(|(_, kind, key)| (kind, key))
            .collect()
    }

    /// The selected points: those of every explicit element.
    pub fn points(&self) -> &BTreeSet<VertexId> {
        &self.points
    }

    /// True if nothing is selected (no point, control point or reference).
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.control_points.is_empty() && self.references.is_empty()
    }

    /// The picked reference planes and axes, by name.
    pub fn references(&self) -> &BTreeSet<String> {
        &self.references
    }

    /// Makes the reference `name` the whole selection (a plain click on it).
    pub fn replace_reference(&mut self, name: &str) {
        self.clear();
        self.references.insert(name.to_string());
    }

    /// `Shift` + click on a reference: takes it out if picked, else picks it.
    pub fn toggle_reference(&mut self, name: &str) {
        if !self.references.remove(name) {
            self.references.insert(name.to_string());
        }
    }

    /// Keeps only the picked references `keep` accepts (after a delete or a rename).
    pub fn retain_references(&mut self, keep: impl Fn(&str) -> bool) {
        self.references.retain(|name| keep(name));
    }

    /// The picked control points of curved edges.
    pub fn control_points(&self) -> &BTreeSet<ControlPoint> {
        &self.control_points
    }

    /// True if `point` is a picked control point.
    pub fn contains_control_point(&self, point: &ControlPoint) -> bool {
        self.control_points.contains(point)
    }

    /// Makes `points` the whole selection (a click on a handle, a box over handles).
    pub fn replace_control_points(&mut self, points: &[ControlPoint]) {
        self.clear();
        self.control_points = points.iter().copied().collect();
    }

    /// Picks a control point, keeping the rest.
    pub fn add_control_point(&mut self, point: ControlPoint) {
        self.control_points.insert(point);
    }

    /// `Shift` + click on a handle: takes a picked control point out, else picks it.
    pub fn toggle_control_point(&mut self, point: ControlPoint) {
        if !self.control_points.remove(&point) {
            self.control_points.insert(point);
        }
    }

    /// True if `point` is selected.
    pub fn contains(&self, point: VertexId) -> bool {
        self.points.contains(&point)
    }

    /// True if every point of an element is selected, explicitly or implied (an element with
    /// no points is not).
    pub fn contains_all(&self, element: &[VertexId]) -> bool {
        !element.is_empty() && element.iter().all(|p| self.points.contains(p))
    }

    /// The explicitly picked elements of `kind`.
    pub fn explicit(&self, kind: ElementKind) -> &BTreeSet<Vec<VertexId>> {
        &self.explicit[rank(kind)]
    }

    /// True if the element of `kind` was picked itself, or lies in a picked element of a
    /// higher kind (a line of a picked face, a face of a picked block). Covered elements are
    /// drawn like explicit ones; the others whose points are all selected are implied.
    pub fn is_covered(&self, kind: ElementKind, element: &[VertexId]) -> bool {
        let key = element_key(element);
        if self.explicit[rank(kind)].contains(&key) {
            return true;
        }
        self.explicit[rank(kind) + 1..]
            .iter()
            .flatten()
            .any(|higher| key.iter().all(|p| higher.binary_search(p).is_ok()))
    }

    /// True if all points of the element are selected but it is not covered: implied.
    pub fn is_implied(&self, kind: ElementKind, element: &[VertexId]) -> bool {
        self.contains_all(element) && !self.is_covered(kind, element)
    }

    /// Recomputes the points from the explicit elements (and forgets the pick times of what
    /// is no longer picked).
    fn update_points(&mut self) {
        self.points = self.explicit.iter().flatten().flatten().copied().collect();
        let explicit = &self.explicit;
        self.picked_at
            .retain(|(rank, key), _| explicit[*rank].contains(key));
    }

    /// Selects nothing.
    pub fn clear(&mut self) {
        self.explicit = Default::default();
        self.points.clear();
        self.control_points.clear();
        self.references.clear();
        self.picked_at.clear();
    }

    /// Makes `elements` of `kind` the whole selection.
    pub fn replace_all(&mut self, kind: ElementKind, elements: &[Vec<VertexId>]) {
        self.explicit = Default::default();
        self.control_points.clear();
        self.references.clear();
        self.explicit[rank(kind)] = elements.iter().map(|e| element_key(e)).collect();
        self.update_points();
        for element in elements {
            self.stamp(rank(kind), element_key(element));
        }
    }

    /// Makes one element of `kind` the whole selection (a plain click).
    pub fn replace(&mut self, kind: ElementKind, element: &[VertexId]) {
        self.replace_all(kind, &[element.to_vec()]);
    }

    /// Picks an element of `kind` explicitly.
    pub fn add(&mut self, kind: ElementKind, element: &[VertexId]) {
        self.explicit[rank(kind)].insert(element_key(element));
        self.points.extend(element.iter().copied());
        self.stamp(rank(kind), element_key(element));
    }

    /// Takes an element of `kind` out: a picked one leaves the picked elements (its points
    /// stay where other picked elements need them); a point, or an element that is only
    /// covered or implied, takes its points out, and with them every picked element that
    /// needs one of them.
    pub fn remove(&mut self, kind: ElementKind, element: &[VertexId]) {
        let key = element_key(element);
        if kind != ElementKind::Point && self.explicit[rank(kind)].remove(&key) {
            self.update_points();
            return;
        }
        for set in &mut self.explicit {
            set.retain(|picked| !picked.iter().any(|p| key.binary_search(p).is_ok()));
        }
        self.update_points();
    }

    /// `Shift` + click: takes a selected point or a picked element out; picks any other
    /// element, an implied one included (which makes it explicit).
    pub fn toggle(&mut self, kind: ElementKind, element: &[VertexId]) {
        let is_selected = match kind {
            ElementKind::Point => self.contains_all(element),
            _ => self.is_covered(kind, element),
        };
        if is_selected {
            self.remove(kind, element);
        } else {
            self.add(kind, element);
        }
    }

    /// Applies a box with `mode` to the `elements` of `kind` inside it. Toggling flips each
    /// element as it was before the box, so elements that share points do not undo each
    /// other.
    pub fn apply_box(&mut self, mode: BoxMode, kind: ElementKind, elements: &[Vec<VertexId>]) {
        match mode {
            BoxMode::Replace => self.replace_all(kind, elements),
            BoxMode::Toggle => {
                let before = self.clone();
                let is_selected = |e: &Vec<VertexId>| match kind {
                    ElementKind::Point => before.contains_all(e),
                    _ => before.is_covered(kind, e),
                };
                let (to_remove, to_add): (Vec<&Vec<VertexId>>, Vec<&Vec<VertexId>>) =
                    elements.iter().partition(|e| is_selected(e));
                for element in to_remove {
                    self.remove(kind, element);
                }
                for element in to_add {
                    self.add(kind, element);
                }
            }
        }
    }

    /// Picks every element of `kind` (`all`); what else was picked stays.
    pub fn select_all(&mut self, kind: ElementKind, all: &[Vec<VertexId>]) {
        for element in all {
            self.add(kind, element);
        }
    }

    /// Picks exactly the elements of `kind` (`all`) that were not selected, explicitly or
    /// implied; everything else is let go, so nothing implies the old selection back.
    pub fn invert(&mut self, kind: ElementKind, all: &[Vec<VertexId>]) {
        let unselected: Vec<Vec<VertexId>> = all
            .iter()
            .filter(|e| !self.contains_all(e))
            .cloned()
            .collect();
        self.replace_all(kind, &unselected);
    }

    /// `Shift` + click on a group (a patch in the legend, a report about several faces):
    /// takes all of `elements` out if each is selected already (covered), else picks them
    /// all, keeping the rest of the selection.
    pub fn toggle_all(&mut self, kind: ElementKind, elements: &[Vec<VertexId>]) {
        if elements.is_empty() {
            return;
        }
        if elements.iter().all(|e| self.is_covered(kind, e)) {
            for element in elements {
                self.remove(kind, element);
            }
        } else {
            for element in elements {
                self.add(kind, element);
            }
        }
    }

    /// Keeps only the picked elements whose points all pass `keep` (after an edit removed
    /// points from the model).
    pub fn retain_points(&mut self, keep: impl Fn(VertexId) -> bool) {
        for set in &mut self.explicit {
            set.retain(|element| element.iter().all(|p| keep(*p)));
        }
        self.control_points
            .retain(|point| point.edge.iter().all(|p| keep(*p)));
        self.update_points();
    }

    /// Puts `map(p)` in place of every point `p` of the picked elements (after points were
    /// merged into others): a picked element stays picked, now on the points it went to.
    pub fn map_points(&mut self, map: impl Fn(VertexId) -> VertexId) {
        for set in &mut self.explicit {
            *set = set
                .iter()
                .map(|element| element_key(&element.iter().map(|p| map(*p)).collect::<Vec<_>>()))
                .collect();
        }
        self.control_points = self
            .control_points
            .iter()
            .map(|point| ControlPoint::new(map(point.edge[0]), map(point.edge[1]), point.index))
            .filter(|point| point.edge[0] != point.edge[1])
            .collect();
        self.update_points();
    }

    /// `Shift+I`: picks the implied elements of `kind` (`all`), making them explicit.
    pub fn make_explicit(&mut self, kind: ElementKind, all: &[Vec<VertexId>]) {
        let implied: Vec<&Vec<VertexId>> =
            all.iter().filter(|e| self.is_implied(kind, e)).collect();
        for element in implied {
            self.add(kind, element);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &[u64]) -> Vec<VertexId> {
        values.iter().map(|v| VertexId(*v)).collect()
    }

    /// The six faces of a cube with corners 0..7 (bottom 0-3, top 4-7).
    fn cube_faces() -> Vec<Vec<VertexId>> {
        [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ]
        .iter()
        .map(|f| ids(f))
        .collect()
    }

    #[test]
    fn picks_keep_their_order_across_kinds_and_forget_what_left() {
        let mut selection = Selection::default();
        let (a, b, c) = (ids(&[1, 2]), ids(&[0]), ids(&[3, 4]));
        selection.add(ElementKind::Line, &a);
        selection.add(ElementKind::Point, &b);
        selection.add(ElementKind::Line, &c);
        let kinds = [ElementKind::Point, ElementKind::Line];
        let order: Vec<Vec<VertexId>> = selection
            .in_pick_order(&kinds)
            .into_iter()
            .map(|(_, key)| key)
            .collect();
        assert_eq!(order, vec![a.clone(), b.clone(), c.clone()]);
        selection.remove(ElementKind::Line, &a);
        selection.add(ElementKind::Line, &a);
        assert_eq!(
            selection.in_pick_order(&kinds).last().unwrap().1,
            a,
            "picked again, so picked last"
        );
        let mut other = Selection::default();
        other.add(ElementKind::Line, &c);
        other.add(ElementKind::Line, &a);
        other.add(ElementKind::Point, &b);
        assert_eq!(selection, other, "the order is a memory, not the selection");
    }

    #[test]
    fn control_points_are_picked_toggled_and_follow_their_edge_points() {
        let mut selection = Selection::default();
        let point = ControlPoint::new(VertexId(5), VertexId(2), 1);
        assert_eq!(point.edge, [VertexId(2), VertexId(5)]);
        selection.replace_control_points(&[point]);
        assert!(!selection.is_empty() && selection.points().is_empty());
        selection.toggle_control_point(point);
        assert!(selection.is_empty());
        selection.add(ElementKind::Line, &ids(&[2, 5]));
        selection.add_control_point(point);
        selection.map_points(|p| if p == VertexId(5) { VertexId(7) } else { p });
        assert!(selection.contains_control_point(&ControlPoint::new(VertexId(2), VertexId(7), 1)));
        selection.retain_points(|p| p != VertexId(7));
        assert!(selection.control_points().is_empty());
        selection.add_control_point(point);
        selection.replace(ElementKind::Point, &ids(&[1]));
        assert!(
            selection.control_points().is_empty(),
            "a plain click replaces them"
        );
    }

    #[test]
    fn two_opposite_faces_imply_the_side_faces_without_picking_them() {
        let faces = cube_faces();
        let mut selection = Selection::default();
        selection.add(ElementKind::Face, &faces[0]);
        selection.add(ElementKind::Face, &faces[1]);
        assert_eq!(selection.points().len(), 8);
        assert_eq!(
            selection.explicit(ElementKind::Face).len(),
            2,
            "patch tools see two"
        );
        assert!(selection.is_covered(ElementKind::Face, &faces[1]));
        assert!(
            selection.is_implied(ElementKind::Face, &faces[2]),
            "the sides are implied"
        );
        assert!(
            selection.is_covered(ElementKind::Line, &ids(&[0, 1])),
            "a line of a picked face"
        );
        assert!(
            selection.is_implied(ElementKind::Line, &ids(&[0, 4])),
            "a vertical line"
        );
        selection.make_explicit(ElementKind::Face, &faces);
        assert_eq!(
            selection.explicit(ElementKind::Face).len(),
            6,
            "Shift+I picks them"
        );
    }

    #[test]
    fn removing_a_point_drops_the_picked_elements_that_need_it() {
        let faces = cube_faces();
        let mut selection = Selection::default();
        selection.add(ElementKind::Face, &faces[0]);
        selection.add(ElementKind::Point, &ids(&[9]));
        selection.toggle(ElementKind::Point, &ids(&[2]));
        assert!(selection.explicit(ElementKind::Face).is_empty());
        assert_eq!(selection.points().len(), 1, "only the loose point is left");
        assert!(selection.contains(VertexId(9)));
    }

    #[test]
    fn shift_click_takes_a_picked_element_out_and_picks_an_implied_one() {
        let faces = cube_faces();
        let mut selection = Selection::default();
        selection.replace_all(ElementKind::Face, &faces[..2]);
        selection.toggle(ElementKind::Face, &faces[2]);
        assert!(
            selection
                .explicit(ElementKind::Face)
                .contains(&element_key(&faces[2]))
        );
        selection.toggle(ElementKind::Face, &faces[0]);
        assert!(
            !selection
                .explicit(ElementKind::Face)
                .contains(&element_key(&faces[0]))
        );
        assert_eq!(
            selection.points().len(),
            6,
            "top and side face still need 0, 1, 4, 5, 6, 7"
        );
    }

    #[test]
    fn a_toggling_box_flips_each_element_as_it_was_before() {
        let mut selection = Selection::default();
        selection.replace(ElementKind::Line, &ids(&[1, 2]));
        selection.apply_box(
            BoxMode::Toggle,
            ElementKind::Line,
            &[ids(&[1, 2]), ids(&[2, 3])],
        );
        assert_eq!(
            selection
                .explicit(ElementKind::Line)
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            [ids(&[2, 3])]
        );
    }

    #[test]
    fn all_none_and_invert_work_within_a_kind() {
        let points: Vec<Vec<VertexId>> = (1..=4).map(|p| ids(&[p])).collect();
        let mut selection = Selection::default();
        selection.replace(ElementKind::Point, &ids(&[2]));
        selection.invert(ElementKind::Point, &points);
        assert_eq!(
            selection.points().iter().copied().collect::<Vec<_>>(),
            ids(&[1, 3, 4])
        );
        selection.select_all(ElementKind::Point, &points);
        assert_eq!(selection.points().len(), 4);
        selection.clear();
        assert!(selection.is_empty());
    }
}
