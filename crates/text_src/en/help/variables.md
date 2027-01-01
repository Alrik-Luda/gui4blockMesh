# Variables

Tips and documentation of the Variables dialog.

## window
title: Variables
tip: Name values and expressions once and use them for coordinates, cell counts and dimensions

Mesh > Variables opens this dialog. A variable is a name with a number or an expression of
other variables, such as `L` with `0.3` and `H` with `L/2`. They are written at the top of
the blockMeshDict, a number as `L 0.3;` and an expression as `H #calc "$L / 2";`, in the
order they depend on each other.

**Whole and decimal numbers.** Expressions mean the same here as in OpenFOAM, which compiles
them as C++: a number without a decimal point is a whole number, and dividing two whole
numbers cuts the decimals off. With `n` as `3`, `n/2` is 1; with `3.0`, or as `n/2.0`, it is
1.5. The value column shows a decimal with its point, `3.0`. `%`, the remainder, works on
whole numbers only, and a cell count that comes out as a decimal is rounded.

Every field that holds a number also takes a variable or an expression, typed as `L` or
`$L`. What is typed is read in this order: a number, a variable of this table, a valid
expression. Anything else is refused with an error, and the field goes back to its previous
value.

Some fields keep the expression and follow the variable when it changes: a point's
coordinates in the element section (or typed in Move as the absolute position of a single
point), a block's cell counts, and the value of a [[help::glossary::RELATION|dimension]].
They show it in colour and are written to the dictionary with it, `$L` or a `#calc` entry, so
changing the variable in the file changes the mesh. A dimension's expression drives the
points it moves: blockMesh only knows points, so the export writes the moved point's
coordinates as expressions of the reference point's. Typing a plain number into the field
again removes the expression. Every other field calculates the expression once: moving by `L`
moves by the value `L` has now.

Expressions are `#calc` expressions: `+ - * /`, brackets, `pow`, `sqrt`, `sin`, `cos`,
`tan`, `degToRad`, `round`, `pi` and more. Variables are in the dictionary's units, whatever
unit is shown, and angles in degrees; a new dictionary has the write-back unit of the
[[help::preferences::WINDOW|Preferences]] as long as it is empty. Each row shows the variable's value. Leaving a field of
the table applies it, with everything that uses the variable, as one undo step; a new name is
carried into every expression.

The export can write numbers only instead, without the variables; see the
[[help::export::WINDOW|Export dialog]].

## name
tip: The variable's name, as the dictionary writes it after $

## expression
tip: A number, or an expression of the other variables such as 2*L + 0.1

## remove
tip: Remove this variable; refused while something still uses it

## bound_field
tip: Given by this expression of variables; type a number to end that, or another expression
