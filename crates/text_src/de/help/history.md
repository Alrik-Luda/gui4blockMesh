# Verlauf

Hilfe zum Verlaufsfenster.

## window
title: Verlauf
tip: Jeder aufbewahrte Schritt: einen anklicken, um zu ihm zurück- oder vorzugehen

Das Verlaufsfenster führt jeden aufbewahrten Schritt auf, vom ältesten aufbewahrten Stand
an, und markiert den Schritt, an dem Sie stehen. Klicken Sie auf einen Schritt, um in einem
Zug zu ihm zurück- oder vorzugehen. Öffnen Sie es mit [[help::command::edit::HISTORY]], oder
indem Sie die Taste von [[help::command::edit::UNDO]] oder [[help::command::edit::REDO]]
halten.

Änderungen am Netz und an der Auswahl teilen sich einen Verlauf. Eine Folge von
Auswahländerungen ohne Bearbeitung dazwischen zählt als ein Schritt, sodass Rückgängig die
Auswahl von vor der letzten Änderung zurückbringt und das nächste Rückgängig die von vor der
Folge. Wie viele Schritte aufbewahrt werden, steht in den
[[help::preferences::WINDOW|Einstellungen]]; die ältesten werden vergessen.
