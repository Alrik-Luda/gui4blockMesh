# Erklärungen der Makromeldungen

## directive_ignored
tip: Eine #-Direktive wird nicht unterstützt und wurde übergangen

gui4blockMesh wertet `#include`, `#calc` und die anderen gängigen Direktiven aus. Diese kennt
es nicht, also fehlt, was sie getan hätte. Ersetzen Sie sie durch einfache Werte, oder prüfen
Sie das Ergebnis nach dem Öffnen.

## include_not_found
tip: Eine eingebundene Datei wurde nicht gefunden

Ein relativer `#include`-Pfad wird aus dem Ordner des Dictionarys gelesen; ein Pfad kann
auch mit `<case>`, `<system>` oder `<constant>` beginnen, oder mit einer Umgebungsvariablen
wie `$FOAM_CASE`. Was die Datei hinzugefügt hätte, fehlt. Prüfen Sie den Pfad.

## include_failed
tip: Eine eingebundene Datei konnte nicht gelesen werden

Die Meldung nennt den Grund. Was die Datei hinzugefügt hätte, fehlt.

## includes_itself
tip: Eine Datei bindet sich selbst ein

Das würde nie enden, also wurde das Einbinden übersprungen. Entfernen Sie es.

## include_too_deep
tip: Einbindungen sind zu tief verschachtelt

Dateien binden Dateien ein, die Dateien einbinden, zu viele Ebenen tief, oder im Kreis.
Prüfen Sie die Kette der `#include`s.

## too_much_put_in
tip: Die Variablen enthalten einander so oft, dass die Datei endlos wächst

Eine Variable, die eine andere zweimal enthält, verdoppelt sie, und eine Kette solcher
Variablen füllt bald den Speicher. Sehen Sie sich die Variable an, die die Meldung nennt, und
woraus sie besteht.

## calc_failed
tip: Ein Ausdruck in #calc oder #eval konnte nicht ausgerechnet werden

Die Meldung zeigt den Ausdruck und warum er scheiterte, etwa eine nicht definierte Variable
oder eine Division durch null. Sein Wert fehlt; korrigieren Sie den Ausdruck in einem
Texteditor.

## undefined
tip: Ein Makrowort ist nicht definiert

Der Wert, für den es steht, fehlt. Prüfen Sie seine Schreibweise, oder das `#include`, das es
definieren sollte.

## variable_undefined
tip: Eine $Variable ist nicht definiert

Variablen müssen vor ihrer Verwendung definiert sein, in dieser Datei oder einer
eingebundenen. Prüfen Sie die Schreibweise und die Reihenfolge.

## variable_not_single
tip: Eine als Zahl verwendete $Variable enthält mehr als einen Wert

Die Stelle, an der sie verwendet wird, braucht eine einzelne Zahl, aber die Variable enthält
eine Liste oder ein Dictionary.

## unexpanded
tip: Ein Makrowort wird nicht unterstützt und blieb, wie es ist

gui4blockMesh kann es nicht auflösen, also wird der Eintrag, in dem es steht, vielleicht
nicht richtig gelesen. Ersetzen Sie es durch einen einfachen Wert.

## unit_not_converted
tip: Eine $Variable hat eine Einheit, die gui4blockMesh nicht umrechnet

gui4blockMesh rechnet `[deg]`, `[rad]` und Dimensionssätze um. Geben Sie den Wert
stattdessen als einfache Zahl an.
