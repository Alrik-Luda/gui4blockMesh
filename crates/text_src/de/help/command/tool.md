# Werkzeugbefehle

## box
tip: Mit einem Rahmen auswählen, oder zum Auswahlwerkzeug zurückkehren

Startet das Rahmenwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ziehen Sie einen Rahmen
in der Ansicht: Die Elemente der aktuellen Art darin werden die Auswahl. Halten Sie beim
Ziehen Shift, um sie stattdessen umzuschalten. In Oberfläche zählt nur, was Sie sehen:
Punkte, Kanten und Flächen brauchen alle ihre Punkte in Sicht. Ein Block zählt, wenn alle
seine Ecken im Rahmen liegen und eine davon in Sicht ist, da seine hinteren Ecken immer
hinter seinen eigenen Flächen liegen. Im Röntgenmodus zählt alles darin.

## box_toggle
tip: Die Auswahl dessen umschalten, was ein Rahmen umschließt, oder zum Auswahlwerkzeug zurückkehren

Startet das Rahmenwerkzeug im umschaltenden Modus, oder kehrt zum Auswahlwerkzeug zurück.
Jedes Element im Rahmen kippt: Ausgewählte werden herausgenommen, die anderen hinzugefügt.
Das deckt Hinzufügen und Herausnehmen ab.

## lasso
tip: Mit einem Lasso auswählen (noch nicht verfügbar)

Die Lasso-Auswahl ist geplant, aber noch nicht verfügbar.

## select
tip: Zum Auswahlwerkzeug zurückkehren; in einem Werkzeugdialog nur den Dialog verlassen; beim Ziehen nur das Ziehen abbrechen

Kehrt zum Auswahlwerkzeug zurück, in dem ein Klick wählt, was unter dem Zeiger ist. Es tut
weniger, wenn es etwas Kleineres zu verlassen gibt: Im
[[help::tool_dialog::WINDOW|Werkzeugdialog]] verlässt es nur den Dialog, beim Ziehen nimmt es
nur das Ziehen zurück, und mit einer ausstehenden Änderung im Abschnitt Element verwirft es
nur diese Änderung.
