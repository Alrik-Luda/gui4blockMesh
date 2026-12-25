# Inventar

Tipps und Dokumentation des Abschnitts Inventar der Seitenleiste.

## window
title: Inventar
tip: Jedes Element des Modells, nach Typ oder als Baum, und was in keinem Block ist

Der Abschnitt Inventar unten in der Seitenleiste führt das ganze Modell auf, damit kein
Element verloren geht. Er beginnt zugeklappt; klicken Sie auf seine Überschrift, um ihn zu
öffnen. Seine erste Zeile zählt die Punkte, Kanten, Flächen und Blöcke; sind einige davon in
keinem Block, sagt eine zweite Zeile, wie viele. blockMesh vernetzt nur Blöcke, also ist ein
Punkt, eine Kante oder Fläche ohne Block entweder der Anfang von etwas noch nicht Fertigem
(eine noch nicht extrudierte Fläche) oder übrig geblieben.

Nach Typ führt die Punkte, Kanten, Flächen, Blöcke, Patches und Regionen auf, jede in einer
aufklappbaren Liste. Elemente ohne Block sind markiert, und die Überschrift ihrer Liste
zählt sie.

Nach Hierarchie zeigt das Modell als Baum: Jede Region enthält ihre Blöcke, ein Block seine
Flächen, eine Fläche ihre Kanten und eine Kante ihre zwei Punkte. Patches enthalten ihre
Flächen ebenso. In keinem Block enthält die Punkte, Kanten und Flächen ohne Block.

Den Zeiger auf einem Eintrag ruhen zu lassen hebt ihn in der Ansicht hervor, ein Klick wählt
ihn (der Abschnitt Element darüber zeigt ihn dann), und Shift mit Klick fügt ihn den
gewählten Elementen hinzu oder nimmt ihn heraus. Gewählte Elemente sind in den Listen
hervorgehoben. Der Abschnitt scrollt selbst, wenn die Listen lang sind.

## by_type
tip: Jedes Element nach seinem Typ aufführen: Punkte, Kanten, Flächen, Blöcke, Patches, Regionen

## by_hierarchy
tip: Das Modell als Baum zeigen: Regionen enthalten Blöcke, Blöcke Flächen, Flächen Kanten, Kanten Punkte
