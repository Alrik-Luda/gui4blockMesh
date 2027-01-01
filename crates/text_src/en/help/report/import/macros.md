# Macro report explanations

## directive_ignored
tip: A # directive is not supported and was ignored

gui4blockMesh evaluates `#include`, `#calc` and the other common directives. This one it
doesn't know, so what it would have done is missing. Replace it with plain values, or check
the result after opening.

## include_not_found
tip: An included file was not found

A relative `#include` path is read from the dictionary's folder; a path may also start with
`<case>`, `<system>` or `<constant>`, or with an environment variable such as `$FOAM_CASE`.
What the file would have added is missing. Check the path.

## include_failed
tip: An included file could not be read

The message gives the reason. What the file would have added is missing.

## includes_itself
tip: A file includes itself

That would never end, so the include was skipped. Remove it.

## include_too_deep
tip: Includes are nested too deeply

Files include files that include files, too many levels down, or in a circle. Check the
chain of `#include`s.

## too_much_put_in
tip: The variables hold each other so often that the file grows without end

A variable that holds another one twice doubles it, and a chain of such variables soon fills
the memory. Look at the variable the message names and what it is made of.

## calc_failed
tip: A #calc or #eval expression could not be worked out

The message shows the expression and why it failed, such as an undefined variable or a
division by zero. Its value is missing; fix the expression in a text editor.

## undefined
tip: A macro word is not defined

The value it stands for is missing. Check its spelling, or the `#include` that should define
it.

## variable_undefined
tip: A $variable is not defined

Variables must be defined before they are used, in this file or an included one. Check the
spelling and the order.

## variable_not_single
tip: A $variable used as a number holds more than one value

The place it is used needs a single number, but the variable holds a list or dictionary.

## unexpanded
tip: A macro word is not supported and was left as it is

gui4blockMesh can't expand it, so the entry it is in may not read correctly. Replace it with
a plain value.

## unit_not_converted
tip: A $variable carries a unit gui4blockMesh doesn't convert

gui4blockMesh converts `[deg]`, `[rad]` and dimension sets. Give the value in plain numbers
instead.
