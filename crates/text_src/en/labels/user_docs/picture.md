# Picture captions

The captions of the pictures in the generated `docs/user/en/tools.md`, one per picture, named
after its file in `docs/user/images` with `_` for `-`. `src/user_docs.rs` looks them up by
the picture's name and checks that every caption has its picture.

## files_start_screen
The welcome screen

## files_case_choice
Choosing among the dictionaries of a case

## files_export
The export dialog

## files_history
The History window

## files_recovery
Restoring unexported work

## step_tree
A pattern of blocks and the steps it was made with

## step_tree_opened
An opened dictionary with one block suppressed

## view_opened
A dictionary opened, with a point under the pointer

## view_quad
The quad view

## view_skeleton
Skeleton

## view_xray
X-ray

## view_divisions
Cell divisions

## view_colour_by_region
Colour by region

## view_ball
The view ball

## select_faces
Faces picked, one more under the pointer

## select_implied
Points that imply faces and a block

## select_box
Box select

## transform_move
The move tool

## transform_pivot
Transform mode Pivot: the move dialog places the pivot, with Move to origin

## transform_rotate_locked
The rotate tool, locked to z

## transform_scale
The scale tool

## transform_tool_dialog
A value typed in the tool dialog

## transform_snap
Dragging a point while holding Ctrl

## create_block
A new block and the block editor

## create_extrude
Faces extruded

## work_plane
A reference plane turned 30° about x as the work plane: its grid, with every fifth line stronger and its axes strongest

## view_quad_plane
The quad view with the Top pane showing reference plane Plane1 straight on, chosen from the menu of the pane's name

## dimensions
Driving dimensions in the view: a distance across the first block, its length along x, and the angle at the taper's corner; double-click a value to change it

## transform_local
The move tool in local coordinates on a slanted face: the gizmo along the face's own axes, its y on the normal, the pivot at the face's centre

## work_plane_view
View > Default camera angles > Work plane: looking straight at the tilted work plane, orthographic, with its axes right and up

## reference_geometry
The Reference geometry dialog with an outlet face picked: an offset plane previewed, and an axis made before along x

## create_revolve
The outlet's faces about to be revolved a quarter turn in three segments; their bottom edge is on the axis, so the blocks are wedges

## edit_block
Edit block with segments

## edit_block_pending
A count changed and not applied yet: the view previews it, Apply and Cancel wait below

## element_point
The Element section with a point picked: its position and what it is part of

## inventory_by_type
The Inventory by type, with the list of points opened at the point just picked

## inventory_tree
The Inventory by hierarchy: the way from the region through a block, a face and an edge to the point just picked

## edit_face
Edit face

## edit_edge_arc
Edit edge on an arc

## edge_menu
The menu of an edge

## edge_spline
A new spline with its diamonds

## edge_spline_shaped
A spline shaped by moving its middle point

## edge_arc_copy
An arc in Edit edge, to be given to the matching edges

## edge_arcs_copied
The arc on all four edges of the direction

## edge_project
The Project edges window

## edge_projected
An edge projected onto a sphere

## relations_window
The Relations and locks window with two parallel edges

## relations_refused
A move of a locked point, refused with the reason

## patches_assign
The Assign patch window

## patches_assign_region
The Assign region window

## patches_legend_menu
The menu of a patch in the legend

## patches_editor_cyclic
A cyclic patch in the patch editor

## patches_cyclic_mismatch
Two cyclic sides that no longer match

## patches_couples
The Non-conformal couples window

## tools_replicate_polar
Pattern, polar

## tools_pattern_cells_differ
A mirror whose copy would meet the core on a face with other cell counts: the three ways on

## tools_merge_points
Merge points

## tools_subdivide
Subdivide

## tools_split
Split

## tools_templates
Templates

## templates_inserted
A box from the templates

## tools_reorder
Reorder vertices

## geometry_import
A STEP file about to be imported, its edges in the view

## geometry_window
The Geometry window

## reports_panel
The reports panel

## reports_focused
The block of a report, selected and in view

## preferences
The preferences

## preferences_navigation
The Navigation tab of the preferences

## preferences_editing
The Editing tab of the preferences

## preferences_keys
The Keys tab of the preferences

## help_window
The Help window

## help_report_explanation
The explanation of a report

## variables
The Variables dialog with two numbers and an expression, and a corner of the outlet picked: its x given by the variable L

## mesh_quality
The Mesh quality dialog on a channel whose top was pulled sideways, and the worst cells outlined
