//! The options of each window, as the pages list them.

use text_src::{HelpId, LabelId, help, labels};

/// How a window option is named in the docs.
#[derive(Clone, Copy)]
pub(in crate::user_docs) enum Shown {
    /// By the label its control shows, so the docs say what the window says.
    Label(LabelId),
    /// By the `title:` of its help entry: for a control without a label of its own (a 🗑
    /// button, a handle in the view, a row of the legend).
    Title,
}

/// The options inside each window: its controls' help entries, in the order the window
/// shows them, each with the name it goes by.
pub(in crate::user_docs) const OPTIONS: &[(HelpId, &[(HelpId, Shown)])] = &[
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
        help::mesh_quality::WINDOW,
        &[
            (
                help::mesh_quality::SHOW_MARKS,
                Shown::Label(labels::mesh_quality::SHOW_MARKS),
            ),
            (
                help::mesh_quality::CALCULATE,
                Shown::Label(labels::mesh_quality::CALCULATE),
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
        help::geometry::IMPORT_WINDOW,
        &[
            (
                help::geometry::FILE_UNIT,
                Shown::Label(labels::geometry::FILE_UNIT),
            ),
            (help::geometry::SIZE, Shown::Label(labels::geometry::SIZE)),
            (
                help::geometry::DEVIATION,
                Shown::Label(labels::geometry::DEVIATION),
            ),
            (
                help::geometry::IMPORT,
                Shown::Label(labels::geometry::IMPORT),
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
pub(in crate::user_docs) const NOT_OPTIONS: &[HelpId] = &[
    // A checkbox whose text counts the variables; the window's text describes it.
    help::export::EVALUATE_EXPRESSIONS,
    // The tip of a field given by an expression; the Variables window's text describes it.
    help::variables::BOUND_FIELD,
    // A kind of the opened file's steps, named after what the file has.
    help::step_tree::OPENED_KIND,
    // Said of a unit that cannot be chosen.
    help::geometry::STEP_UNIT,
    // Said of what the Mesh quality dialog shows; the window's text describes it.
    help::mesh_quality::VOLUME,
    help::mesh_quality::VERDICT,
    help::mesh_quality::WORST_CELL,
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
