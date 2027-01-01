# Variablen

Tipps und Dokumentation des Dialogs Variablen.

## window
title: Variablen
tip: Werte und Ausdrücke einmal benennen und für Koordinaten, Zellanzahlen und Bemaßungen verwenden

Netz > Variablen öffnet diesen Dialog. Eine Variable ist ein Name mit einer Zahl oder einem
Ausdruck aus anderen Variablen, etwa `L` mit `0.3` und `H` mit `L/2`. Sie werden oben in das
blockMeshDict geschrieben, eine Zahl als `L 0.3;` und ein Ausdruck als
`H #calc "$L / 2";`, in der Reihenfolge, in der sie voneinander abhängen.

**Ganze Zahlen und Dezimalzahlen.** Ausdrücke bedeuten hier dasselbe wie in OpenFOAM, das sie
als C++ übersetzt: Eine Zahl ohne Dezimalpunkt ist eine ganze Zahl, und die Division zweier
ganzer Zahlen schneidet die Nachkommastellen ab. Mit `n` als `3` ist `n/2` gleich 1; mit
`3.0` oder als `n/2.0` ist es 1.5. Die Spalte Wert zeigt eine Dezimalzahl mit ihrem Punkt,
`3.0`. `%`, der Rest, arbeitet nur mit ganzen Zahlen, und eine Zellanzahl, die dezimal
herauskommt, wird gerundet.

Jedes Feld, das eine Zahl enthält, nimmt auch eine Variable oder einen Ausdruck, eingegeben
als `L` oder `$L`. Eine Eingabe wird in dieser Reihenfolge gelesen: eine Zahl, eine Variable
dieser Tabelle, ein gültiger Ausdruck. Alles andere wird mit einem Fehler abgelehnt, und das
Feld kehrt zu seinem bisherigen Wert zurück.

Manche Felder behalten den Ausdruck und folgen der Variablen, wenn sie sich ändert: die
Koordinaten eines Punktes im Abschnitt Element (oder in Verschieben als absolute Position
eines einzelnen Punktes eingegeben), die Zellanzahlen eines Blocks und der Wert einer
[[help::glossary::RELATION|Bemaßung]]. Sie zeigen ihn farbig und werden mit ihm in das
Dictionary geschrieben, `$L` oder ein Eintrag `#calc`, sodass eine Änderung der Variablen in
der Datei das Netz ändert. Der Ausdruck einer Bemaßung treibt die Punkte, die sie bewegt:
blockMesh kennt nur Punkte, also schreibt der Export die Koordinaten des bewegten Punktes als
Ausdrücke der des Bezugspunktes. Eine einfache Zahl erneut in das Feld einzugeben entfernt
den Ausdruck. Jedes andere Feld rechnet den Ausdruck einmal aus: Um `L` zu verschieben
verschiebt um den Wert, den `L` jetzt hat.

Ausdrücke sind `#calc`-Ausdrücke: `+ - * /`, Klammern, `pow`, `sqrt`, `sin`, `cos`, `tan`,
`degToRad`, `round`, `pi` und mehr. Variablen stehen in den Einheiten des Dictionarys,
welche Einheit auch angezeigt wird, und Winkel in Grad; ein neues Dictionary hat, solange es
leer ist, die Einheit beim Schreiben aus den [[help::preferences::WINDOW|Einstellungen]].
Jede Zeile zeigt den Wert der Variablen. Ein Feld der Tabelle zu verlassen wendet es an, mit
allem, was die Variable verwendet, als einen Rückgängig-Schritt; ein neuer Name wird in
jeden Ausdruck übernommen.

Der Export kann stattdessen nur Zahlen schreiben, ohne die Variablen; siehe den
[[help::export::WINDOW|Exportdialog]].

## name
tip: Der Name der Variablen, wie das Dictionary ihn nach $ schreibt

## expression
tip: Eine Zahl, oder ein Ausdruck aus den anderen Variablen wie 2*L + 0.1

## remove
tip: Diese Variable entfernen; wird abgelehnt, solange noch etwas sie verwendet

## bound_field
tip: Durch diesen Ausdruck aus Variablen gegeben; eine Zahl eingeben beendet das, oder ein anderer Ausdruck
