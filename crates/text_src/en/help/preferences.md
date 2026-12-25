# Preferences

Tips, hints and documentation of the preferences.

## apply_as_default
tip: Make this page's values your defaults for every project

## use_defaults
tip: This project follows your defaults again on this page

## source_mark_own
title: Source mark: own value
tip: This project's own value applies. Click to use your default instead.

## source_mark_own_same
title: Source mark: own value, same as the default
tip: This project's own value applies (the same as your default). Click to follow your default.

## source_mark_default
title: Source mark: default
tip: Your default applies. Change the value to set this project's own.

## display_unit
tip: What you see and type in everywhere; the model stays in metres underneath
hint: "As the dictionary has it" shows the dictionary's own unit when it names one (`units [mm];`), and metres otherwise: a bare factor such as `scale 0.1` names no unit. The status bar always says which unit is shown.

## write_back_unit
tip: The scale the dictionary gets on export

## significant_digits
tip: Digits kept of every written coordinate, counted from the size of the whole model, so small geometry keeps its detail in any unit and leftover rounding (such as 0.00000000000000287) is written as 0

## interface_size
tip: The size of the whole interface: text, menus, windows, panels and the regions and patches legend

## gizmo_size
tip: A magnifier for the transform gizmo, the view axes, view cube and view ball, and the direction marks

## close_automatically
tip: A new edge that closes a loop makes the face, a new face that closes a shell makes the block

## merge_coincident_points
tip: A point dropped exactly onto another (as a Ctrl snap does) merges into the one already there

## anchor_placed_points
tip: A point you type or snap into place is anchored: relations never move it, only you do. Anchor and release by hand in the Relations window

## check_while_dragging
tip: Off: the check runs when the drag ends (faster on big models)

## typed_tool_values
tip: On: a value typed in the move, rotate or scale dialog applies when you leave its field. Off: typed values wait until Apply, the next stop for Tab after the last field

## cells_of_new_block
tip: Per direction, where no neighbouring block decides

## relation_conflicts
tip: When the relations between edges cannot give way to an edit. A broken relation is removed (undo brings it back), and the notice names it. Locks never break.

## face_aspect_ratio_limit
tip: How far an area relation (fixed, equal or ratio of areas) may stretch a face to keep its area: the mean length of one pair of opposite sides over the other's. An edit that would stretch a face further is refused, and the notice says which face; a face already past the limit may stay so

## face_corner_angle_limit
tip: How far an area relation may close a corner of a face to keep its area. An edit that would close a corner further is refused, and the notice says which face; a face already past the limit may stay so

## window
title: Preferences
tip: How gui4blockMesh looks and works: display, units, navigation, keys, language

The Preferences window sets how gui4blockMesh looks and works. Every change applies at once.
Open it with [[help::command::edit::PREFERENCES]].

**General:** the display unit you see and type in, the unit the dictionary is written in,
the significant digits of written coordinates, the OpenFOAM dialect, the language, and how
many undo steps are kept. **Appearance:** the theme (dark, light, or as the system is set; dark and light also with
high contrast), the size of the gizmos, which side of
the view holds the controls, and the view cube and 3D gizmo. **Navigation:** the mouse
layout, how orbiting turns, the up axis, and animated view changes. **Editing:** joining
faces and blocks automatically, merging coincident points, anchoring placed points, checking
while dragging, the cells of a new block, and what happens when an edit conflicts with
[[help::glossary::RELATION|relations]]. **Keys:** the keymap, and each command's keys.

Your settings apply to every project. On the General and Editing pages, a value can also be
set for the open project alone; it is kept in gui4blockMesh's own record of the project,
under `~/.gui4blockMesh`, not in the dictionary. A mark next to each row
says whose value applies. "Apply as default" makes a page's project values your own, and
"Use defaults" makes the project follow yours again. Appearance, navigation and keys are
always your own.

While there are changes that are not exported, they are autosaved at the interval set on the
General page, and once more on closing; see the [[help::recovery::WINDOW|recovery dialog]].

## variables_on_export
tip: Write the dictionary with its variables and expressions, or with every expression worked out to a number. The Export dialog starts with this and can differ for one export

## comments_on_export
tip: Keep the steps, relations, locks and loose geometry in the dictionary as comments, or write a clean one without them. The Export dialog starts with this and can differ for one export
