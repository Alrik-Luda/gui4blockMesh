# Erklärungen der Unterteilungsmeldungen

## not_subdivided
tip: Ein Schnitt ließ sich nicht ausführen

Ein Schnitt läuft als Ring durch jeden Block entlang von ihm, damit die Nachbarn weiter
zusammenpassen. Der Grund sagt, wo das scheitert:

- Der Ring trifft eine Kante oder einen Block, den er schon an anderer Stelle schneidet,
oder würde einen Block in zwei Richtungen schneiden: Die Blöcke sind so angeordnet, dass der
Ring auf sich selbst zurückkommt. Schneiden Sie anderswo, oder schneiden Sie die Blöcke in
einer anderen Richtung.

- Die Kante gehört zu keinem Block: Nur Blockkanten können geschnitten werden.

- Eine Fläche, die der Ring nur auf einer Seite kreuzt: Eine lose Fläche liegt an den
Blöcken. Löschen Sie sie, oder bauen Sie ihren Block.

Nichts hat sich geändert.

## not_joined
tip: Zwei Blöcke ließen sich nicht verbinden

Verbinden braucht zwei Blöcke, die eine Fläche mit vier Ecken teilen, in derselben
[[help::glossary::CELL_ZONE|Region]] liegen und zusammen ein einwandfreies Hexaeder ergeben,
und die Punkte der gemeinsamen Fläche dürfen zu nichts anderem gehören. Der Grund nennt, was
fehlt. Eine Seite, deren Flächen in zwei verschiedenen Patches liegen, lässt sich ebenfalls
nicht verbinden: Weisen Sie sie zuerst einem Patch zu.

## pick_two_blocks
tip: Verbinden braucht genau zwei gewählte Blöcke

Wählen Sie die zwei Blöcke, mit dem Blockfilter ([[help::command::selection::FILTER_BLOCKS]]),
und verbinden Sie sie dann.
