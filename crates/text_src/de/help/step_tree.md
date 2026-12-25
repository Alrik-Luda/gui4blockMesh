# Schrittbaum

Tipps und Dokumentation des Schrittbaums und des Dialogs eines Schritts.

## window
title: Schritte
tip: Die Schritte, mit denen das Netz entstand, und welcher auf welchem aufbaut

Jeder Schritt hat eine Zeile, der älteste steht oben. Eine Linie führt von einem Schritt zu
denen, die benutzen, was er erzeugt hat; ein Schritt, der nichts benutzt, beginnt einen
eigenen Zweig. Lassen Sie den Mauszeiger auf einem Schritt ruhen, um zu sehen, was er tut,
und klicken Sie ihn an, um ihn mit seinen Werten zu öffnen. Ein voller Punkt ist ein
Schritt, der ausgeführt wird, ein leerer einer, der es nicht wird.

Ein Rechtsklick auf einen Schritt unterdrückt ihn: Er wird nicht ausgeführt, und auch die
Schritte nicht, die ohne das von ihm Erzeugte nicht auskommen. Alle anderen bleiben: Wo ein
Schritt mit mehreren Elementen dasselbe tut, genügt eines, das übrig ist. Was ein Werkzeug
braucht, steht in dieser Hilfe bei ihm. Führen Sie ihn wieder aus, kommen auch sie von selbst
zurück. Ausblenden nimmt das von einem Schritt Erzeugte nur aus der Ansicht; es bleibt im Netz,
lässt sich aber nicht wählen.

*Baum* und *Liste* oben zeigen dieselben Schritte auf zwei Weisen: mit den Linien, oder
untereinander mit dem, was jeder tut, neben seinem Namen.

Was in der Datei war, als Sie sie geöffnet haben, steht zuerst: ein Schritt für jeden Punkt,
jeden Block, jede gebogene Kante, jedes Patch und jede Beziehung, nach Art zusammengeklappt, mit
den Nummern des Dictionarys. Ein Klick auf eine Art klappt sie auf. Diese Schritte lassen sich
wie Ihre eigenen ändern und unterdrücken: Unterdrücken Sie einen Block, um das Netz ohne ihn zu
sehen, oder geben Sie für einen Punkt einen anderen Ort ein.

Verschieben, drehen oder skalieren Sie dieselben Elemente noch einmal, geht es im selben
Schritt weiter, bis ein anderer Schritt sie benutzt: Ein Punkt, der viermal verschoben wird,
bis er sitzt, ist ein Verschieben, und die Felder des Werkzeugs zeigen die Summe. Ein Klick auf
einen solchen Schritt nimmt sein Werkzeug wieder auf. Auch ein Löschen ist ein Schritt;
unterdrückt bringt es zurück, was es entfernt hat.

Muster, Rotieren, Unterteilen, Trennen, Blöcke verbinden und Punkte zusammenführen richten Sie
in ihren eigenen Fenstern ein; einmal angewendet, stehen ihre Werte im Schritt. Zerteilt ein
früherer Schritt, was ein späterer bekommen hat, wirkt der spätere auf alle Teile; verbindet er
es oder führt er es zusammen, auf das, was daraus wurde.

Auch die Form einer Kante, [[help::glossary::CELL_COUNT|Zellen]] und Gradierungen sowie die
Länge eines Blocks sind Schritte. Setzen Sie dasselbe am selben Element noch einmal, geht es im
selben Schritt weiter. Eine Form geht mit, wenn ein früherer Schritt ihre Kante verschiebt,
dreht oder streckt. Zerteilt ein früherer Schritt die Kante oder den Block, geht eine gerade
oder projizierte Form auf alle Teile über; Kurven, Zellen, Gradierungen und Längen werden nicht
ausgeführt, denn sie galten dem Ganzen.

Auch Patches, Regionen, Referenzen und Vorlagen sind Schritte. Eine Referenzebene oder
Referenzachse folgt den Elementen, aus denen sie entstand, und was auf sie gefangen oder um sie
gemustert wurde, folgt ihr. Ändern Sie den Namen eines Patches oder einer Referenz in ihrem
Schritt, arbeiten die späteren Schritte mit dem neuen Namen weiter. Eine Vorlage kann andere
Größen bekommen; was auf ihr steht, bleibt.

Auch Beziehungen, Sperren, Anker und nicht konforme Kopplungen sind Schritte. Eine Beziehung wirkt
auf die Schritte nach ihr weiter: Unterdrücken Sie sie, bleiben diese, aber was ihr gefolgt ist,
geht nicht mehr mit. Ihr Wert, ihre Rollen und die Weise, auf die sie gilt, lassen sich in ihrem
Schritt ändern. Beendet eine Bearbeitung eine Beziehung, weil sie nicht mehr passt oder weil Sie
Beziehungen im Weg brechen lassen, steht vor der Bearbeitung ein Schritt "Beziehung entfernen";
unterdrücken Sie beide, um sie zurückzuholen. Was gelöscht wird, nimmt seine Beziehungen ohne
eigenen Schritt mit.

[[help::variables::WINDOW|Variablen]] sind keine Schritte: Es gibt eine Tabelle für das ganze
Netz. Ein neuer Wert führt alle Schritte noch einmal aus, und ein neuer Name geht in jeden
Schritt, der die Variable benutzt. Eine Variable, die ein Schritt benutzt, auch ein
unterdrückter, lässt sich nicht entfernen. Ein Schritt, der mit dem neuen Wert nicht möglich ist,
wird nicht ausgeführt, bis ein anderer Wert passt.

Ein Export behält die Schritte als Kommentare im Dictionary, sodass sie beim Öffnen der Datei
wieder da sind, auch unterdrückte. Wurde die Datei inzwischen außerhalb des Programms geändert,
folgen ihr die Schritte, so weit sie können: Verschobene Punkte werden ein Schritt "Außerhalb
geändert" am Ende, Hinzugefügtes wird zu Schritten, die es erzeugen, andere Zellen,
Gradierungen, Kantenformen, Patches, Regionen, Beziehungen, Sperren und Kopplungen werden zu
Schritten, die sie setzen, und Schritte, deren Elemente fehlen, werden unterdrückt.

## opened_file
tip: Was in der Datei war, als sie geöffnet wurde: Einheiten, Variablen, Geometrie und Referenzen, und ihre Elemente als Schritte darunter; ein Klick zeigt sie oder klappt sie zu

## step
title: Der Dialog eines Schritts
tip: Die Werte dieses Schritts; ein neuer führt ihn und die Schritte danach noch einmal aus

Ein Wert gilt, sobald Sie sein Feld verlassen, jeder als eigener Schritt zum
Rückgängigmachen; die Form einer Kante, eine Gradierung, eine Kopplung sowie Name, Typ und
Gruppen eines Patches warten auf Anwenden. Als *gewählt* bezeichnete Punkte gehören zu einem früheren Schritt: Ändern
Sie sie dort. Koordinaten und [[help::glossary::CELL_COUNT|Zellen]] nehmen
[[help::variables::WINDOW|Variablen]] und Ausdrücke an und folgen ihnen.

Ein Verschieben geht entlang jeder Achse *um* eine Strecke oder *auf* einen Ort; ein Punkt,
der auf einen anderen gefangen wurde, geht *auf* ihn, wo auch immer der dann ist. Eine Drehung
oder Skalierung wirkt um die Mitte der Auswahl, wo auch immer die dann ist, oder um den
Drehpunkt, den Sie gesetzt haben; auf einen Punkt gesetzt, folgt er diesem.

## by_or_to
tip: Ob die Punkte um diese Strecke oder an diesen Ort gehen; umgestellt bleiben sie, wo sie sind

## anchored
tip: Beziehungen lassen diese Punkte, wo sie sind, wie jeden eingegebenen oder gefangenen Punkt

## opened_kind
tip: Elemente der geöffneten Datei, je ein Schritt; ein Klick zeigt sie oder klappt sie zu

## as_tree
tip: Die Schritte mit Linien von jedem zu denen, die benutzen, was er erzeugt hat

## as_list
tip: Die Schritte der Reihe nach, mit dem, was jeder tut
