# Steps

Notices of the step tree and the reasons why a step is not carried out.

## not_in_tree
{tool} was not done: it cannot be a step of the step tree.

## missing
Not carried out: it needs {steps}.

## step_with_number
step {number} ({step})

## suppressed_by_hand
Suppressed by hand.

## refused
Not carried out: {reason}

## suppressed
Suppressed step {number}.

## suppressed_with
count: n
one: Suppressed step {number}, and with it {n} step that needs it.
other: Suppressed step {number}, and with it {n} steps that need it.

## unsuppressed
Step {number} is carried out again.

## unsuppressed_with
count: n
one: Step {number} is carried out again, and with it {n} step that needs it.
other: Step {number} is carried out again, and with it {n} steps that need it.

## steps_lost
count: n
one: {n} later step can no longer be carried out; the step tree says why.
other: {n} later steps can no longer be carried out; the step tree says why.

## not_changed
Step {number} was not changed: {reason}

## moved_outside
Moved in the file, outside the program: {points}.

## read
count: n
one: {n} step read.
other: {n} steps read.

## read_changed
The file was changed outside the program: {changes}. The steps follow it.

## changed_moved
count: n
one: {n} point moved
other: {n} points moved

## changed_new
count: n
one: {n} new step for what was added
other: {n} new steps for what was added

## changed_gone
count: n
one: {n} step suppressed, as what it made is gone
other: {n} steps suppressed, as what they made is gone

## changed_values
other values

## read_not_followed
The file was changed outside the program in a way the steps cannot follow yet. It is opened as it is, without the {n} steps it held.

## read_unreadable
The steps in the file cannot be read ({reason}). It is opened as it is, without them.

## reason_line
`{line}`

## reason_version
they come from a newer version

## makes_vertex
Makes {point}.

## makes_edge
Joins {points}.

## makes_face
Makes the face through {points}.

## makes_block
Makes the block with the corners {points}.

## extrudes
Extrudes {faces}.

## partly
Carried out for {n} of {n_all}; the others are gone, or between two blocks now.

## moves
Moves {elements}: {axes}.

## axis_by
{axis} by {value}

## axis_to
{axis} to {value}

## axis_onto
{axis} onto {point}

## rotates
Turns {elements} by {angle}° about {axis}.

## scales
Scales {elements} by {factors}.

## deletes
Deletes {elements} and everything built on that.

## removed_before
Not carried out: what it needs was deleted by {steps}.

## revolves
Sweeps {elements} about the axis; segments: {segments}.

## mirrors
Mirrors {elements}.

## copies
Makes {copies} of {elements}.

## cuts
Makes {cuts} through the ring of blocks at the edge.

## splits
Splits the mesh along the plane into {name}_a and {name}_b.

## joins
Joins two blocks, and with them the other pairs along the cut.

## merges
Merges {elements}.

## no_direction
A direction needs one component that is not 0.

## edge_point_gone
the edge has no such point any more

## edge_is_no_arc
the edge is no arc any more

## edge_in_no_block
the edge belongs to no block

## length_not_positive
a length must be above 0

## shapes
Shapes {edges}: {shape}.

## projects
Projects {edges} onto {geometry}.

## shapes_edge
Gives the edge its shape: {shape}. Its points go along if an earlier step moves the edge.

## inserts_point
Adds a point to the curve of the edge.

## removes_point
Takes a point out of the curve of the edge.

## flips_arc
Flips the arc of the edge to its other side.

## removes_points
Takes control points out of {edges}.

## copies_shape
Gives the other edges of its direction the shape of the edge.

## grades_edge
Grades the edge in every block that uses it: {grading}.

## sets_cells
Sets the cells of a block, and of the blocks that share edges with it: {settings}.

## sets_count
{count} in {direction}

## sets_grading
grading of {direction}

## sets_edge_gradings
count: n
one: grading of {n} edge
other: grading of {n} edges

## sets_length
Makes the block {length} long in {direction}.

## not_mixed
Control points cannot go into one step with points or references. Pick them alone.

## no_reference_named
there is no reference named {name}

## no_reference_from_these
what it is made from gives no plane or axis any more

## references_have_no_size
a plane or an axis has no size to scale

## faces_are_internal
the faces lie between two blocks by now

## name_taken
the name {name} is taken

## assigns
Puts {elements} into the patch {name}.

## assigns_new
Makes the patch {name} of {elements}.

## unassigns
Takes {elements} out of their patches.

## groups
Puts {patches} into the group {group}.

## edits_patch
Sets the name, type and groups of the patch {name}.

## edits_default_patch
Sets the name and type of the default patch.

## deletes_patch
Deletes the patch {name}; its faces go to the default patch.

## puts_into_region
Puts {elements} into the region {name}.

## takes_out_of_region
Takes {elements} out of their regions.

## makes_reference
Makes the reference {name}. It follows what it is made from.

## adds_geometry
Adds the geometry {name} to project onto.

## inserts_template
Inserts the template {template}.

## reorders
Orders the corners of {elements} so that x1 and x2 run as set.

## turns_right_side_out
Turns {elements} right side out.

## snaps
Moves the points of {elements} straight onto {plane}.

## adds_relations
Adds {relations}. What comes after the arrow follows.

## sets_relation_value
Sets {relation} to {value}.

## swaps_roles
Turns the roles round: {relation}.

## flips_relation
Makes {relation} hold the other way.

## solves_relation
Makes {relation} hold again.

## removes_relations
Removes {relations}.

## keeps_on_plane
Moves {elements} onto the plane {plane} and keeps them there.

## locks_in_place
Locks {elements} in place.

## locks
Locks {elements}: {axes}.

## unlocks
Unlocks {elements}.

## anchors
Anchors {elements}: no relation moves them.

## releases
Releases {elements}: relations can move them again.

## sets_couple
Couples the patches {owner} and {neighbour} as {name}.

## removes_couple
Removes the couple {name}.

## no_such_relation
this relation is not there

## nothing_to_swap
its roles cannot be turned round

## nothing_to_flip
it holds only one way

## no_couple_named
there is no couple named {name}

## moved_along
The relations moved {corners} along.

## variable_used
{step} uses it

## of_file
{number} of the opened file
