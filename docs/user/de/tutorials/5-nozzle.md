# Eine Düse mit Variablen

_Last changed: 2026-12-26_

Eine konvergent-divergente Düse für achsensymmetrische Strömung. Ihre Maße sind Variablen, also
ergeben dieselben Schritte jede Düse dieser Art: Am Ende geben Sie drei Zahlen ein und haben eine
andere. Das dauert etwa 30 Minuten.

Der fertige Case liegt in [`examples/nozzle`](../../examples/nozzle/system/blockMeshDict). Legen
Sie zuerst ein neues Dictionary in Millimetern an, wie im
[ersten Tutorial](1-backward-step.md). Stellen Sie die Einheiten ein, bevor Sie eine Variable
hinzufügen: Variablen stehen in der Einheit der Datei.

## 1. Die Variablen

Öffnen Sie Netz > Variablen… und fügen Sie sechs hinzu:

| Name | Wert oder Ausdruck | |
|---|---|---|
| Rin | 20.0 | Radius am Einlass |
| Rt | 8.0 | Radius der Engstelle |
| Rout | 14.0 | Radius am Auslass |
| Lin | 2*Rin | Länge bis zur Engstelle |
| Lout | 5*Rout | Länge dahinter |
| n | 30 | Zellen von der Achse zur Wand |

![Sechs Variablen, zwei davon Ausdrücke](../../images/de/tutorial/nozzle-01-variables.png)

Schreiben Sie Längen mit Dezimalpunkt. In der Datei werden sie zu `#calc`-Einträgen von OpenFOAM,
und dort ist `7/2` gleich 3, `7.0/2` aber 3.5.

## 2. Punkte aus Ausdrücken

Der Dialog kann neben den anderen offen bleiben. Drücken Sie `Alt+1` und legen Sie sechs Punkte
an. Die Felder nehmen Variablen und Ausdrücke wie Zahlen:

| x | y | z |
|---|---|---|
| 0 | 0 | 0 |
| Lin | 0 | 0 |
| Lin + Lout | 0 | 0 |
| Lin + Lout | Rout | 0 |
| Lin | Rt | 0 |
| 0 | Rin | 0 |

![Die sechs Punkte; blaue Felder folgen einer Variablen](../../images/de/tutorial/nozzle-02-points.png)

## 3. Zwei Flächen und eine Kurve

1. Machen Sie die beiden Flächen: Wählen Sie die vier Punkte links und drücken Sie `Alt+F`, dann
   die vier rechts.
2. Drücken Sie `2`, klicken Sie auf die obere Kante links, vom Einlass zur Engstelle, und drücken
   Sie `F2`. Stellen Sie die **Form** auf **Spline** und geben Sie zwei Punkte ein: 27 9 0 und
   13 18 0, in der Richtung, die der Editor über der Tabelle nennt. Die Wand verlässt den Einlass
   nun fast waagerecht und kommt ebenso an der Engstelle an. Anwenden.

![Die Kurve des Einlaufs](../../images/de/tutorial/nozzle-03-faces.png)

## 4. Ein Keil

Achsensymmetrische Strömung rechnet OpenFOAM auf einem dünnen Keil, eine Zelle breit, der auf
beiden Seiten einer Koordinatenebene gleich weit liegt. Drehen Sie also die Flächen um den halben
Winkel zurück und ziehen Sie sie dann um den ganzen nach vorn.

1. Drücken Sie `3` und `A`, dann `R`. Drücken Sie `P`, um den Bezugspunkt zu versetzen, klicken Sie
   **In den Ursprung verschieben**, und drücken Sie wieder `P`: Die Flächen drehen sich jetzt um
   die Achse der Düse. Geben Sie `-2.5` für **x** ein.

   ![Die Flächen um 2,5° zurückgedreht](../../images/de/tutorial/nozzle-04-turned.png)

2. Drücken Sie `Esc` und `Shift+E` für **Rotieren**: Achse **X** durch `0`, `0`, `0`, `1` Segment,
   `5` als **Winkel zwischen Segmenten** und `1` Zelle je Segment.

   ![Der Schwenk bis 2,5° auf der anderen Seite](../../images/de/tutorial/nozzle-05-revolve.png)

3. Anwenden. Die Flächen haben eine Kante auf der Achse, also werden die Blöcke Keile.

## 5. Die Zellen

Drücken Sie `4`, klicken Sie auf den Einlassblock und drücken Sie `F2`:

- Die Achse entlang: `40` Zellen.
- Von der Achse zur Wand: Geben Sie `n` statt einer Zahl ein, und ein Verhältnis von `0.2` zur Wand
  hin.

Anwenden, und geben Sie dem anderen Block `70` Zellen die Achse entlang.

![Eine Zellanzahl, die einer Variablen folgt](../../images/de/tutorial/nozzle-06-cells.png)

## 6. Patches

| Patch | Typ | Flächen |
|---|---|---|
| `wedgeBack` | wedge | die beiden hinten |
| `wedgeFront` | wedge | die beiden vorn |
| `inlet` | patch | das linke Ende |
| `outlet` | patch | das rechte Ende |
| `walls` | wall | der Standard-Patch, umbenannt |

![Die Vorderseite des Keils](../../images/de/tutorial/nozzle-07-wedge-patches.png)

Die Meldungen prüfen auch Keile: Ein wedge-Patch muss eben sein und darf nicht in einer
Koordinatenebene liegen.

![Nichts zu verbessern](../../images/de/tutorial/nozzle-08-check.png)

## 7. Export

`Ctrl+E`. Da das Dictionary Variablen hat, bietet der Dialog an, nur Zahlen zu schreiben; lassen
Sie das aus. `blockMesh` macht 3300 Zellen.

![Der Exportdialog](../../images/de/tutorial/nozzle-09-export.png)

## 8. Eine andere Düse

Öffnen Sie wieder Netz > Variablen… und geben Sie `12.0` für `Rt`, `25.0` für `Rout` und `20` für
`n` ein. Nach jedem werden alle Schritte neu ausgeführt: Die Längen folgen den Radien, und der
Keil, die Zellen und die Patches gehen mit.

![Dieselben Schritte mit anderen Zahlen](../../images/de/tutorial/nozzle-10-changed.png)

Das geht im Programm, auch nachdem Sie die Datei wieder geöffnet haben, denn die Schritte stehen
darin. Ein gedrehter Punkt wird in bloßen Zahlen geschrieben: Eine Variable von Hand in der Datei
zu ändern würde nur einen Teil des Netzes bewegen. Wo jede Koordinate direkt aus einer Variablen
kommt, genügt die Änderung in der Datei.

## Weiter

[Ein Dictionary reparieren](6-repair.md) oder ein anderes aus der [Liste](README.md).
