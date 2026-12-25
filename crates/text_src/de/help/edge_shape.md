# Kantenform

Tipps, Hinweise und Dokumentation der Kantenform.

## set_radius
title: Radius: Setzen
tip: Der Bogen nimmt diesen Radius an, auf der Seite, zu der er sich jetzt wölbt
hint: Die Enden bleiben, wo sie sind, und der Bogen geht weiter den kurzen oder den langen Weg herum. Ein Radius unter dem halben Abstand der Enden ist nicht erreichbar.

## flip_arc
title: Umkehren (den Bogen)
tip: Zur anderen Seite wölben

## remove_point
title: 🗑 (ein Punkt)
tip: Diesen Punkt entfernen

## add_point
tip: Ein Punkt zwischen dem letzten und dem Ende, auf der Kurve

## spread_points
title: … Punkte gleichmäßig verteilen
tip: Setzt so viele Punkte gleichmäßig entlang der Kurve, wie sie jetzt ist
hint: Die Kurve behält ihren Verlauf; nur die Punkte wandern entlang. Nützlich, nachdem Punkte ungleichmäßig gezogen wurden.

## project_window
title: Kanten projizieren
tip: Die Geometrie wählen, auf die die gewählten Kanten projiziert werden

Das Fenster Kanten projizieren wählt die [[help::glossary::GEOMETRY|Geometrie]], der die
gewählten Kanten folgen. Öffnen Sie es mit [[help::command::mesh::EDGE_PROJECT]].

**Auf Oberflächen** (`project`) legt jede Kante auf eine Oberfläche. Mit einer zweiten
gewählten Oberfläche ("und") folgt die Kante der Linie, wo sich die beiden treffen.

**Auf eine Kurve** (`projectCurve`) tut dasselbe, aber wenn eine Oberfläche ein extrudierter
Kreis ist, etwa ein entlang einer Kurve gebogenes Rohr, setzt blockMesh die Punkte der Kante
nach ihrer Lage entlang dieser Kurve. Das hält sie gleichmäßig verteilt, wo eine einfache
Projektion sie zusammendrängen könnte.

blockMesh projiziert die Kanten, wenn es das Netz baut. In der Ansicht wird eine projizierte
Kante entlang der Oberfläche gezeichnet, solange ihre Geometrie angezeigt wird, und sonst
gerade und gestrichelt. Das Dictionary braucht dafür Geometrie; ohne sie sagt es das
Fenster.
