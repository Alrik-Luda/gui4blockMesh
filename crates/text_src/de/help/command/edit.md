# Bearbeiten-Befehle

## undo
tip: Die letzte Bearbeitung oder die letzte Auswahländerung zurücknehmen

Nimmt die letzte Bearbeitung oder die letzte Änderung der Auswahl zurück.
Auswahländerungen ohne Bearbeitung dazwischen zählen als ein Schritt. Die Taste zu halten
öffnet stattdessen das [[help::history::WINDOW|Verlaufsfenster]]. Bei einem großen Netz kann
ein Rückgängig einen Moment dauern; ein Band zeigt dann den gerade bearbeiteten Schritt.

## redo
tip: Erneut ausführen, was zuletzt zurückgenommen wurde

Führt den zuletzt zurückgenommenen Schritt erneut aus. Die Taste zu halten öffnet das
[[help::history::WINDOW|Verlaufsfenster]].

## history
tip: Jeden aufbewahrten Schritt zeigen, um zu einem davon zurück- oder vorzugehen

Öffnet das [[help::history::WINDOW|Verlaufsfenster]], um in einem Zug zu einem aufbewahrten
Schritt zurück- oder vorzugehen.

## preferences
tip: Die Einstellungen öffnen oder schließen: Darstellung, Einheiten, Tasten und Sprache

Öffnet oder schließt das [[help::preferences::WINDOW|Einstellungsfenster]].

## delete
tip: Die gewählten Elemente löschen, und was ohne sie nicht bestehen kann
needs: Eine Auswahl. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit
  allen Teilen von zuvor Zerteiltem.

Löscht die gewählten Elemente und alles, was ohne sie nicht bestehen kann: Ein Punkt nimmt
seine Kanten, die Flächen durch ihn und die Blöcke auf ihm mit; eine Kante die Flächen und
Blöcke, die sie begrenzt; eine Fläche die Blöcke auf ihr. Ein gewählter Block nimmt auch
seine Flächen, Kanten und Ecken mit, die nichts anderes verwendet, sodass ein Nachbar
behält, was er teilt. Gelöschte Flächen verlassen ihre Patches. Es ist ein einzelner Schritt
zum Rückgängigmachen.
