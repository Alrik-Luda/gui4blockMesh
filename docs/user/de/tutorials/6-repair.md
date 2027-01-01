# Ein Dictionary reparieren

_Last changed: 2026-12-26_

Ein von Hand geschriebenes Dictionary: ein Kanal mit einem Abzweig von unten. Es enthält fünf
Fehler, und blockMesh bricht beim ersten ab, auf den es trifft. Die Meldungen zeigen alle auf
einmal. Das dauert etwa 15 Minuten.

Kopieren Sie den Ordner [`examples/repair`](../../examples/repair/system/blockMeshDict) und öffnen
Sie mit `Ctrl+O` das `blockMeshDict` in seinem Ordner `system`. Das Ergebnis liegt in
[`examples/repair-finished`](../../examples/repair-finished/system/blockMeshDict).

## 1. Was falsch ist

Öffnen Sie mit `F9` die Meldungen.

![Vier Fehler, zwei Warnungen und vier Hinweise](../../images/de/tutorial/repair-01-reports.png)

| Meldung | Was sie bedeutet |
|---|---|
| Eine Fläche von Patch `outlet` passt zu keiner Blockfläche | Eine falsche Punktnummer in der Liste seiner Flächen |
| Zwei Blöcke teilen eine Kante, geben ihr aber 10 und 8 Zellen | Der Abzweig hat eine andere Zellanzahl als der Kanal |
| Ein Block ist umgestülpt | Seine Ecken stehen in der falschen Reihenfolge |
| 3 äußere Flächen ohne Patch | Der Auslass, und zwei Flächen, die niemand erwartet |
| Die Zellgröße springt um den Faktor 4 | Der Abzweig hat zu wenige Zellen |
| Die Punkte 8 und 12 liegen an derselben Stelle (ein Hinweis) | Der Auslassteil hat eigene Punkte, hängt also nicht am Rest |

Ein Klick auf eine Meldung wählt das Element, um das es geht, und holt es ins Bild.

## 2. Der umgestülpte Block

Klicken Sie auf die Meldung "Block … ist umgestülpt".

![Der Block der Meldung, gewählt](../../images/de/tutorial/repair-02-inside-out.png)

Wählen Sie Netz > Punkte neu ordnen. Der Block behält Lage und Form; seine Ecken werden so
aufgezählt, dass x1, x2 und x3 entlang x, y und z laufen. Die Meldung ist weg.

## 3. Die Zellen, die nicht zusammenpassen

Drücken Sie `4`, klicken Sie auf den Abzweig und drücken Sie `F2`. Quer zur Strömung, von vorn nach
hinten, hat er 8 Zellen und der Kanal 10. Geben Sie `10` ein, und Anwenden.

![Zehn Zellen, wie im Kanal](../../images/de/tutorial/repair-03-counts.png)

## 4. Der fehlende Auslass

Drehen Sie die Ansicht zum rechten Ende. Drücken Sie `P` und klicken Sie auf die Endfläche. Wählen
Sie `outlet` aus der Liste im Dialog, denn den Patch gibt es, er hat nur keine Fläche, und drücken
Sie `Enter`. `P` schließt den Dialog.

![Die Fläche für den Auslass](../../images/de/tutorial/repair-04-outlet.png)

Die Meldung dazu bleibt stehen, denn sie sagt, was beim Öffnen der Datei war. Das × daneben räumt
sie weg.

## 5. Zwei Teile, die sich nur berühren

Der Auslassteil und der Kanal liegen aneinander, aber blockMesh verbindet Blöcke über ihre Punkte,
und hier hat jede Seite eigene. So ein Netz hätte mitten im Kanal eine Wand, und außer den vier
Hinweisen sagt es nichts.

1. Drücken Sie `1` und `B`, schauen Sie von vorn (`Alt+1`) und ziehen Sie einen Rahmen um die
   Punkte, an denen sich die beiden Teile treffen. Acht sind gewählt.
2. Wählen Sie Netz > Punkte zusammenführen…, dann **nur die näher als**, und geben Sie `0.01` ein.
   Anwenden.

![Acht Punkte, vier Stellen](../../images/de/tutorial/repair-05-merge.png)

Aus den vier Paaren werden vier Punkte, und aus den beiden unerwarteten Flächen eine im Inneren.

## 6. Der Sprung in der Größe

Eine Warnung ist übrig. Mit gezeigten Zellen (`F4`) sieht man es: Die Zellen des Abzweigs sind
viermal so lang wie die des Kanals.

![Lange Zellen im Abzweig](../../images/de/tutorial/repair-06-jump.png)

Klicken Sie auf den Abzweig, drücken Sie `F2` und geben Sie ihm der Länge nach `20` Zellen.

![Gleichmäßige Zellen](../../images/de/tutorial/repair-07-cells.png)

## 7. Export

![Nichts mehr zu melden](../../images/de/tutorial/repair-08-clean.png)

Drücken Sie `Ctrl+E`. Der Dialog sagt, dass die Kommentare des Originals in der neuen Datei nicht
erhalten bleiben. Das Original bleibt als `blockMeshDict.gui4blockMesh.bak` daneben liegen.

![Der Exportdialog](../../images/de/tutorial/repair-09-export.png)

`blockMesh` macht jetzt 8000 Zellen, und `checkMesh` findet ein zusammenhängendes Gebiet.

## Weiter

[Ein CAD-Teil](7-cad-part.md) oder ein anderes aus der [Liste](README.md).
[Meldungen](../reports.md) erklärt jede Meldung mit Ursache und Abhilfe.
