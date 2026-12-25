# Exportieren

Hilfe zum Exportfenster.

## window
title: Exportieren
tip: Prüfen, was geschrieben wird, dann das blockMeshDict schreiben

Der Exportdialog zeigt, was geschrieben wird, bevor es geschrieben wird: die Zieldatei, das
Ergebnis der Prüfungen und was sonst geschieht. Öffnen Sie ihn mit
[[help::command::file::EXPORT]].

Haben die Prüfungen Fehler gefunden, wird blockMesh wahrscheinlich daran abbrechen; sie
stehen in der Meldungsleiste, und die Datei kann trotzdem geschrieben werden. Eine ersetzte
Datei wird als Sicherung daneben aufbewahrt. Kanten und Flächen, die zu keinem Block
gehören, können als Kommentare behalten oder weggelassen werden. Die
[[help::variables::WINDOW|Variablen]] des Modells werden oben in das Dictionary geschrieben
und dort verwendet, wo sie eine Koordinate oder eine Zellanzahl angeben; "Nur Zahlen
schreiben" rechnet für diesen Export stattdessen jeden Ausdruck aus und schreibt keine Variablen;
womit der Dialog beginnt, steht in den Einstellungen, Seite Allgemein. Was das
Original mit `#include` oder `#eval` berechnet hat, wird als einfache Zahlen geschrieben; das
Original bleibt in der Sicherung. Das Dictionary der
[[help::couples::WINDOW|nicht-konformen Kopplungen]] wird neben das blockMeshDict
geschrieben, wenn es Kopplungen gibt.

"Andere Datei wählen" schreibt woandershin. Die [[help::step_tree::WINDOW|Schritte]], mit denen
das Netz entstand, [[help::glossary::RELATION|Beziehungen]] und Sperren werden als Kommentare in
das Dictionary geschrieben, die blockMesh übergeht und gui4blockMesh wieder einliest.

## evaluate_expressions
tip: Jeden Ausdruck ausrechnen und nur Zahlen schreiben, ohne die Variablen oben

## leave_comments_out
tip: Eine saubere Datei zum Weitergeben schreiben: ohne die Schritte, Beziehungen, Sperren und lose Geometrie, die das Programm für sich aufhebt
