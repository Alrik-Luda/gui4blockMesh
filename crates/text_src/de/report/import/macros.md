# Makros

Variablen, Direktiven und `#include`-Dateien, die nicht aufgelöst werden konnten.

## not_a_dictionary
`{keyword}` nennt kein Dictionary

## file_name_missing
{name} braucht einen Dateinamen

## directive_ignored
die Direktive `{name}` wird nicht unterstützt und wurde übergangen

## include_not_found
`{path}` wurde nicht gefunden

## include_failed
`{path}`: {reason}

## include_unparsable
`{path}` in einem Wert konnte nicht gelesen werden: {reason}

## includes_itself
`{path}` bindet sich selbst ein

## include_too_deep
`{path}` ist zu tief verschachtelt

## too_much_put_in
Mit `{name}` setzen die Variablen mehr ein, als in den Speicher passt; ab hier bleiben sie
stehen

## calc_failed
{word} "{expression}": {reason}

## neg_needs_number
`#neg` braucht eine Zahl dahinter

## quoted_file_missing
`{word}` ohne Dateinamen in Anführungszeichen

## unexpanded
`{word}` wird nicht unterstützt und wurde nicht aufgelöst

## undefined
`{word}` ist nicht definiert

## unit_not_converted
`${name}` hat eine Einheit, die gui4blockMesh nicht umrechnet; nur `[deg]`, `[rad]` und
Dimensionssätze werden unterstützt

## eval_unquoted
`#eval` braucht seinen Ausdruck in Anführungszeichen oder geschweiften Klammern; die Form
mit einer Feldgröße wird nicht unterstützt

## calc_unquoted
#calc ohne Ausdruck in Anführungszeichen (Codeblock-Form) wird nicht unterstützt

## variable_not_single
`${name}` ist kein einzelner Wert

## variable_undefined
`${name}` ist nicht definiert
