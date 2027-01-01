# Macros

Variables, directives and `#include` files that could not be resolved.

## not_a_dictionary
`{keyword}` does not name a dictionary

## file_name_missing
{name} needs a file name

## directive_ignored
directive `{name}` is not supported and was ignored

## include_not_found
`{path}` was not found

## include_failed
`{path}`: {reason}

## include_unparsable
`{path}` inside a value could not be parsed: {reason}

## includes_itself
`{path}` includes itself

## include_too_deep
`{path}` is nested too deeply

## too_much_put_in
With `{name}` the variables put in more than fits into the memory; from here on they are left
as they are

## calc_failed
{word} "{expression}": {reason}

## neg_needs_number
`#neg` needs one number after it

## quoted_file_missing
`{word}` without a quoted file name

## unexpanded
`{word}` is not supported and was left unexpanded

## undefined
`{word}` is not defined

## unit_not_converted
`${name}` has a unit gui4blockMesh does not convert; only `[deg]`, `[rad]` and dimension
sets are supported

## eval_unquoted
`#eval` needs its expression in quotes or braces; the form with a field size is not
supported

## calc_unquoted
#calc without a quoted expression (code block form) is not supported

## variable_not_single
`${name}` is not a single value

## variable_undefined
`${name}` is not defined
