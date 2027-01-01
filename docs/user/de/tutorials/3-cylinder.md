# Umströmung eines Zylinders

_Last changed: 2026-12-26_

Der Kanal des Benchmarks "Flow around a cylinder" (Schäfer und Turek, 1996): 2,2 m lang und 0,41 m
hoch, mit einem Zylinder von 0,1 m bei 0,2; 0,2. Diesmal bauen Sie die Blöcke selbst, aus Punkten:
vier um den Zylinder und einen dahinter. Das dauert etwa 25 Minuten.

Der fertige Case liegt in [`examples/cylinder`](../../examples/cylinder/system/blockMeshDict).
Legen Sie zuerst ein neues Dictionary an und lassen Sie es bei Metern.

## 1. Der Zylinder aus einem Punkt

1. Drücken Sie `Alt+1` für den Blick von vorn und legen Sie den Punkt 0.25 0.2 0 an: `Alt+V`, dann
   die drei Koordinaten im Dialog des Schritts. Der kleine Anker am Punkt heißt, dass sein Ort
   eingegeben ist: Beziehungen bewegen ihn nie.
2. Drücken Sie mit dem gewählten Punkt `Shift+E` für **Rotieren**. Wählen Sie die Achse **Z** durch
   `0.2`, `0.2`, `0`, haken Sie **Volle Umdrehung** an und geben Sie `4` **Segmente** ein.

![Ein Punkt, der gleich ein Kreis wird](../../images/de/tutorial/cylinder-01-revolve.png)

3. Anwenden. Aus dem Punkt sind vier Punkte und vier Bögen geworden, genau rund.

## 2. Um 45° gedreht

Die Blöcke sollen sich an den Ecken des Kanals treffen, also müssen die Punkte auf den Diagonalen
liegen. Drücken Sie `1` und `A`, um alle vier Punkte zu wählen, `R` zum Drehen, und geben Sie `45`
in das Feld **z** des Werkzeugdialogs ein. Der Bezugspunkt ist die Mitte der Auswahl, also die des
Zylinders.

![Die vier Punkte auf den Diagonalen](../../images/de/tutorial/cylinder-02-turned.png)

`Esc` legt das Werkzeug weg.

## 3. Das Quadrat darum

Legen Sie die Punkte 0 0 0, 0.4 0 0, 0.4 0.41 0 und 0 0.41 0 an. Dann die vier Flächen zwischen
Quadrat und Zylinder: Wählen Sie die beiden Punkte rechts am Zylinder und die beiden rechten Ecken
des Quadrats, und drücken Sie `Alt+F`.

![Vier Punkte für die erste Fläche](../../images/de/tutorial/cylinder-03-points.png)

Eine Fläche macht die Kanten, die ihr fehlen, und nimmt die, die es gibt, hier den Bogen. Machen
Sie dasselbe oben, links und unten.

![Der Ring aus vier Flächen](../../images/de/tutorial/cylinder-04-faces.png)

Sie sind schraffiert, weil sie noch zu keinem Block gehören.

## 4. Blöcke

1. Drücken Sie `3` und `A`, um die vier Flächen zu wählen, dann `E`. Geben Sie `0.01` als **Tiefe**
   und `1` als **Zellen entlang** ein: eine Zelle dick, für ein 2D-Netz.

   ![Die Scheibe](../../images/de/tutorial/cylinder-05-slab.png)

2. Wählen Sie die Fläche rechts an der Scheibe (x = 0,4), drücken Sie `E` und geben Sie `1.8` und
   `80` ein.

   ![Der Kanal hinter dem Ring](../../images/de/tutorial/cylinder-06-channel.png)

## 5. Die Zellen

Drücken Sie `4`, klicken Sie auf den Block unter dem Zylinder und drücken Sie `F2`. Geben Sie
beiden Richtungen in der Ebene `32` Zellen. In der zwischen Zylinder und Wand soll die letzte Zelle
achtmal so groß sein wie die erste: ein **Verhältnis** von `8`, wenn der Pfeil vom Zylinder weg
zeigt, `0.125`, wenn er zu ihm zeigt. Anwenden.

![Die Zellen des Blocks darunter](../../images/de/tutorial/cylinder-07-cells.png)

Die anderen drei Blöcke des Rings teilen die Kanten vom Zylinder nach außen, folgen in dieser
Richtung also. Um den Zylinder herum hat jeder seine eigene Anzahl: Geben Sie auch dem linken,
rechten und oberen Block `32`. Der Kanal bekommt `100` Zellen entlang x mit einem Verhältnis von
`2.5`, stromab wachsend.

![Die Zellteilung](../../images/de/tutorial/cylinder-08-divisions.png)

## 6. Patches

Drücken Sie `P` und weisen Sie zu:

| Patch | Typ | Flächen |
|---|---|---|
| `cylinder` | wall | die vier im Loch |
| `inlet` | patch | das linke Ende |
| `outlet` | patch | das rechte Ende |
| `walls` | wall | die beiden oben und die beiden unten |

![Die Flächen des Zylinders und der Dialog Zuweisen](../../images/de/tutorial/cylinder-09-assign.png)

Vorder- und Rückseite bleiben für den Standard-Patch. Klicken Sie in der Legende mit der rechten
Maustaste auf `defaultFaces`, **Standard-Patch bearbeiten…**, nennen Sie ihn `frontAndBack` mit dem
Typ `empty`, und Anwenden.

## 7. Prüfen und exportieren

Die Meldungen (`F9`) zeigen nur den Hinweis zum Standard-Patch.

![Nichts zu verbessern](../../images/de/tutorial/cylinder-10-check.png)

`Ctrl+E`, **Exportieren**, `blockMesh`: 7296 Zellen.

![Der Exportdialog](../../images/de/tutorial/cylinder-11-export.png)

## Zum Ausprobieren

Klicken Sie auf den ersten Schritt und geben Sie dem Punkt ein anderes x, etwa 0.27: Der Zylinder
bekommt einen Radius von 0,07, denn alle Schritte danach werden neu ausgeführt.

## Weiter

[Ein Profil im C-Netz](4-aerofoil.md) oder ein anderes aus der [Liste](README.md).
