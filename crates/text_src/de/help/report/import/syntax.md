# Erklärungen der Syntaxmeldungen

## at_position
tip: Das Dictionary hat an der genannten Zeile und Spalte einen Syntaxfehler

Die Datei verletzt dort die Dictionary-Syntax: ein fehlendes `;`, eine nicht geschlossene
Klammer, geschweifte Klammer, Zeichenkette oder ein Kommentar, oder ein Wort, wo keines
hingehört. Öffnen Sie die Datei an dieser Zeile in einem Texteditor; der Fehler liegt oft
kurz davor. OpenFOAM würde auch daran abbrechen.

## unexpected_end
tip: Das Dictionary endet mitten in einem Eintrag

Etwas wurde geöffnet und nie geschlossen: eine Klammer, eine geschweifte Klammer, eine
Zeichenkette oder ein Kommentar. Suchen Sie die Öffnung ohne Gegenstück.

## unterminated_comment
tip: Ein Kommentar `/*` wird nie geschlossen

Alles danach wurde als Kommentar gelesen. Schließen Sie ihn mit `*/`.

## unterminated_string
tip: Eine Zeichenkette in Anführungszeichen wird nie geschlossen

Fügen Sie das schließende `"` hinzu.
