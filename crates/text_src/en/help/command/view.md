# View commands

## fit
tip: Fit the selection into the view; with nothing selected, the highlighted elements or all

Fits the selected elements into the view; with nothing selected, the highlighted ones;
with nothing highlighted, the whole mesh.

## fit_all
tip: Fit the whole mesh into the view

Fits the whole mesh into the view, whatever is selected or highlighted.

## home
tip: Go back to the home view

Goes back to the home view: looking at the mesh from above one corner, with orbiting by
trackball, and the whole mesh fitted into the view.

## zoom_in
tip: Zoom in one step toward the middle of the view

Zooms in one step toward the middle of the view. The wheel zooms toward the pointer
instead.

## zoom_out
tip: Zoom out one step

Zooms out one step from the middle of the view.

## front
tip: Look at the mesh from the front

Looks at the mesh from the front. With Y up, that is looking along −Z with X to the right;
with Z up, looking along +Y. The up axis is set in the
[[help::preferences::WINDOW|Preferences]].

## back
tip: Look at the mesh from the back

Looks at the mesh from the back, the opposite of the front view.

## right
tip: Look at the mesh from the right

Looks at the mesh from the right side.

## left
tip: Look at the mesh from the left

Looks at the mesh from the left side, the opposite of the right view.

## top
tip: Look at the mesh from the top

Looks down on the mesh from above, along the up axis.

## bottom
tip: Look at the mesh from below

Looks up at the mesh from below, the opposite of the top view.

## work_plane_view
tip: Look straight at the work plane, orthographic, with its axes right and up

Turns the view to look straight at the [[help::command::view::WORK_PLANE_XY|work plane]], from
the side the camera is on, in orthographic, with the plane's own right and up axes along the
screen, and fits the model: a custom standard view for a reference plane at any angle (for a
world plane it is the matching standard view). Needs a work plane.

## turn_clockwise
tip: Turn the view a quarter turn clockwise about the viewing direction

Turns the view a quarter turn clockwise about the viewing direction, like the arrow above
the view cube.

## turn_counter_clockwise
tip: Turn the view a quarter turn counter-clockwise about the viewing direction

Turns the view a quarter turn counter-clockwise about the viewing direction, like the
arrow above the view cube.

## quad
tip: Switch between one view and four; in four views, show the one under the pointer alone

Switches to four panes: top, front and right, orthographic and aligned to the axes, and the
3D view. In the four panes, it shows the pane under the pointer alone; used again, it goes
back to the four. Keys act on the pane under the pointer.

## orthographic
tip: Switch between perspective and orthographic projection

Switches between perspective, where far things look smaller, and orthographic projection,
where sizes and parallel lines stay true, as in a technical drawing.

## lock_rotation
tip: Stop or allow orbiting; while orbiting is locked, the orbit gesture pans

Stops orbiting, or allows it again. While orbiting is locked, the orbit gesture pans
instead, which keeps a 2D view from tipping over.

## next_orbit_mode
tip: Switch to the next orbit mode: trackball, or turntable with X, Y or Z up

Switches how orbiting turns the view: trackball, which turns freely, then turntable with X,
Y or Z kept upright.

## work_plane_off
tip: No work plane: new geometry goes on the plane facing you, lined up with the world axes

Switches the work plane off. New points, edges and faces go on the plane facing you through
the camera's focus (or at the picked elements), lined up with the world axes nearest the
screen's right and up, as without a work plane.

## work_plane_xy
tip: Draw new geometry on the XY plane through the origin, snapped to its grid

Makes the XY plane through the origin the work plane. Its grid is drawn in the view, and with
nothing picked, new points, edges and faces go under the cursor on it, snapped to the grid;
new squares and boxes line up with its axes. With something picked, new geometry goes there,
as always. The grid's spacing follows the zoom; every fifth line is stronger and the plane's
own axes are strongest.

## work_plane_yz
tip: Draw new geometry on the YZ plane through the origin, snapped to its grid

Makes the YZ plane through the origin the work plane, as
[[help::command::view::WORK_PLANE_XY]] does for XY.

## work_plane_zx
tip: Draw new geometry on the ZX plane through the origin, snapped to its grid

Makes the ZX plane through the origin the work plane, as
[[help::command::view::WORK_PLANE_XY]] does for XY.

## work_plane_picked
tip: Draw new geometry on the picked reference plane, snapped to its grid; pick one plane first

Makes the picked [[help::references::WINDOW|reference plane]] the work plane, at any angle:
its grid is drawn on it, counted from the plane's point, and new geometry goes on it, snapped
to that grid and lined up with the plane's axes. Moving or turning the plane takes the work
plane with it; deleting the plane switches the work plane off.
