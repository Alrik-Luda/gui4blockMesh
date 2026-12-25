//! The user documentation generated from the help texts.
//!
//! Four pages per language are written from `crates/text_src` by the tests here, into the
//! language's folder of `docs/user` (`docs/user/en`, `docs/user/de`), the way `keys.md` is
//! written from the keymap:
//!
//! - `tools.md`: per section of [`SECTIONS`], the first paragraph of each window's body,
//!   a table of the section's commands (label, keys, tip), what its tools need and its
//!   pictures;
//! - `reference.md`: the full body of every window and command, in the same order;
//! - `glossary.md`: every glossary entry, by title;
//! - `reports.md`: every report explanation, by family.
//!
//! Help links become markdown links to the page and anchor that hold their target, and a
//! command link without words becomes the command's label and default key, as the Help
//! window shows it. Run with `GUI4BLOCKMESH_UPDATE_DOCS=1` to rewrite the pages; otherwise
//! the tests fail when a page is out of date. Further tests check that the outline covers
//! every window and command once, that every picture is used, and that the hand-written
//! pages link only to anchors that exist.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use text_src::{HelpId, HelpMessage, HelpPiece, LabelId, Language, help, labels};

use crate::input::keymap::Keymap;
use crate::input::shortcuts::{MENU_ENTRIES, MenuEntry};
use crate::ui::help::{report_family, report_family_label};

/// Set to `1` to rewrite the generated pages instead of checking them.
const UPDATE_VARIABLE: &str = "GUI4BLOCKMESH_UPDATE_DOCS";

/// The folder of the user documentation, relative to the package root.
const USER_DOCS: &str = "docs/user";

/// The family of the pictures' captions; they are looked up by the picture's name.
const CAPTIONS: &str = "labels.user_docs.picture";

/// The folder of the pictures, relative to [`USER_DOCS`].
const IMAGES: &str = "images";

/// The folders of the pictures in [`IMAGES`]: the tools' pictures, used by `tools.md` and
/// the getting-started page, and the workflows' step pictures, named
/// `<workflow>-<index>-<operation>.png`.
const IMAGE_FOLDERS: [&str; 2] = ["tools", "workflow"];

/// One section of `tools.md` and `reference.md`: its heading, then what fills it, in order.
struct Section {
    /// The heading.
    heading: LabelId,
    /// A sentence that opens a section with no window, as markdown.
    intro: Option<LabelId>,
    /// Window entries whose bodies open the section.
    windows: &'static [HelpId],
    /// The ids of the commands of the section (`view.fit`), in menu order.
    commands: &'static [&'static str],
    /// The pictures of the section, by file name without `.png`; each has its caption in
    /// `labels::user_docs::picture`, named alike with `_` for `-`.
    pictures: &'static [&'static str],
}

/// The outline of the generated pages.
const SECTIONS: &[Section] = &[
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_FILES,
        windows: &[
            help::welcome::WINDOW,
            help::file_dialog::WINDOW,
            help::file_dialog::CASE_CHOICE_WINDOW,
            help::export::WINDOW,
            help::recovery::WINDOW,
            help::history::WINDOW,
            help::step_tree::WINDOW,
            help::step_tree::STEP,
        ],
        commands: &[
            "file.new_dictionary",
            "file.open_dictionary",
            "file.open_case",
            "file.export",
            "file.close",
            "file.quit",
            "edit.undo",
            "edit.redo",
            "edit.history",
        ],
        pictures: &[
            "files-start-screen",
            "files-case-choice",
            "files-export",
            "files-history",
            "files-recovery",
            "step-tree",
            "step-tree-opened",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_VIEW,
        windows: &[
            help::viewport::WINDOW,
            help::view_gizmos::PANE_VIEW,
            help::legend::WINDOW,
        ],
        commands: &[
            "view.fit",
            "view.fit_all",
            "view.home",
            "view.zoom_in",
            "view.zoom_out",
            "view.front",
            "view.back",
            "view.right",
            "view.left",
            "view.top",
            "view.bottom",
            "view.work_plane_view",
            "view.turn_clockwise",
            "view.turn_counter_clockwise",
            "view.quad",
            "view.orthographic",
            "view.lock_rotation",
            "view.next_orbit_mode",
            "display.skeleton",
            "display.surface",
            "display.xray",
            "display.internal_faces",
            "display.divisions",
            "display.origin",
            "display.world_axes",
            "view.work_plane_off",
            "view.work_plane_xy",
            "view.work_plane_yz",
            "view.work_plane_zx",
            "view.work_plane_picked",
            "display.colour_by_region",
            "window.fullscreen",
            "window.view_cube",
            "window.axes",
            "window.view_ball",
            "window.controls_on_right",
            "window.transitions",
            "window.side_views_fixed",
        ],
        pictures: &[
            "view-opened",
            "view-quad",
            "view-quad-plane",
            "view-skeleton",
            "view-xray",
            "view-divisions",
            "view-colour-by-region",
            "view-ball",
        ],
    },
    Section {
        intro: Some(labels::user_docs::INTRO_SELECTING),
        heading: labels::user_docs::SECTION_SELECTING,
        windows: &[],
        commands: &[
            "selection.filter_auto",
            "selection.filter_points",
            "selection.filter_lines",
            "selection.filter_faces",
            "selection.filter_blocks",
            "tool.box",
            "tool.box_toggle",
            "tool.lasso",
            "tool.select",
            "selection.all",
            "selection.none",
            "selection.invert",
            "selection.make_explicit",
        ],
        pictures: &["select-faces", "select-implied", "select-box"],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_TRANSFORM,
        windows: &[help::tool_dialog::WINDOW],
        commands: &[
            "transform.move",
            "transform.rotate",
            "transform.scale",
            "transform.lock_x",
            "transform.lock_y",
            "transform.lock_z",
            "transform.lock_yz",
            "transform.lock_xz",
            "transform.lock_xy",
            "transform.local_coordinates",
            "transform.edit_pivot",
            "transform.dialog",
        ],
        pictures: &[
            "transform-move",
            "transform-move-apply",
            "transform-pivot",
            "transform-rotate-locked",
            "transform-scale",
            "transform-tool-dialog",
            "transform-snap",
            "transform-local",
        ],
    },
    Section {
        intro: Some(labels::user_docs::INTRO_CREATING),
        heading: labels::user_docs::SECTION_CREATING,
        windows: &[
            help::extrude::WINDOW,
            help::revolve::WINDOW,
            help::references::WINDOW,
        ],
        commands: &[
            "create.vertex",
            "create.edge",
            "create.face",
            "create.block",
            "create.extrude",
            "create.revolve",
            "mesh.reference_geometry",
            "mesh.snap_to_plane",
            "mesh.lock_to_plane",
            "create.join_automatically",
            "edit.delete",
        ],
        pictures: &[
            "create-block",
            "create-extrude",
            "create-revolve",
            "reference-geometry",
            "work-plane",
            "work-plane-view",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_EDITING,
        windows: &[
            help::edit_block::WINDOW,
            help::edit_face::WINDOW,
            help::edit_edge::WINDOW,
        ],
        commands: &[
            "mesh.edit_element",
            "create.edit_block",
            "mesh.edit_face",
            "mesh.edit_edge",
        ],
        pictures: &[
            "edit-block",
            "edit-block-pending",
            "edit-face",
            "edit-edge-arc",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_EDGES,
        windows: &[help::edge_shape::PROJECT_WINDOW],
        commands: &[
            "mesh.edge_straight",
            "mesh.edge_arc",
            "mesh.edge_spline",
            "mesh.edge_polyline",
            "mesh.edge_bspline",
            "mesh.edge_project",
            "mesh.edge_copy_shape",
        ],
        pictures: &[
            "edge-menu",
            "edge-spline",
            "edge-spline-shaped",
            "edge-arc-copy",
            "edge-arcs-copied",
            "edge-project",
            "edge-projected",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_RELATIONS,
        windows: &[help::relations::WINDOW, help::variables::WINDOW],
        commands: &[
            "mesh.relations",
            "mesh.variables",
            "mesh.lock",
            "mesh.unlock",
            "display.relation_marks",
        ],
        pictures: &[
            "relations-window",
            "relations-refused",
            "dimensions",
            "variables",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_PATCHES,
        windows: &[
            help::patch_editor::ASSIGN_PATCH_WINDOW,
            help::patch_editor::ASSIGN_REGION_WINDOW,
            help::patch_editor::WINDOW,
            help::patch_editor::NEW_GROUP_WINDOW,
            help::couples::WINDOW,
        ],
        commands: &[
            "mesh.assign_patch",
            "mesh.assign_region",
            "mesh.non_conformal_couples",
            "assign.assign",
            "assign.unassign",
            "assign.new",
        ],
        pictures: &[
            "patches-assign",
            "patches-assign-region",
            "patches-legend-menu",
            "patches-editor-cyclic",
            "patches-cyclic-mismatch",
            "patches-couples",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_TOOLS,
        windows: &[
            help::replicate::WINDOW,
            help::merge_points::WINDOW,
            help::subdivide::WINDOW,
            help::split::WINDOW,
            help::templates::WINDOW,
            help::templates::REORDER_WINDOW,
        ],
        commands: &[
            "mesh.mirror",
            "mesh.linear_pattern",
            "mesh.polar_pattern",
            "mesh.merge_points",
            "mesh.subdivide",
            "mesh.join_blocks",
            "mesh.split",
            "mesh.templates",
            "mesh.reorder_vertices",
            "mesh.reorder_vertices_advanced",
        ],
        pictures: &[
            "tools-replicate-polar",
            "tools-pattern-cells-differ",
            "tools-merge-points",
            "tools-subdivide",
            "tools-split",
            "tools-templates",
            "templates-inserted",
            "tools-reorder",
        ],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_GEOMETRY,
        windows: &[help::geometry::WINDOW],
        commands: &["display.geometry", "display.geometry_window"],
        pictures: &["geometry-window"],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_REPORTS,
        windows: &[help::reports::WINDOW],
        commands: &["window.reports"],
        pictures: &["reports-panel", "reports-focused"],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_SIDE_PANEL,
        windows: &[help::side_panel::WINDOW, help::inventory::WINDOW],
        commands: &["window.side_panel"],
        pictures: &["element-point", "inventory-by-type", "inventory-tree"],
    },
    Section {
        intro: None,
        heading: labels::user_docs::SECTION_PREFERENCES,
        windows: &[help::preferences::WINDOW],
        commands: &["edit.preferences"],
        pictures: &[
            "preferences",
            "preferences-navigation",
            "preferences-editing",
            "preferences-keys",
        ],
    },
    Section {
        intro: Some(labels::user_docs::INTRO_HELP),
        heading: labels::user_docs::SECTION_HELP,
        windows: &[],
        commands: &["help.show", "help.contents"],
        pictures: &["help-window", "help-report-explanation"],
    },
];

/// How a window option is named in the docs.
#[derive(Clone, Copy)]
enum Shown {
    /// By the label its control shows, so the docs say what the window says.
    Label(LabelId),
    /// By the `title:` of its help entry: for a control without a label of its own (a 🗑
    /// button, a handle in the view, a row of the legend).
    Title,
}

/// The options inside each window: its controls' help entries, in the order the window
/// shows them, each with the name it goes by.
const OPTIONS: &[(HelpId, &[(HelpId, Shown)])] = &[
    (
        help::welcome::WINDOW,
        &[
            (
                help::welcome::OPEN_DICTIONARY,
                Shown::Label(labels::welcome::OPEN_A_DICTIONARY),
            ),
            (
                help::welcome::OPEN_CASE,
                Shown::Label(labels::welcome::OPEN_A_CASE_FOLDER),
            ),
            (
                help::welcome::NEW_DICTIONARY,
                Shown::Label(labels::welcome::NEW_DICTIONARY),
            ),
            (
                help::welcome::NEW_FROM_TEMPLATE,
                Shown::Label(labels::welcome::NEW_FROM_TEMPLATE),
            ),
            (
                help::welcome::VIEW_CONSTANT_LATER,
                Shown::Label(labels::welcome::VIEW_MESH_FROM_CONSTANT),
            ),
            (
                help::welcome::REMOVE_RECENT,
                Shown::Label(labels::welcome::REMOVE_RECENT),
            ),
        ],
    ),
    (
        help::file_dialog::WINDOW,
        &[(
            help::file_dialog::PARENT_FOLDER,
            Shown::Label(labels::file_dialog::UP),
        )],
    ),
    (
        help::viewport::WINDOW,
        &[
            (help::view_gizmos::TURN_CLOCKWISE, Shown::Title),
            (help::view_gizmos::TURN_COUNTER_CLOCKWISE, Shown::Title),
        ],
    ),
    (
        help::legend::WINDOW,
        &[
            (help::legend::SELECT_PATCH_FACES, Shown::Title),
            (help::legend::SELECT_REGION, Shown::Title),
        ],
    ),
    (
        help::tool_dialog::WINDOW,
        &[
            (
                help::tool_dialog::PIVOT_TO_ORIGIN,
                Shown::Label(labels::tool_dialog::PIVOT_TO_ORIGIN),
            ),
            (
                help::tool_dialog::APPLY_TYPED,
                Shown::Label(labels::common::APPLY),
            ),
            (
                help::tool_dialog::LOCAL_COORDINATES,
                Shown::Label(labels::tool_dialog::LOCAL_COORDINATES),
            ),
            (
                help::tool_dialog::SNAP_TO_GEOMETRY,
                Shown::Label(labels::tool_dialog::TO_GEOMETRY_SURFACES),
            ),
        ],
    ),
    (
        help::inventory::WINDOW,
        &[
            (
                help::inventory::BY_TYPE,
                Shown::Label(labels::inventory::BY_TYPE),
            ),
            (
                help::inventory::BY_HIERARCHY,
                Shown::Label(labels::inventory::BY_HIERARCHY),
            ),
        ],
    ),
    (
        help::references::WINDOW,
        &[
            (help::references::KIND, Shown::Title),
            (
                help::references::METHOD,
                Shown::Label(labels::references::MADE_BY),
            ),
            (
                help::references::FLIP,
                Shown::Label(labels::references::FLIP),
            ),
            (
                help::references::NAME,
                Shown::Label(labels::references::NAME),
            ),
        ],
    ),
    (
        help::export::WINDOW,
        &[(
            help::export::LEAVE_COMMENTS_OUT,
            Shown::Label(labels::export::LEAVE_COMMENTS_OUT),
        )],
    ),
    (
        help::step_tree::WINDOW,
        &[
            (
                help::step_tree::AS_TREE,
                Shown::Label(labels::step_tree::AS_TREE),
            ),
            (
                help::step_tree::AS_LIST,
                Shown::Label(labels::step_tree::AS_LIST),
            ),
            (
                help::step_tree::OPENED_FILE,
                Shown::Label(labels::step_tree::OPENED_FILE),
            ),
        ],
    ),
    (
        help::step_tree::STEP,
        &[
            (
                help::step_tree::BY_OR_TO,
                Shown::Label(labels::step_tree::BY),
            ),
            (
                help::step_tree::ANCHORED,
                Shown::Label(labels::step_tree::ANCHORED),
            ),
        ],
    ),
    (
        help::revolve::WINDOW,
        &[
            (
                help::revolve::SEGMENTS,
                Shown::Label(labels::revolve::SEGMENTS),
            ),
            (
                help::revolve::CELLS_PER_SEGMENT,
                Shown::Label(labels::revolve::CELLS_PER_SEGMENT),
            ),
        ],
    ),
    (
        help::extrude::WINDOW,
        &[
            (help::extrude::DEPTH, Shown::Label(labels::extrude::DEPTH)),
            (
                help::extrude::CELLS_ALONG,
                Shown::Label(labels::extrude::CELLS_ALONG),
            ),
        ],
    ),
    (
        help::edit_block::WINDOW,
        &[
            (
                help::edit_block::RATIO,
                Shown::Label(labels::edit_block::RATIO),
            ),
            (
                help::edit_block::PRESET_START,
                Shown::Label(labels::edit_block::AT_START),
            ),
            (
                help::edit_block::PRESET_BOTH,
                Shown::Label(labels::edit_block::AT_BOTH),
            ),
            (
                help::edit_block::PRESET_END,
                Shown::Label(labels::edit_block::AT_END),
            ),
            (
                help::edit_block::SEGMENT_LENGTH,
                Shown::Label(labels::edit_block::LENGTH),
            ),
            (
                help::edit_block::SEGMENT_CELLS,
                Shown::Label(labels::edit_block::CELLS),
            ),
            (
                help::edit_block::SEGMENT_ADD,
                Shown::Label(labels::edit_block::SEGMENT),
            ),
            (
                help::edit_block::PREVIEW,
                Shown::Label(labels::edit_block::PREVIEW_IN_THE_VIEW),
            ),
            (help::edit_block::SEGMENT_REMOVE, Shown::Title),
            (
                help::edit_block::EDGE_GRADING,
                Shown::Label(labels::edit_block::EDGE_GRADING),
            ),
            (
                help::edit_block::EDGE_BY_EDGE,
                Shown::Label(labels::edit_block::EDGE_BY_EDGE),
            ),
            (help::edit_block::CELLS_BELONG_TO_DIRECTION, Shown::Title),
            (
                help::edit_block::REGION,
                Shown::Label(labels::edit_block::REGION),
            ),
            (help::edit_block::REGION_PICK, Shown::Title),
        ],
    ),
    (
        help::edit_edge::WINDOW,
        &[
            (help::edge_shape::SET_RADIUS, Shown::Title),
            (help::edge_shape::FLIP_ARC, Shown::Title),
            (
                help::edge_shape::ADD_POINT,
                Shown::Label(labels::edit_edge::POINT),
            ),
            (help::edge_shape::REMOVE_POINT, Shown::Title),
            (help::edge_shape::SPREAD_POINTS, Shown::Title),
            (help::edit_edge::ARROW, Shown::Title),
            (help::edit_edge::FLIP, Shown::Title),
            (
                help::edit_edge::EDIT_BLOCK,
                Shown::Label(labels::edit_edge::EDIT_BLOCK),
            ),
        ],
    ),
    (
        help::variables::WINDOW,
        &[
            (help::variables::NAME, Shown::Label(labels::variables::NAME)),
            (
                help::variables::EXPRESSION,
                Shown::Label(labels::variables::EXPRESSION),
            ),
            (
                help::variables::REMOVE,
                Shown::Label(labels::common::REMOVE),
            ),
        ],
    ),
    (
        help::relations::WINDOW,
        &[
            (
                help::relations::ANCHOR_POINTS,
                Shown::Label(labels::relations::ANCHOR_POINTS),
            ),
            (help::relations::FREEDOM, Shown::Title),
            (
                help::relations::OVER_DEFINED,
                Shown::Label(labels::relations::OVER_DEFINED),
            ),
            (help::relations::FOLLOWERS_FREE, Shown::Title),
            (help::relations::SWAP, Shown::Label(labels::relations::SWAP)),
            (
                help::relations::FLIP_TANGENT_SMOOTH,
                Shown::Label(labels::common::FLIP),
            ),
            (
                help::relations::FLIP_TANGENT_CUSP,
                Shown::Label(labels::common::FLIP),
            ),
            (
                help::relations::FLIP_START_TO_START,
                Shown::Label(labels::common::FLIP),
            ),
            (
                help::relations::FLIP_START_TO_END,
                Shown::Label(labels::common::FLIP),
            ),
        ],
    ),
    (
        help::patch_editor::WINDOW,
        &[
            (
                help::patch_editor::TYPE_PATCH,
                Shown::Label(labels::patch_editor::PATCH),
            ),
            (
                help::patch_editor::TYPE_WALL,
                Shown::Label(labels::patch_editor::WALL),
            ),
            (
                help::patch_editor::TYPE_EMPTY,
                Shown::Label(labels::patch_editor::EMPTY),
            ),
            (help::patch_editor::TYPE_SYMMETRY_PLANE, Shown::Title),
            (
                help::patch_editor::TYPE_SYMMETRY,
                Shown::Label(labels::patch_editor::SYMMETRY),
            ),
            (
                help::patch_editor::TYPE_WEDGE,
                Shown::Label(labels::patch_editor::WEDGE),
            ),
            (
                help::patch_editor::TYPE_CYCLIC,
                Shown::Label(labels::patch_editor::CYCLIC),
            ),
            (help::patch_editor::TYPE_CYCLIC_SLIP, Shown::Title),
            (
                help::patch_editor::TYPE_MAPPED,
                Shown::Label(labels::patch_editor::MAPPED),
            ),
            (help::patch_editor::TYPE_MAPPED_WALL, Shown::Title),
            (help::patch_editor::TYPE_MAPPED_INTERNAL, Shown::Title),
            (help::patch_editor::TYPE_MAPPED_EXTRUDED_WALL, Shown::Title),
            (
                help::patch_editor::TYPE_OTHER,
                Shown::Label(labels::patch_editor::OTHER),
            ),
            (
                help::patch_editor::COUPLE_BOTH_SIDES,
                Shown::Label(labels::patches::COUPLE_BOTH_SIDES),
            ),
            (
                help::patch_editor::WORK_OUT,
                Shown::Label(labels::patch_editor::WORK_OUT_FROM_GEOMETRY),
            ),
            (
                help::patch_editor::NEIGHBOUR_REGION,
                Shown::Label(labels::patch_editor::REGION),
            ),
        ],
    ),
    (
        help::couples::WINDOW,
        &[(help::couples::NAME, Shown::Label(labels::common::NAME))],
    ),
    (
        help::replicate::WINDOW,
        &[
            (help::replicate::DIRECTION_HANDLE, Shown::Title),
            (
                help::replicate::ONE_INSTANCE,
                Shown::Label(labels::replicate::ONE_INSTANCE_APART),
            ),
            (
                help::replicate::FULL_ROTATION,
                Shown::Label(labels::replicate::FULL_ROTATION),
            ),
            (
                help::replicate::ANGLE_BETWEEN,
                Shown::Label(labels::replicate::ANGLE_BETWEEN_COPIES),
            ),
            (
                help::replicate::ANGLE_TO_LAST,
                Shown::Label(labels::replicate::ANGLE_TO_LAST_COPY),
            ),
            (
                help::replicate::PICK_AXIS,
                Shown::Label(labels::replicate::PICK_AXIS),
            ),
            (
                help::replicate::ADAPT_COPY,
                Shown::Label(labels::replicate::ADAPT_COPY),
            ),
            (
                help::replicate::ADAPT_EXISTING,
                Shown::Label(labels::replicate::ADAPT_EXISTING),
            ),
            (
                help::replicate::THIN_WALL,
                Shown::Label(labels::replicate::THIN_WALL),
            ),
        ],
    ),
    (
        help::split::WINDOW,
        &[
            (help::split::PLANE_HANDLE, Shown::Title),
            (
                help::split::PAIR_UNCOUPLED,
                Shown::Label(labels::split::UNCOUPLED_PATCH),
            ),
            (
                help::split::PAIR_CYCLIC,
                Shown::Label(labels::split::COUPLED_CYCLIC),
            ),
            (
                help::split::PAIR_MAPPED_WALLS,
                Shown::Label(labels::split::BAFFLE_COUPLED_WALLS_MAPPEDWALL),
            ),
            (
                help::split::PAIR_WALLS,
                Shown::Label(labels::split::BAFFLE_PLAIN_WALLS_WALL),
            ),
            (
                help::split::PAIR_NON_CONFORMAL,
                Shown::Label(labels::split::NON_CONFORMAL_COUPLE_AFTER_BLOCKMESH),
            ),
        ],
    ),
    (
        help::templates::WINDOW,
        &[
            (
                help::templates::CREATE_NEW,
                Shown::Label(labels::templates::CREATE),
            ),
            (
                help::templates::INSERT,
                Shown::Label(labels::templates::INSERT),
            ),
        ],
    ),
    (
        help::geometry::WINDOW,
        &[(
            help::geometry::ADD_SURFACE_FILE,
            Shown::Label(labels::geometry::ADD_SURFACE_FILE),
        )],
    ),
    (
        help::reports::WINDOW,
        &[
            (help::reports::FILTER_SEVERITY, Shown::Title),
            (help::reports::SHOW_SUBJECT, Shown::Title),
            (help::reports::DISMISS, Shown::Title),
            (help::reports::SHOW_DISMISSED, Shown::Title),
            (help::reports::CLOSE_NOTICE, Shown::Title),
            (help::status_bar::SHOW_REPORTS, Shown::Title),
            (help::status_bar::UNITS, Shown::Title),
            (help::status_bar::UP_AXIS, Shown::Title),
        ],
    ),
    (
        help::preferences::WINDOW,
        &[
            (
                help::preferences::APPLY_AS_DEFAULT,
                Shown::Label(labels::preferences::APPLY_AS_DEFAULT),
            ),
            (
                help::preferences::USE_DEFAULTS,
                Shown::Label(labels::preferences::USE_DEFAULTS),
            ),
            (help::preferences::SOURCE_MARK_OWN, Shown::Title),
            (help::preferences::SOURCE_MARK_OWN_SAME, Shown::Title),
            (help::preferences::SOURCE_MARK_DEFAULT, Shown::Title),
            (
                help::preferences::DISPLAY_UNIT,
                Shown::Label(labels::preferences::DISPLAY_UNIT),
            ),
            (
                help::preferences::WRITE_BACK_UNIT,
                Shown::Label(labels::preferences::WRITE_BACK_UNIT),
            ),
            (
                help::preferences::SIGNIFICANT_DIGITS,
                Shown::Label(labels::preferences::SIGNIFICANT_DIGITS),
            ),
            (
                help::preferences::VARIABLES_ON_EXPORT,
                Shown::Label(labels::preferences::VARIABLES_ON_EXPORT),
            ),
            (
                help::preferences::COMMENTS_ON_EXPORT,
                Shown::Label(labels::preferences::COMMENTS_ON_EXPORT),
            ),
            (
                help::preferences::INTERFACE_SIZE,
                Shown::Label(labels::preferences::INTERFACE_SIZE),
            ),
            (
                help::preferences::GIZMO_SIZE,
                Shown::Label(labels::preferences::GIZMO_SIZE),
            ),
            (
                help::preferences::CLOSE_AUTOMATICALLY,
                Shown::Label(labels::preferences::CLOSE_FACES_AND_BLOCKS),
            ),
            (
                help::preferences::MERGE_COINCIDENT_POINTS,
                Shown::Label(labels::preferences::MERGE_COINCIDENT_POINTS),
            ),
            (
                help::preferences::ANCHOR_PLACED_POINTS,
                Shown::Label(labels::preferences::ANCHOR_PLACED_POINTS),
            ),
            (
                help::preferences::CHECK_WHILE_DRAGGING,
                Shown::Label(labels::preferences::CHECK_WHILE_DRAGGING),
            ),
            (
                help::preferences::TYPED_TOOL_VALUES,
                Shown::Label(labels::preferences::TYPED_TOOL_VALUES),
            ),
            (
                help::preferences::CELLS_OF_NEW_BLOCK,
                Shown::Label(labels::preferences::CELLS_OF_NEW_BLOCK),
            ),
            (
                help::preferences::RELATION_CONFLICTS,
                Shown::Label(labels::preferences::EDITS_THAT_CONFLICT_WITH_RELATIONS),
            ),
            (
                help::preferences::FACE_ASPECT_RATIO_LIMIT,
                Shown::Label(labels::preferences::FACE_ASPECT_RATIO_LIMIT),
            ),
            (
                help::preferences::FACE_CORNER_ANGLE_LIMIT,
                Shown::Label(labels::preferences::FACE_CORNER_ANGLE_LIMIT),
            ),
            (
                help::key_bindings::RESET_ALL,
                Shown::Label(labels::key_bindings::RESET_ALL),
            ),
            (help::key_bindings::CAPTURE_KEY, Shown::Title),
            (
                help::key_bindings::NO_KEY,
                Shown::Label(labels::common::NONE_2),
            ),
            (
                help::key_bindings::RESET_KEY,
                Shown::Label(labels::key_bindings::RESET),
            ),
        ],
    ),
];

/// Help entries without a body that are not options of a window: marks drawn in the view,
/// reasons a control is disabled, and texts that need values to read.
const NOT_OPTIONS: &[HelpId] = &[
    // A checkbox whose text counts the variables; the window's text describes it.
    help::export::EVALUATE_EXPRESSIONS,
    // The tip of a field given by an expression; the Variables window's text describes it.
    help::variables::BOUND_FIELD,
    // A kind of the opened file's steps, named after what the file has.
    help::step_tree::OPENED_KIND,
    help::common::LATER,
    help::side_panel::CLOSE,
    help::edit_block::STEEP_GRADING,
    help::edit_block::SEGMENT_NO_CELLS,
    help::patch_editor::WORK_OUT_DISABLED,
    help::subdivide::CUT_NEEDS_EDGE,
    help::relations::NAMED_KIND_TAKES,
    help::relations::FACE_TANGENT,
    help::relations::FACE_COLLINEAR,
    help::relations::MARK_ANCHORED,
    help::relations::MARK_RELATION,
    help::relations::MARK_RELATION_STAYS,
    help::relations::MARK_RELATION_FOLLOWS,
    help::relations::MARK_RELATION_FOLLOWS_FREEDOM,
    help::relations::MARK_LOCK,
    help::relations::MARK_LOCK_IN_PLACE,
    help::relations::DIMENSION_VALUE,
    help::view_gizmos::LOOK_FROM,
];

/// A generated page, which decides how links are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// `tools.md`.
    Tools,
    /// `reference.md`.
    Reference,
    /// `glossary.md`.
    Glossary,
    /// `reports.md`.
    Reports,
}

impl Page {
    /// Every generated page.
    const ALL: [Page; 4] = [Page::Tools, Page::Reference, Page::Glossary, Page::Reports];

    /// Its file name in a language folder of `docs/user`.
    fn file_name(self) -> &'static str {
        match self {
            Page::Tools => "tools.md",
            Page::Reference => "reference.md",
            Page::Glossary => "glossary.md",
            Page::Reports => "reports.md",
        }
    }

    /// Its text in `lang`, as generated now.
    fn text(self, lang: Language) -> String {
        match self {
            Page::Tools => tools_page(lang),
            Page::Reference => reference_page(lang),
            Page::Glossary => glossary_page(lang),
            Page::Reports => reports_page(lang),
        }
    }
}

/// Where a piece of text goes: the page, which decides how links are written, and the
/// language it is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Here {
    /// The page.
    page: Page,
    /// The language of the page.
    lang: Language,
}

/// The path of `file` in the user docs.
fn user_docs_path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(USER_DOCS)
        .join(file)
}

/// The path of `file` among the pages in `lang`, which live in a folder named by its code
/// (`docs/user/en`, `docs/user/de`).
fn language_path(file: &str, lang: Language) -> PathBuf {
    user_docs_path(lang.code()).join(file)
}

/// The pictures as a page links them, from its language folder: every language shows the
/// English pictures until it has screenshots of its own.
fn images_link() -> String {
    format!("../{IMAGES}")
}

/// The menu entry of the command with id `id` (`view.fit`).
fn command_entry(id: &str) -> &'static MenuEntry {
    MENU_ENTRIES
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("no command `{id}`"))
}

/// The anchor of a help entry: its key without `help.`, dots as dashes
/// (`command-view-fit`, `glossary-block`, `edit_block-window`).
fn anchor_of(id: HelpId) -> String {
    id.key()
        .strip_prefix("help.")
        .unwrap_or(id.key())
        .replace('.', "-")
}

/// The body of `id` with no values filled in, if it has one. The texts hold one paragraph
/// (or list item) per line.
fn body_of(id: HelpId, lang: Language) -> Option<String> {
    HelpMessage::new(id).full_in(lang)
}

/// A body as markdown on `here`: its paragraphs separated by blank lines.
fn body_markdown(body: &str, here: Here) -> String {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| markdown(line, here))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The page that shows `id` in full, if any: widgets without a body have none.
fn page_of(id: HelpId) -> Option<Page> {
    let key = id.key();
    if key.starts_with("help.glossary.") {
        Some(Page::Glossary)
    } else if key.starts_with("help.report.") {
        Some(Page::Reports)
    } else if key.starts_with("help.command.") || body_of(id, Language::English).is_some() {
        Some(Page::Reference)
    } else {
        None
    }
}

/// A markdown link from `here` to the entry `id`, shown as `words`; the words alone where
/// no page shows the entry.
fn link_to(id: HelpId, words: &str, here: Here) -> String {
    match page_of(id) {
        Some(page) if page == here.page => format!("[{words}](#{})", anchor_of(id)),
        Some(page) => format!("[{words}]({}#{})", page.file_name(), anchor_of(id)),
        None => words.to_string(),
    }
}

/// The default keys of `entry`, as code, joined; empty if it has none.
fn keys_text(entry: &MenuEntry) -> String {
    Keymap::default()
        .keys_of(entry.action)
        .map(|chord| format!("`{}`", chord.to_text()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The words of a command link without words: its label, linked, and its first key.
fn command_link(id: HelpId, here: Here) -> String {
    let Some(entry) = MenuEntry::of_help(id) else {
        return text_src::tip_in(id, here.lang).to_string();
    };
    let label = text_src::label_in(entry.menu_path.1, here.lang);
    let first_key = Keymap::default()
        .keys_of(entry.action)
        .next()
        .map(|chord| chord.to_text());
    let link = link_to(id, label, here);
    match first_key {
        Some(key) => format!("{link} (`{key}`)"),
        None => link,
    }
}

/// A hint or body as markdown on `here`: links as markdown links.
fn markdown(text: &str, here: Here) -> String {
    text_src::help_pieces(text)
        .into_iter()
        .map(|piece| match piece {
            HelpPiece::Words(words) => words.to_string(),
            HelpPiece::Link {
                target,
                words: Some(words),
            } => link_to(target, words, here),
            HelpPiece::Link {
                target,
                words: None,
            } => command_link(target, here),
        })
        .collect()
}

/// An anchor line for `id`, to stand before its heading.
fn anchor_line(id: HelpId) -> String {
    format!("<a id=\"{}\"></a>\n", anchor_of(id))
}

/// The heading of a window entry: its title.
fn window_title(id: HelpId, lang: Language) -> &'static str {
    text_src::title_in(id, lang).unwrap_or_else(|| panic!("the window `{}` has no title", id.key()))
}

/// The start of every generated page: title, version, the note that it is generated, and
/// its introduction.
fn page_start(title: LabelId, intro: LabelId, lang: Language) -> String {
    format!(
        "# {title}\n\n_{generated_for} {version}_\n\n\
         <!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.\n\
         Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->\n\n\
         {intro}\n",
        title = text_src::label_in(title, lang),
        generated_for = text_src::label_in(labels::user_docs::GENERATED_FOR, lang),
        version = env!("CARGO_PKG_VERSION"),
        intro = text_src::label_in(intro, lang),
    )
}

/// `tools.md`: per section, the opening of each window's body, the commands as a table, and
/// the pictures.
fn tools_page(lang: Language) -> String {
    let here = Here {
        page: Page::Tools,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::TOOLS_TITLE,
        labels::user_docs::TOOLS_INTRO,
        lang,
    );
    for section in SECTIONS {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(section.heading, lang)
        ));
        if let Some(intro) = section.intro {
            text.push_str(&format!("\n{}\n", text_src::label_in(intro, lang)));
        }
        for &window in section.windows {
            let body = body_of(window, lang).expect("a window in the outline has a body");
            let opening = body.lines().next().unwrap_or_default();
            text.push_str(&format!(
                "\n### {}\n\n{} {}\n",
                window_title(window, lang),
                markdown(opening, here),
                link_to(
                    window,
                    text_src::label_in(labels::user_docs::MORE, lang),
                    here
                ),
            ));
            text.push_str(&options_list(window, here));
        }
        if !section.commands.is_empty() {
            text.push_str(&format!(
                "\n### {}\n",
                text_src::label_in(labels::user_docs::COMMANDS, lang)
            ));
            text.push_str(&format!(
                "\n| {} | {} | {} |\n|---|---|---|\n",
                text_src::label_in(labels::user_docs::COMMAND, lang),
                text_src::label_in(labels::user_docs::KEYS, lang),
                text_src::label_in(labels::user_docs::DOES, lang),
            ));
            for &command in section.commands {
                let entry = command_entry(command);
                let id = entry.help_id();
                let keys = keys_text(entry);
                text.push_str(&format!(
                    "| {} | {} | {} |\n",
                    link_to(id, &menu_name(entry, lang), here).replace('|', "\\|"),
                    if keys.is_empty() {
                        "–".to_string()
                    } else {
                        keys
                    },
                    text_src::tip_in(id, lang).replace('|', "\\|"),
                ));
            }
        }
        text.push_str(&needs_table(section, here));
        for &picture in section.pictures {
            text.push_str(&format!(
                "\n![{}]({}/tools/{picture}.png)\n",
                caption_of(picture, lang),
                images_link(),
            ));
        }
    }
    text
}

/// What each tool of `section` needs, as a table under a subheading; nothing if none says so.
fn needs_table(section: &Section, here: Here) -> String {
    let lang = here.lang;
    let windows = (section.windows.iter()).map(|id| (*id, window_title(*id, lang).to_string()));
    let commands = section.commands.iter().map(|command| {
        let entry = command_entry(command);
        (entry.help_id(), menu_name(entry, lang))
    });
    let rows: Vec<String> = (windows.chain(commands))
        .filter_map(|(id, name)| {
            let needs = markdown(text_src::needs_in(id, lang)?, here).replace('|', "\\|");
            Some(format!("| {} | {needs} |\n", link_to(id, &name, here)))
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let label = |id: LabelId| text_src::label_in(id, lang);
    format!(
        "\n### {}\n\n| {} | {} |\n|---|---|\n{}",
        label(labels::user_docs::NEEDS_HEADING),
        label(labels::user_docs::TOOL),
        label(labels::user_docs::NEEDS),
        rows.concat()
    )
}

/// The needs of `id` as a paragraph of the reference, or nothing.
fn needs_paragraph(id: HelpId, here: Here) -> String {
    text_src::needs_in(id, here.lang).map_or_else(String::new, |needs| {
        let name = text_src::label_in(labels::user_docs::NEEDS, here.lang);
        format!("\n**{name}:** {}\n", markdown(needs, here))
    })
}

/// The options of `window` as an indented list under a subheading, or nothing if it has none:
/// each control by its name, its tip, and its hint below it.
fn options_list(window: HelpId, here: Here) -> String {
    let lang = here.lang;
    let Some((_, options)) = OPTIONS.iter().find(|(id, _)| *id == window) else {
        return String::new();
    };
    let mut text = format!(
        "\n#### {}\n\n",
        text_src::label_in(labels::user_docs::OPTIONS, lang)
    );
    for &(option, shown) in *options {
        let name = match shown {
            Shown::Label(label) => text_src::label_in(label, lang),
            Shown::Title => text_src::title_in(option, lang)
                .unwrap_or_else(|| panic!("the option `{}` has no title", option.key())),
        };
        let name = name.trim_end_matches(':').trim();
        text.push_str(&format!(
            "- **{name}**: {}\n",
            markdown(text_src::tip_in(option, lang), here)
        ));
        if let Some(hint) = text_src::hint_in(option, lang) {
            text.push_str(&format!("\n  {}\n\n", markdown(hint, here)));
        }
    }
    format!("{}\n", text.trim_end())
}

/// The name of a command as its menu shows it: the submenu first, and "keys only" for a
/// command with no menu item.
fn menu_name(entry: &MenuEntry, lang: Language) -> String {
    let mut name = match entry.submenu {
        Some(submenu) => format!(
            "{} > {}",
            text_src::label_in(submenu, lang),
            text_src::label_in(entry.menu_path.1, lang)
        ),
        None => text_src::label_in(entry.menu_path.1, lang).to_string(),
    };
    if !entry.is_listed {
        name.push_str(&format!(
            " ({})",
            text_src::label_in(labels::user_docs::KEYS_ONLY, lang)
        ));
    }
    name
}

/// The caption of `picture`, from `labels::user_docs`.
fn caption_of(picture: &str, lang: Language) -> &'static str {
    let key = format!("{CAPTIONS}.{}", picture.replace('-', "_"));
    let id = LabelId::from_key(&key).unwrap_or_else(|| panic!("no caption `{key}`"));
    text_src::label_in(id, lang)
}

/// `reference.md`: every window and command in full, in the order of the sections.
fn reference_page(lang: Language) -> String {
    let here = Here {
        page: Page::Reference,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::REFERENCE_TITLE,
        labels::user_docs::REFERENCE_INTRO,
        lang,
    );
    for section in SECTIONS {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(section.heading, lang)
        ));
        for &window in section.windows {
            text.push_str(&format!(
                "\n{}### {}\n\n_{}_\n\n{}\n",
                anchor_line(window),
                window_title(window, lang),
                text_src::tip_in(window, lang),
                body_markdown(&body_of(window, lang).expect("a body"), here),
            ));
            text.push_str(&needs_paragraph(window, here));
        }
        for &command in section.commands {
            let entry = command_entry(command);
            let id = entry.help_id();
            let keys = keys_text(entry);
            let menu = format!(
                "{}: {} > {}",
                text_src::label_in(labels::user_docs::MENU_LINE, lang),
                text_src::label_in(entry.menu_path.0, lang),
                menu_name(entry, lang),
            );
            let place = if keys.is_empty() {
                menu
            } else {
                format!(
                    "{menu} · {}: {keys}",
                    text_src::label_in(labels::user_docs::KEYS, lang)
                )
            };
            text.push_str(&format!(
                "\n{}### {}\n\n_{}_ \\\n{place}\n\n{}\n",
                anchor_line(id),
                text_src::label_in(entry.menu_path.1, lang),
                text_src::tip_in(id, lang),
                body_markdown(&body_of(id, lang).expect("every command has a body"), here),
            ));
            text.push_str(&needs_paragraph(id, here));
        }
    }
    text
}

/// `glossary.md`: every glossary entry, alphabetically by title.
fn glossary_page(lang: Language) -> String {
    let here = Here {
        page: Page::Glossary,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::GLOSSARY_TITLE,
        labels::user_docs::GLOSSARY_INTRO,
        lang,
    );
    let mut terms: Vec<(&str, HelpId)> = HelpId::all_in("help.glossary")
        .into_iter()
        .map(|id| (text_src::title_in(id, lang).expect("a glossary title"), id))
        .collect();
    terms.sort_by_key(|(title, _)| title.to_lowercase());
    for (title, id) in terms {
        text.push_str(&format!(
            "\n{}## {title}\n\n_{}_\n\n{}\n",
            anchor_line(id),
            text_src::tip_in(id, lang),
            body_markdown(&body_of(id, lang).expect("a glossary body"), here),
        ));
    }
    text
}

/// `reports.md`: every report explanation, by family in the order of the Help window.
fn reports_page(lang: Language) -> String {
    let here = Here {
        page: Page::Reports,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::REPORTS_TITLE,
        labels::user_docs::REPORTS_INTRO,
        lang,
    );
    let explanations = HelpId::all_in("help.report");
    let mut families: Vec<&str> = explanations.iter().map(|id| report_family(*id)).collect();
    families.dedup();
    for family in families {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(report_family_label(family), lang)
        ));
        for &id in explanations
            .iter()
            .filter(|id| report_family(**id) == family)
        {
            let Some(body) = body_of(id, lang) else {
                continue;
            };
            text.push_str(&format!(
                "\n{}### {}\n\n{}\n",
                anchor_line(id),
                HelpMessage::new(id).tip_in(lang),
                body_markdown(&body, here),
            ));
        }
    }
    text
}

/// Every page of the user docs with its text: the generated ones as generated now (so the
/// checks don't depend on the order the tests run in), the others as on disk.
fn every_page(lang: Language) -> Vec<(String, String)> {
    let mut pages = Vec::new();
    let folder = language_path("", lang);
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e == "md") {
            continue;
        }
        let file = entry.file_name().to_string_lossy().to_string();
        let text = match Page::ALL.iter().find(|page| page.file_name() == file) {
            Some(page) => page.text(lang),
            None => std::fs::read_to_string(&path).unwrap(),
        };
        pages.push((file, text));
    }
    for page in Page::ALL {
        if !pages.iter().any(|(file, _)| file == page.file_name()) {
            pages.push((page.file_name().to_string(), page.text(lang)));
        }
    }
    pages
}

/// The anchors a markdown page offers: explicit `<a id>` ones, and GitHub's slugs of its
/// headings.
fn anchors_in(text: &str) -> BTreeSet<String> {
    let mut anchors = BTreeSet::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("<a id=\"")
            && let Some(end) = rest.find('"')
        {
            anchors.insert(rest[..end].to_string());
        }
        let heading = line.trim_start_matches('#');
        if heading.len() < line.len() && heading.starts_with(' ') {
            anchors.insert(slug_of(heading.trim()));
        }
    }
    anchors
}

/// GitHub's anchor for a heading: lower case, spaces as dashes, other punctuation dropped.
fn slug_of(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Every markdown page `text` links to without an anchor and not on the web
/// (`[…](keys.md)`, `[…](../workflows.md)`), as written.
fn linked_files(text: &str) -> Vec<String> {
    text.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .filter(|target| {
            target.ends_with(".md") && !target.contains('#') && !target.starts_with("http")
        })
        .map(str::to_string)
        .collect()
}

/// The `(file, anchor)` of every link in `text` to another page of the user docs with an
/// anchor (`[…](tools.md#the-view)`); `file` is empty for a link within the page.
fn anchored_links(text: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find(')') else {
            break;
        };
        let target = &rest[..end];
        if let Some((file, anchor)) = target.split_once('#')
            && !file.contains('/')
            && !file.starts_with("http")
        {
            links.push((file.to_string(), anchor.to_string()));
        }
    }
    links
}

/// Every tool says what it needs, in every language.
#[test]
fn every_tool_says_what_it_needs() {
    // Switches and ways to a window that say nothing of their own.
    const NO_TOOLS: [&str; 3] = [
        "help.command.create.join_automatically",
        "help.command.mesh.edit_element",
        "help.command.mesh.relations",
    ];
    for key in text_src::all_keys() {
        let Some(id) = HelpId::from_key(key) else {
            continue;
        };
        let is_tool = (key.starts_with("help.command.create.")
            || key.starts_with("help.command.mesh."))
            && !NO_TOOLS.contains(&key);
        let needs = text_src::needs_in(id, Language::English);
        assert!(
            needs.is_some() || !is_tool,
            "`{key}` does not say what it needs"
        );
        let in_german = text_src::needs_in(id, Language::German);
        assert_eq!(needs.is_some(), in_german.is_some(), "`{key}` in German");
    }
}

#[test]
fn the_outline_covers_every_window_and_command_once() {
    let mut commands = BTreeSet::new();
    let mut windows = BTreeSet::new();
    for section in SECTIONS {
        for &command in section.commands {
            command_entry(command);
            assert!(commands.insert(command), "`{command}` is listed twice");
        }
        for &window in section.windows {
            assert!(
                body_of(window, Language::English).is_some(),
                "`{}` has no body",
                window.key()
            );
            window_title(window, Language::English);
            assert!(
                windows.insert(window.key()),
                "`{}` is listed twice",
                window.key()
            );
        }
    }
    for entry in MENU_ENTRIES {
        assert!(
            commands.contains(entry.id),
            "the command `{}` is in no section of src/user_docs.rs",
            entry.id
        );
    }
    let windows_with_bodies: Vec<&str> = text_src::all_keys()
        .into_iter()
        .filter(|key| key.starts_with("help."))
        .filter(|key| {
            !key.starts_with("help.command.")
                && !key.starts_with("help.glossary.")
                && !key.starts_with("help.report.")
        })
        .filter(|key| {
            HelpId::from_key(key).is_some_and(|id| body_of(id, Language::English).is_some())
        })
        .collect();
    for key in windows_with_bodies {
        assert!(
            windows.contains(key),
            "`{key}` has a body but is in no section of src/user_docs.rs"
        );
    }
}

#[test]
fn every_option_is_listed_under_one_window() {
    let mut listed = BTreeSet::new();
    let windows: BTreeSet<&str> = SECTIONS
        .iter()
        .flat_map(|section| section.windows.iter().map(|id| id.key()))
        .collect();
    for (window, options) in OPTIONS {
        assert!(
            windows.contains(window.key()),
            "`{}` has options but is in no section",
            window.key()
        );
        for &(option, shown) in *options {
            assert!(
                listed.insert(option.key()),
                "the option `{}` is listed twice",
                option.key()
            );
            assert!(!option.takes_values(), "`{}` needs values", option.key());
            if let Shown::Title = shown {
                assert!(
                    text_src::title_in(option, Language::English).is_some(),
                    "the option `{}` needs a title",
                    option.key()
                );
            }
        }
    }
    for id in NOT_OPTIONS {
        assert!(listed.insert(id.key()), "`{}` is listed twice", id.key());
    }
    for key in text_src::all_keys() {
        let is_control = key.starts_with("help.")
            && !key.starts_with("help.command.")
            && !key.starts_with("help.glossary.")
            && !key.starts_with("help.report.")
            && HelpId::from_key(key).is_some_and(|id| body_of(id, Language::English).is_none());
        assert!(
            !is_control || listed.contains(key),
            "`{key}` is neither an option of a window in OPTIONS nor in NOT_OPTIONS \
             (src/user_docs.rs)"
        );
    }
}

#[test]
fn every_picture_is_used_and_every_picture_used_exists() {
    let mut used = BTreeSet::new();
    for lang in Language::ALL {
        for (file, text) in every_page(lang) {
            for piece in text.split(&format!("]({}/", images_link())).skip(1) {
                let name = piece.split(')').next().unwrap_or_default();
                assert!(
                    user_docs_path(IMAGES).join(name).exists(),
                    "{file} ({}) shows {name}, which does not exist",
                    lang.code()
                );
                used.insert(name.to_string());
            }
        }
    }
    let mut captioned = BTreeSet::new();
    for section in SECTIONS {
        for picture in section.pictures {
            for lang in Language::ALL {
                caption_of(picture, lang);
            }
            captioned.insert(format!("{CAPTIONS}.{}", picture.replace('-', "_")));
        }
    }
    for caption in LabelId::all_in(CAPTIONS) {
        assert!(
            captioned.contains(caption.key()),
            "the caption `{}` belongs to no picture of src/user_docs.rs",
            caption.key()
        );
    }
    for entry in std::fs::read_dir(user_docs_path(IMAGES)).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(
            IMAGE_FOLDERS.contains(&name.as_str()),
            "{IMAGES}/{name} is not one of the folders {IMAGE_FOLDERS:?}"
        );
    }
    for folder in IMAGE_FOLDERS {
        let path = user_docs_path(IMAGES).join(folder);
        for image in std::fs::read_dir(path).unwrap().flatten() {
            let name = format!("{folder}/{}", image.file_name().to_string_lossy());
            assert!(used.contains(&name), "{IMAGES}/{name} is used by no page");
        }
    }
}

#[test]
fn the_generated_user_docs_are_current() {
    let is_updating = std::env::var(UPDATE_VARIABLE).as_deref() == Ok("1");
    for lang in Language::ALL {
        for page in Page::ALL {
            let path = language_path(page.file_name(), lang);
            let expected = page.text(lang);
            if is_updating {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &expected).unwrap();
            }
            let written = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                written == expected,
                "{} is out of date; rewrite it with \
                 {UPDATE_VARIABLE}=1 cargo test -p gui4blockmesh user_docs",
                path.display()
            );
        }
    }
}

#[test]
fn links_between_the_user_docs_reach_an_anchor() {
    for lang in Language::ALL {
        links_reach_an_anchor_in(lang);
    }
}

/// Checks the links between the pages in `lang`, as
/// [`links_between_the_user_docs_reach_an_anchor`]; also that every link to a page without
/// an anchor (`[…](../workflows.md)`) reaches a file.
fn links_reach_an_anchor_in(lang: Language) {
    let pages = every_page(lang);
    let folder = language_path("", lang);
    for (source, text) in &pages {
        for file in linked_files(text) {
            assert!(
                folder.join(&file).exists(),
                "{}/{source} links to {file}, which does not exist",
                lang.code()
            );
        }
        for (file, anchor) in anchored_links(text) {
            let target = if file.is_empty() {
                Some(text)
            } else {
                pages.iter().find(|(name, _)| *name == file).map(|(_, t)| t)
            };
            assert!(
                target.is_some_and(|target| anchors_in(target).contains(&anchor)),
                "{source} links to {file}#{anchor}, which does not exist"
            );
        }
    }
}
