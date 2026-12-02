# Syntax report explanations

## at_position
tip: The dictionary has a syntax error at the given line and column

The file breaks the dictionary syntax there: a missing `;`, an unclosed bracket, brace,
string or comment, or a word where none belongs. Open the file in a text editor at that line;
the mistake is often just before it. OpenFOAM would stop on it too.

## unexpected_end
tip: The dictionary ends in the middle of an entry

Something was opened and never closed: a bracket, a brace, a string or a comment. Look for
the opening that has no partner.

## unterminated_comment
tip: A `/*` comment is never closed

Everything after it was read as comment. Close it with `*/`.

## unterminated_string
tip: A quoted string is never closed

Add the closing `"`.
