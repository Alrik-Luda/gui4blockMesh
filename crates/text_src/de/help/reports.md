# Meldungsleiste

Tipps, Hinweise und Dokumentation der Meldungsleiste.

## close_notice
title: Ein Hinweis
tip: Zum Schließen klicken

## dismiss
title: Eine Meldung verwerfen
tip: Verwerfen: diese Meldung (oder Gruppe) in diesem Projekt ausblenden, bis ihr Problem gelöst ist und wiederkommt

## show_dismissed
title: Verworfene anzeigen
tip: Die verworfenen Meldungen zurück in die Liste holen

## filter_severity
title: Fehler, Warnungen, Hinweise
tip: Diese Meldungen zeigen oder verbergen

## show_subject
title: Eine Meldungszeile
tip: Zum Zeigen in der Ansicht klicken

## window
title: Meldungsleiste
tip: Was die Prüfungen fanden: Fehler, Warnungen und Hinweise

Das Modell wird beim Bearbeiten geprüft, und die Meldungsleiste führt auf, was die
Prüfungen fanden. [[help::glossary::REPORT|Fehler]] sind das, woran blockMesh abbrechen
würde, Warnungen das, was es annimmt, was aber wahrscheinlich ein schlechtes oder
ungewolltes Netz ergäbe, und Hinweise sind nur Information. Die Zahlen in der Statusleiste
öffnen die Leiste.

Die Prüfungen umfassen kaputte oder umgestülpte Blöcke, Zellanzahlen und Gradierungen, über
die sich benachbarte Blöcke uneinig sind, Zellen, die zu schnell wachsen oder von einem Block
zum nächsten in der Größe springen, Patch-Probleme, gekoppelte Patches, die nicht passen, und
Kantenformen, die blockMesh nicht verwenden kann.

Klicken Sie auf eine Meldung, um ihr Element auszuwählen und in Sicht zu bringen. Die
Schaltflächen oben zeigen oder verbergen jede Art von Meldung.

Meldungen verschwinden von selbst, sobald ihr Problem gelöst ist: Die Prüfungen laufen nach
jeder Bearbeitung erneut, eine Meldung über ein Element verschwindet, wenn das Element weg
ist, und ein fehlgeschlagenes Speichern wird vergessen, sobald das nächste gelingt. Das ×
vor einer Meldung (oder Gruppe) verwirft sie: Sie verlässt die Liste und die Zahlen in diesem
Projekt und bleibt verworfen, wenn sie erneut gefunden wird, auch nach dem erneuten Öffnen
des Projekts. Sobald das Problem gelöst ist, wird ihr Verwerfen vergessen, sodass sie wieder
gezeigt wird, wenn sie zurückkommt. Verworfene anzeigen am Ende der Liste holt die
verworfenen Meldungen zurück. Kurze Hinweise über das gerade Getane, etwa "Geöffnet …",
erscheinen über der Ansicht; klicken Sie auf einen, um ihn zu schließen.
