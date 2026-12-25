# Erklärungen der Trennmeldungen

## not_split
tip: Das Netz wurde nicht getrennt

Der Grund sagt, warum:

- Die Ebene schneidet Blöcke so, dass die Teile keine Hexaeder wären: Sie muss die vier
Kanten einer Richtung jedes Blocks schneiden, den sie trifft. Verschieben oder drehen Sie die
Ebene, oder schneiden Sie die Blöcke zuerst mit [[help::command::mesh::SUBDIVIDE]].

- Zwischen den beiden Seiten liegt keine Fläche: Die Ebene verfehlt das Netz oder berührt
nur seine Außenseite.

Nichts hat sich geändert; die Blöcke im Weg sind ausgewählt.

## merging_blocks_split
tip: Trennen ist aus, solange zusammenfallende Punkte zusammengeführt werden

Trennen lässt Punkte der beiden Seiten übereinander liegen, und "Zusammenfallende Punkte
zusammenführen" würde sie beim nächsten Verschieben wieder verschweißen. Schalten Sie es
zuerst auf der Seite Bearbeiten der [[help::preferences::WINDOW|Einstellungen]] aus.

## blocks_crossed
tip: Die Ebene schneidet Blöcke falsch

Diese Blöcke werden in der Warnfarbe gezeichnet. Siehe
[[help::report::split::NOT_SPLIT|warum das Netz nicht getrennt wurde]].
