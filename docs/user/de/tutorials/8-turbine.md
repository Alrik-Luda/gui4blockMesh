# Eine kleine Turbine

_Last changed: 2027-01-01_

Ein Gang durch gui4blockMesh, vom leeren Dictionary bis zum Netz, das blockMesh machen kann. Sie
bauen eine kleine Rohrturbine: ein **Einlassrohr**, eine stehende **Nabenkappe** mit einer Spitze,
einen **Rotor** mit zwölf Schaufeln und Spalt an den Spitzen und einen **Auslassring** um die
Nabe. Unterwegs begegnet Ihnen fast jedes Werkzeug: Anker, Flächen und Blöcke, Extrudieren und
Rotieren, Beziehungen, Zusammenführen, Spiegeln, polare Kopien, Unterteilen, Drehen und Skalieren,
Zellen und Gradierung, Regionen, Patches und nicht-konforme Kopplungen.

Das dauert etwa zwei Stunden. Ist das Programm neu für Sie, machen Sie vorher
[das erste Tutorial](1-backward-step.md);
[was alle Tutorials voraussetzen](README.md#was-alle-voraussetzen) gilt auch hier. Der fertige
Case liegt in [`examples/turbine`](../../examples/turbine/system).

## Die Turbine

![Der Strömungsweg der Turbine, mit der Schaufel und den Stirnansichten](../../images/de/tutorial/turbine-00-drawing.svg)

Alles ist in Millimetern, um die z-Achse, und strömt nach +z.

- **Einlassrohr**: Ø100, als O-Grid vernetzt. Sein Kern ist 2 × 2 geteilt, und der mittlere Punkt
  des Kerns ist die Spitze der Nabenkappe im Ursprung.
- **Nabenkappe**: ein Kegel mit 90° Spitze, der bei z = 60 in Ø80 übergeht. Sie steht still: Sie
  schützt das Lager. Die äußeren Blöcke des O-Grids laufen über sie weiter.
- **Rotor**: z = 60 bis 110, zwischen zwei nicht-konformen Interfaces. Die Nabe steigt entlang der
  Schaufel (z = 65 bis 105) von Ø80 auf Ø120, und das Gehäuse weitet sich mit, sodass die
  Strömungsfläche gleich bleibt. Zwölf Schaufeln, jede 5° dick, von der Achsrichtung an der
  Vorderkante auf 30° an der Hinterkante gekrümmt, mit 0,5 mm Spalt zwischen Spitze und Gehäuse.
  Er dreht sich: Seine Blöcke bilden die Zellzone `rotor`.
- **Auslassring**: Ø120 bis Ø156,2, bis z = 210.
- **Letzter Schritt**: Ein- und Auslass werden auf fünf Durchmesser verlängert: der Einlass bis
  z = −500, der Auslass um 5 × (156,2 − 120) = 181 bis z = 391.

Sie bauen ein Viertel des Rohrs und eine Schaufelpassage und kopieren sie um die Achse; der
Auslassring geht in einem Schritt herum.

## Vorbereitung

### 1. Ein neues Dictionary

Legen Sie in einem Ordner `turbine` ein neues Dictionary `system/blockMeshDict` an und öffnen Sie
Bearbeiten > Einstellungen… (`Ctrl+Comma`):

1. Stellen Sie auf der Seite **Allgemein** die **Anzeigeeinheit** und die **Einheit beim
   Schreiben** auf `mm`, jeweils mit dem Haken für dieses Projekt.
2. Haken Sie auf der Seite **Bearbeiten** bei **Flächen und Blöcke schließen** "automatisch" an,
   sodass vier Kanten um eine Fläche die Fläche ergeben.

![Flächen, die sich von selbst schließen](../../images/de/tutorial/turbine-01-editing.png)

### 2. Die Spitze der Kappe, im Ursprung

Die Spitze der Nabenkappe ist der Ursprung, auf der Achse. Jede spätere Drehung und Kopie geht um
sie.

1. Drücken Sie `Alt+1` für den Blick von vorn, die z-Achse entlang.
2. Drücken Sie `Alt+V` (Netz > Erstellen > Punkt). Ein Punkt erscheint, und rechts der Dialog
   seines Schritts. Geben Sie `0`, `0`, `0` für x, y und z ein und drücken Sie `Enter`.

Ein Punkt, dessen Ort Sie eingegeben haben, ist verankert: Nur noch Sie bewegen ihn. `Enter` tut das
auch dort, wo im Feld schon die richtige Zahl steht.

![Die Spitze, verankert](../../images/de/tutorial/turbine-02-anchored.png)

Ein Anker zeigt sich als kleines Zeichen am Punkt; Ansicht > Beziehungsmarken blendet sie aus, was die
Ansicht frei hält. Die Bilder ab hier sind ohne sie aufgenommen.

## Teil 1: das Einlassrohr und die Kappe

Sie bauen ein Viertel des Rohrs, von 0° bis 90°: das Viertel des Kerns und einen äußeren Block, den
Sie spiegeln, um den zweiten zu bekommen.

### 3. Der Kern des Einlasses

Legen Sie vier Punkte der Einlassfläche bei z = −100 an, jeden wie den Ursprung (`Alt+V` und drei
Koordinaten):

| Punkt | x | y | z |
|---|---|---|---|
| Kernmitte | 0 | 0 | −100 |
| Kernseite bei 0° | 17 | 0 | −100 |
| Kernecke | 15 | 15 | −100 |
| Kernseite bei 90° | 0 | 17 | −100 |

Verbinden Sie sie mit Kanten: Wählen Sie zwei Punkte (einen anklicken, den anderen mit `Shift`) und
drücken Sie `Alt+E`. Gehen Sie um das Viertel des Kerns: Mitte, Seite bei 0°, Ecke, Seite bei 90°,
zurück zur Mitte. Der geschlossene Zug aus vier Kanten wird eine Fläche.

### 4. Die Wand

Legen Sie den Punkt `50 0 −100` auf der Wand an. Der Rest der Wand ist dieser Punkt, gedreht:

1. Drücken Sie mit dem gewählten Punkt `Shift+E` (Netz > Form > Rotieren).
2. Stellen Sie **Achse** Z durch `0`, `0`, `0`, **Segmente** `1` und **Winkel zwischen Segmenten**
   `45` ein.

   ![Die Wand aus einem gedrehten Punkt](../../images/de/tutorial/turbine-03-wall.png)

3. Anwenden. Sie bekommen den Punkt bei 45° und den Bogen zwischen beiden, genau rund, wo
   eingegebene Koordinaten gerundet wären.

Verbinden Sie die Seite bei 0° mit der Wand bei 0° und die Wand bei 45° mit der Ecke. Die zweite
Fläche schließt sich.

![Die beiden Flächen des Einlasses](../../images/de/tutorial/turbine-04-inlet.png)

Der Kern behält gerade Seiten, was Tipparbeit spart; nur die Wand ist gekrümmt.

### 5. Das Rohr

Drücken Sie `3` für Flächen, wählen Sie beide (`Shift`+Klick auf die zweite) und drücken Sie `E`
(Netz > Form > Extrudieren). Die Blöcke wachsen auf Sie zu, nach +z. Geben Sie `100` als **Tiefe**
und `25` als **Zellen entlang** ein. Der Bogen geht mit ans ferne Ende.

![Das Viertel des Rohrs, bis z = 0 extrudiert](../../images/de/tutorial/turbine-05-pipe.png)

### 6. Eine Spitze, nicht zwei

Die Mitte des Kerns ist im Ursprung angekommen, wo schon die verankerte Spitze ist: Zwei Punkte
liegen nun aufeinander. Führen Sie sie zusammen:

1. Drücken Sie `1` für Punkte. Lassen Sie den Zeiger auf dem Ursprung ruhen, bis sich die Scheibe
   des Stapels öffnet, und klicken Sie darin mit `Shift` beide Punkte an.
2. Wählen Sie Netz > Punkte zusammenführen…, dann **in einen von ihnen, wo er ist**, den
   verankerten Punkt (den zuerst angelegten, mit der kleineren Nummer), und Anwenden.

![Das Ende des Kerns geht in die verankerte Spitze](../../images/de/tutorial/turbine-06-merge.png)

### 7. Der Kegel

Das ferne Ende des Kerns wird der Kegel der Kappe: Bei 90° Spitze liegt jeder Punkt so weit in z,
wie er von der Achse entfernt ist. Wählen Sie die drei Punkte am Ende des Kerns, die nicht die
Spitze sind, einzeln, und geben Sie im Abschnitt **Element** ihr neues z ein:

| Punkt | neues z |
|---|---|
| 17 0 0 | 17 |
| 15 15 0 | 21.21 |
| 0 17 0 | 17 |

![Der Kern endet auf dem Kegel der Kappe](../../images/de/tutorial/turbine-07-cone.png)

### 8. Die Fläche am Rotoreinlass

Der äußere Block geht über der Kappe weiter, bis zum Rotoreinlass bei z = 60. Machen Sie seine
ferne Fläche, dann den Block zwischen den beiden Flächen:

1. Legen Sie die Punkte `40 0 60` (Nabe) und `64.03 0 60` (Gehäuse) an und verbinden Sie sie mit
   `Alt+E`.
2. Drücken Sie `2`, wählen Sie diese Kante und rotieren Sie sie wie die Wand: `Shift+E`, Z durch den
   Ursprung, ein Segment von `45`°. Eine Kante überstreicht eine Fläche, mit einem Bogen an der Nabe
   und einem am Gehäuse.
3. Drücken Sie `3`, wählen Sie die schräge Fläche am fernen Ende des äußeren Rohrblocks (von der
   Kante des Kerns auf dem Kegel bis zur Rohrwand bei z = 0) und mit `Shift` die neue Fläche dazu.

![Die schräge Fläche und die am Rotoreinlass, gewählt](../../images/de/tutorial/turbine-08-cap-faces.png)

### 9. Der Block über der Kappe

1. Drücken Sie `Alt+B` (Netz > Erstellen > Block): Der Block zwischen den beiden Flächen
   erscheint.
2. Formen Sie seine beiden Kanten über der Kappe. Wählen Sie jede und dann Netz > Kantenform >
   Bogen. Dann machen Sie mit einer Beziehung die Kante von `17 0 17` nach `40 0 60` tangential zur
   Kante des Kernblocks in derselben Ebene: Öffnen Sie Netz > Beziehungen > Beziehungen und
   Sperren…, wählen Sie zuerst die Kante des Kernblocks von `0 0 0` nach `17 0 17`, mit
   `Shift`+Klick die Kante von `17 0 17` nach `40 0 60`, und klicken Sie **Tangential**.
3. Die Kante bei 45° hat keinen solchen Nachbarn, also geben Sie ihr für einen Moment einen. Machen
   Sie mit `Alt+E` eine vorläufige Hilfskante zwischen `0 0 0` und `15 15 21.21`. Die Fläche, die
   sie kreuzt, ist schon fertig und behält ihre Punkte, ihr geschieht also nichts. Machen Sie die
   Kante von `15 15 21.21` nach `28.28 28.28 60` ebenso tangential zur Hilfskante. Klicken Sie dann
   im Fenster bei dieser letzten Tangente **Entfernen** und löschen Sie die Hilfskante; der Bogen
   behält seine Form. (Ohne das Entfernen warnt das Programm, dass die Beziehung ihre Kante
   verloren hat.)
4. Damit der Querschnitt entlang der Strömung gleich bleibt, setzen Sie die beiden Gehäusekanten des
   Blocks von Hand, mit Netz > Kante bearbeiten…, Bogen **Durch** einen Punkt darauf:

   | Kante | Punkt darauf |
   |---|---|
   | 50 0 0 nach 64.03 0 60, das Gehäuse | 58.08 0 30 |
   | die Wand bei 45° zum Gehäuse bei 45° | 41.07 41.07 30 |

![Der Block über der Kappe, geformt](../../images/de/tutorial/turbine-09-cap.png)

Das Gehäuse weitet sich über der Kappe, während die Nabe wächst, sodass die Strömungsfläche die des
Rohrs bleibt.

### 10. Die Zellen des Viertels

Setzen Sie die Zellen jetzt: Die Kopien, die gleich kommen, nehmen sie mit.

1. Drücken Sie `4` für Blöcke, klicken Sie auf den Kernblock und drücken Sie `F2`. Die Pfeile in der
   Ansicht zeigen seine Richtungen. Geben Sie den beiden Richtungen quer zum Rohr je `6` Zellen, und
   Anwenden.
2. Klicken Sie auf den äußeren Block des Rohrs und drücken Sie `F2`. Geben Sie der Richtung vom Kern
   zur Wand `8` Zellen, und Anwenden. Das Rohr entlang hat er seine 25 schon.

Eine geänderte Anzahl geht auf jeden Block über, der diese Richtung teilt; der Block über der Kappe
nimmt die 8 Zellen also auch.

![Die Zellen des äußeren Blocks](../../images/de/tutorial/turbine-10-cells.png)

### 11. Die andere Hälfte des Viertels

1. Wählen Sie, im Auswahlmodus Blöcke, die beiden äußeren Blöcke (den des Rohrs und den der Kappe).
2. Wählen Sie Netz > Muster > Spiegeln. Stellen Sie die **Ebenennormale** auf eingegeben `1`, `−1`,
   `0` und **Ebene durch** auf `0`, `0`, `0`: die Ebene durch die Achse bei 45°. Die Ansicht zeigt die
   Kopien als feine Linien. Anwenden.

![Der Dialog Muster spiegelt die äußeren Blöcke an der 45°-Ebene](../../images/de/tutorial/turbine-11-mirror.png)

Die gespiegelten Blöcke kommen an der Seite des Kerns bei 90° an und verbinden sich dort.

### 12. Der Stator

Drücken Sie `A`, um alles zu wählen, und wählen Sie Netz > Muster > Polar. Stellen Sie **Achse** Z,
**Achse durch** `0`, `0`, `0` (die verankerte Spitze) ein, haken Sie **Volle Umdrehung** an und
setzen Sie **Kopien** auf `3`. Anwenden.

![Das Viertel, um die Achse kopiert](../../images/de/tutorial/turbine-12-stator-polar.png)

Die Kopien treffen ihre Nachbarn genau und verbinden sich zu einem Rohr: ein ganzes O-Grid, dessen
äußerer Ring über die Kappe läuft.

### 13. Die Statorseite des Rotoreinlasses

Benennen Sie die Flächen des Stators bei z = 60 jetzt, solange dort sonst nichts liegt:

1. Drücken Sie `P` (Netz > Zuweisen > Patch) und `3` für Flächen.
2. Schauen Sie von der Seite (`Alt+2`), drücken Sie `B` und ziehen Sie einen Rahmen nur um das Ende
   stromab.
3. Wählen Sie **Neuer Patch…**, nennen Sie ihn `rotorInlet_stator`, Typ `patch`, und drücken Sie
   `Enter`. `P` schließt den Dialog.

![Der Stator mit den Flächen von rotorInlet_stator](../../images/de/tutorial/turbine-13-stator.png)

## Teil 2: der Rotor

Sie bauen eine Schaufelpassage, von −2,5° bis 27,5°: 30°, ein Zwölftel des Rings. Die 5° von −2,5°
bis 2,5° werden die Schaufel.

### 14. Die Einlassfläche des Rotors

1. Legen Sie die drei Punkte am Rand der Passage bei −2,5° an, bei z = 60:

   | Punkt | x | y | z |
   |---|---|---|---|
   | Nabe | 39.96 | −1.74 | 60 |
   | Schaufelspitze | 63.47 | −2.77 | 60 |
   | Gehäuse | 63.97 | −2.79 | 60 |

   Die Schaufelspitze liegt 0,5 unter dem Gehäuse: Die Schicht dazwischen ist der Spalt.
2. Verbinden Sie Nabe mit Schaufelspitze und Schaufelspitze mit Gehäuse, mit `Alt+E`.
3. Wählen Sie die beiden Kanten und rotieren Sie sie einmal um `30`° um die Achse (`Shift+E`, wie in
   Schritt 8). Zwei Flächen erscheinen, die Passage und der Spalt, mit Bögen an Nabe,
   Schaufelspitze und Gehäuse.

![Ein Rand bei −2,5°, gleich die Einlassfläche des Rotors](../../images/de/tutorial/turbine-14-rotor-face.png)

Warum den Rand drehen, statt die Punkte bei 27,5° einzugeben? Eingegebene Orte sind gerundet. Wenn
später die zwölf Passagen herumkopiert werden, muss die 27,5°-Seite einer Passage genau auf der
−2,5°-Seite der nächsten ankommen, sonst verbinden sie sich nicht. Ein gedrehter Rand kommt genau an.

Die Punkte des Rotors bei z = 60 liegen auf der Fläche des Stators, sind aber nicht dessen Punkte:
Rotor und Stator bleiben dort getrennt, wie es ein Interface braucht.

### 15. Durch den Rotor

Extrudieren Sie die beiden Flächen dreimal, im Blick von vorn (`Alt+1`) auf Sie zu:

1. Wählen Sie beide Flächen (`3`), drücken Sie `E` und geben Sie die Tiefe `5` und `2` Zellen entlang
   ein: bis zur Vorderkante der Schaufel bei z = 65.
2. Die neuen Flächen bleiben gewählt: wieder `E`, dann `40` und `16` Zellen: bis zur Hinterkante bei
   z = 105.
3. Weiten Sie das hintere Ende auf Nabe und Gehäuse des Auslasses. Drücken Sie `1`, wählen Sie die
   beiden Nabenpunkte bei z = 105 und drücken Sie `S` zum Skalieren. Setzen Sie den Bezugspunkt auf
   die Achse: `P`, um ihn zu bearbeiten, **In den Ursprung verschieben**, und wieder `P`. Geben Sie
   `1.5` für x und für y ein. Ebenso die beiden Punkte der Schaufelspitze (`1.2215`) und die beiden
   am Gehäuse (`1.2198`).
4. Wählen Sie die beiden Flächen bei z = 105 und extrudieren Sie sie um `5` mit `2` Zellen, bis
   z = 110.

![Die Passage, durch den Rotor extrudiert](../../images/de/tutorial/turbine-15-passage.png)

Die Bilder des Rotors sind im Röntgenmodus aufgenommen (`F7`), der die Blöcke hinter den Flächen
zeigt.

### 16. Die Schaufel

Die Schaufel sind die 5° an der −2,5°-Seite der Passage, von der Vorder- zur Hinterkante.

1. Drücken Sie `Ctrl+R` zum Unterteilen und `2` für Linien, und wählen Sie die Nabenkante bei z = 60
   (den Bogen von −2,5° bis 27,5°).
2. Stellen Sie im Dialog Unterteilen **Gewählte Kante bei** auf `0.167` und klicken Sie
   **Schneiden**. Der Schnitt geht bei 2,5° ganz durch die Passage. Der Anteil zählt vom ersten Punkt
   der Kante, dem eingegebenen; zeigt sich der Ring am anderen Ende, nehmen Sie `0.833`.
3. Drücken Sie `4` und wählen Sie den Block zwischen dem Schnitt und der −2,5°-Seite, an der Nabe,
   zwischen Vorder- und Hinterkante: Dieser Block ist die Schaufel.

![Der Block der Schaufel, gewählt](../../images/de/tutorial/turbine-16-blade-block.png)

4. Drücken Sie `Delete`. Die Schaufel ist nun eine Lücke im Netz; ihre Flächen kommen zu den Wänden.

![Die Lücke, die die Schaufel lässt](../../images/de/tutorial/turbine-17-blade-gap.png)

Die Schicht an der Schaufelspitze bleibt über der Lücke: Zwischen Schaufel und Gehäuse strömt es
hindurch. Der Schnitt hat die Zellen aufgeteilt, die Schaufelbreite hat also schon ihre eigenen.

### 17. Die Drehung der Schaufel

Eine Turbinenschaufel lenkt die Strömung um: Drehen Sie ihre Hinterkante um 10,59° um die Achse und
das Auslassende der Passage noch ein wenig weiter, sodass die Schaufel unter 30° endet.

1. Drücken Sie `1` und `Alt+2` für den Blick von der Seite, `B`, und ziehen Sie einen Rahmen um die
   Punkte der Passage bei z = 105 und z = 110.
2. Drücken Sie `R` zum Drehen, verschieben Sie den Bezugspunkt wie eben in den Ursprung und geben Sie
   `10.59` für z ein.
3. Rahmen Sie nur die Punkte bei z = 110 ein und drehen Sie sie um weitere `2.85`: Auf diesen letzten
   5 mm läuft die Passage dann unter 30° zur Achse.

![Das gedrehte hintere Ende der Passage](../../images/de/tutorial/turbine-18-turned.png)

### 18. Die Zellen der Passage

Setzen Sie sie vor dem Kopieren, wie beim Stator. Entlang der Strömung kamen sie mit den Extrusionen.
Drücken Sie `4` und bei jedem Block `F2`:

1. Die Schicht über der Schaufelspitze: `2` Zellen von der Spitze zum Gehäuse.
2. Die Passage zwischen Vorder- und Hinterkante: `12` Zellen quer zur Passage und `12` von der Nabe
   zur Schaufelspitze, so gradiert, dass die Zellen zur Spitze hin kleiner werden. Das Verhältnis ist
   die letzte Zelle durch die erste in Pfeilrichtung: `0.1`, wenn der Pfeil hinaus zur Spitze zeigt,
   `10`, wenn er hinein zur Nabe zeigt.

Der Schnitt im nächsten Schritt teilt die 16 Zellen der Passage entlang der Strömung auf ihre Hälften
auf.

![Die Zellen und die Gradierung der Passage](../../images/de/tutorial/turbine-19-rotor-cells.png)

Die Zellen im Spalt sind nur 0,25 mm hoch. Die Gradierung bringt die Zellen der Passage auf sie zu,
sodass keine ein Vielfaches ihrer Nachbarin ist.

### 19. Kurven entlang der Schaufel, durch Beziehungen

Zwischen Vorder- und Hinterkante steigt die Nabe und krümmt sich die Schaufel. Jede Kante auf dieser
Strecke wird aus zwei Bögen, und Tangenten formen sie, sodass nichts eingegeben wird:

- Der erste Bogen verlässt das gerade Stück vor der Vorderkante in dessen Richtung;
- der zweite Bogen trifft das gerade Stück nach der Hinterkante in dessen Richtung, unter 30°;
- und in der Mitte gehen die beiden glatt ineinander über.

1. Drücken Sie `Ctrl+R` und `2`, wählen Sie die Nabenkante an der Schaufelseite (sie läuft mit der
   Strömung von der Vorderkante, z = 65, zur Hinterkante, z = 105, dort, wo die Passage bei 2,5° an die
   Lücke grenzt), stellen Sie **Gewählte Kante bei** auf `0.5` und klicken Sie **Schneiden**. Der
   Schnitt geht durch die ganze Passage; aus 16 Zellen entlang der Strömung werden 8 und 8.
2. Klicken Sie auf die erste Hälfte dieser Nabenkante und wählen Sie Netz > Kantenform > Bogen; ebenso
   die zweite.
3. Öffnen Sie Netz > Beziehungen > Beziehungen und Sperren…. Fügen Sie drei Tangenten hinzu: jedes Mal
   zuerst die Bezugskante anklicken, mit `Shift` die folgende, dann **Tangential**:

   | Bezug | Folgt |
   |---|---|
   | die gerade Nabenkante davor (z = 60 bis 65) | der erste Bogen |
   | der erste Bogen | der zweite Bogen |
   | die gerade Nabenkante danach (z = 105 bis 110) | der zweite Bogen |

   Der mittlere Punkt ist frei: Die Beziehungen schieben ihn dorthin, wo die beiden Bögen beide geraden
   Stücke und einander treffen können.

![Die beiden Bögen der Nabe mit ihren drei Tangenten](../../images/de/tutorial/turbine-20-tangents.png)

4. Machen Sie dasselbe, zwei Bögen und drei Tangenten, für die übrigen sieben Kanten entlang der
   Schaufel:

   | Kante zwischen Vorder- und Hinterkante | bei |
   |---|---|
   | Nabe | 27,5° (die andere Seite der Passage) |
   | Schaufelspitze | −2,5°, 2,5° und 27,5° |
   | Gehäuse | −2,5°, 2,5° und 27,5° |

   Der Bezug sind jedes Mal die geraden Kanten davor und danach auf demselben Radius und Winkel (die der
   Schaufelspitze laufen 0,5 unter denen des Gehäuses).

Jede der acht Kanten entsteht auf dieselbe Weise aus ihren eigenen geraden Stücken: Beide Seiten der
Schaufel bekommen dieselbe Kurve, die Schaufel behält ihre 5°, und die Schaufelspitze bleibt überall 0,5
unter dem Gehäuse. Ein Bogen, der die Hinterkante verlässt, biegt sofort zur Nabe zurück, der Austritt
ist also flach: Die Kurven bleiben innerhalb der endgültigen Nabe und des Gehäuses. Die Beziehungen
bleiben als Kommentare im Dictionary.

### 20. Zwölf Passagen

Wählen Sie die Blöcke des Rotors: `4`, Blick von der Seite (`Alt+2`), `B`, und einen Rahmen nur um den
Rotor. Wählen Sie Netz > Muster > Polar, Achse Z durch `0`, `0`, `0`, haken Sie **Volle Umdrehung** an,
**Kopien** `11`, und Anwenden.

![Die Passage, um die Achse kopiert](../../images/de/tutorial/turbine-21-rotor-polar.png)

Dann verbinden Sie die Passagen, wo sie sich treffen. Die Beziehungen haben die Kanten jeder Passage für
sich geformt; wo zwei Passagen in der Mitte der Schaufel aneinandergrenzen, liegen ihre Punkte an
Schaufelspitze und Gehäuse deshalb um ein Haar auseinander: weniger als ein Zehntausendstel Millimeter,
aber nicht aufeinander. Muster verbindet nur Punkte, die genau ankommen, also bleiben diese getrennt,
und die Wände der beiden Passagen träfen sich dort nicht.

1. Drücken Sie `1`, schauen Sie von der Seite, drücken Sie `B` und ziehen Sie einen Rahmen um die Punkte
   des Rotors.
2. Wählen Sie Netz > Punkte zusammenführen…, dann **nur die näher als**, geben Sie `0.01` (mm) ein, und
   Anwenden. Die Punkte an den zwölf Verbindungen werden paarweise zusammengeführt. Sie liegen
   nicht genau aufeinander, weil die Beziehungen, die die Kurven formen, nur so genau gelöst
   werden.

![Punkte der Passagen, die um ein Haar auseinander liegen](../../images/de/tutorial/turbine-22-joins.png)

### 21. Die Rotorseiten der Interfaces

Bei z = 60 liegen die Flächen des Rotors auf denen des Stators. Rahmen Sie beide ein und nehmen Sie die
des Stators wieder heraus:

1. Drücken Sie `P` und `3`, schauen Sie von der Seite, drücken Sie `B` und ziehen Sie einen Rahmen um die
   Flächen bei z = 60.
2. Klicken Sie in der Legende mit `Shift` auf `rotorInlet_stator`: Dessen Flächen verlassen die Auswahl.
3. Wählen Sie **Neuer Patch…**, Name `rotorInlet_rotor`, Typ `patch`, `Enter`.
4. Rahmen Sie die Flächen bei z = 110 ein (dort hat bisher nur der Rotor welche) und machen Sie sie zum
   neuen Patch `rotorOutlet_rotor`.

![Der Rotor mit seinen beiden Interface-Patches](../../images/de/tutorial/turbine-23-rotor.png)

## Teil 3: der Auslassring

### 22. Einmal herum

1. Legen Sie die Punkte `60 0 110` (Nabe) und `78.1 0 110` (Gehäuse) an und verbinden Sie sie.
2. Wählen Sie die Kante und drücken Sie `Shift+E`: Z durch den Ursprung, `8` **Segmente**, und diesmal
   **Volle Umdrehung**. Acht Flächen ergeben den Ring auf einmal.

   ![Eine Kante, gleich der Ring](../../images/de/tutorial/turbine-24-ring.png)

3. Anwenden. Die acht Flächen sind gewählt: Drücken Sie `E` und geben Sie `100` als Tiefe ein, bis
   z = 210, und `20` Zellen entlang.
4. Rahmen Sie die Flächen bei z = 110 ein, nehmen Sie mit `Shift`+Klick auf `rotorOutlet_rotor` in der
   Legende die des Rotors heraus und machen Sie den Rest zum neuen Patch `rotorOutlet_stator`.

![Der Auslassring hinter dem Rotor](../../images/de/tutorial/turbine-25-outlet.png)

## Teil 4: Regionen, Patches und Kopplungen

### 23. Die Region des Rotors

Der drehende Teil muss eine Zellzone sein, damit die Netzbewegung von OpenFOAM ihn bewegen kann. In
gui4blockMesh ist das eine **Region**:

1. Drücken Sie `Shift+P` (Netz > Zuweisen > Region). Der Auswahlmodus wechselt zu Blöcken.
2. Wählen Sie die Blöcke des Rotors: von der Seite, `B` und ein Rahmen nur um den Rotor.
3. Wählen Sie **Neue Region…**, geben Sie `rotor` ein und drücken Sie `Enter`.

![Die Blöcke des Rotors kommen in die Region rotor](../../images/de/tutorial/turbine-26-region.png)

`Shift+P` schließt den Dialog. Die Nabenkappe gehört nicht dazu: Sie steht still.

### 24. Patches

1. Drücken Sie `P` und `3`, rahmen Sie die Flächen am Einlassende ein (z = −100) und machen Sie sie zum
   neuen Patch `inlet`, Typ `patch`. Ebenso das Auslassende (z = 210) als `outlet`.
2. Alles andere außen ist Wand: das Rohr, die Kappe, die Nabe, das Gehäuse und die Schaufeln. Nehmen Sie
   dafür den Standard-Patch: Rechtsklick auf `defaultFaces` in der Legende, Standard-Patch bearbeiten…,
   nennen Sie ihn `walls`, Typ `wall`, und Anwenden.

![Der Standard-Patch als Wände](../../images/de/tutorial/turbine-27-patches.png)

### 25. Die Kopplungen

Wählen Sie Netz > Nicht-konforme Kopplungen…. Nennen Sie die erste `rotorInlet`, mit **Owner**
`rotorInlet_stator` und **Nachbar** `rotorInlet_rotor`, und Anwenden. Klicken Sie **Neue Kopplung** und
fügen Sie `rotorOutlet` hinzu, Owner `rotorOutlet_rotor`, Nachbar `rotorOutlet_stator`. Ihre
Transformation bleibt **Keine**: Die beiden Seiten liegen aufeinander.

![Die beiden Kopplungen](../../images/de/tutorial/turbine-28-couples.png)

### 26. Prüfen

Öffnen Sie mit `F9` die Meldungen und mit `F4` die Zellteilung. Es sollte keine Fehler und keine
Warnungen geben, nur Hinweise: die Flächen im Standard-Patch `walls`, die Kopplungen, die nach blockMesh
zu machen sind, und welche Punkte die Beziehungen bewegt haben.

![Keine Fehler und keine Warnungen, mit der Zellteilung](../../images/de/tutorial/turbine-29-check.png)

Eine Warnung, dass die Zellgröße springt, nennt die beiden Blöcke: Öffnen Sie einen mit `F2` und geben
Sie ihm mehr Zellen, oder gradieren Sie ihn zur gemeinsamen Fläche hin.

## Teil 5: Platz für die Strömung

### 27. Fünf Durchmesser davor und dahinter

Die Strömung braucht vor und nach der Turbine Platz: Fünf Durchmesser sind die Faustregel.

1. Schauen Sie von hinten (`Alt+Shift+1`). Klicken Sie in der Legende auf `inlet`: Seine Flächen sind
   gewählt. Drücken Sie `E` und geben Sie die Tiefe `400` ein, bis z = −500, und `30` Zellen entlang.
   Gradieren Sie im Blockeditor die Richtung das Rohr entlang so, dass die Zellen von der Turbine weg
   wachsen: ein Verhältnis von `6` bei einem Pfeil, der von ihr weg zeigt, `0.167` bei einem, der zu ihr
   zeigt.
2. Schauen Sie von vorn (`Alt+1`), klicken Sie in der Legende auf `outlet`, drücken Sie `E` und geben Sie
   `181.02` ein, bis z = 391: fünfmal der Spalt von 36,2 mm zwischen Nabe und Gehäuse am Auslass, und `20`
   Zellen, stromab wachsend mit einem Verhältnis von `4`.

Die Patches `inlet` und `outlet` gehen an die neuen Enden.

![Die Turbine mit verlängertem Ein- und Auslass](../../images/de/tutorial/turbine-30-extended.png)

### 28. Export

Exportieren Sie mit `Ctrl+E`. Der Export schreibt neben das blockMeshDict auch
`createNonConformalCouplesDict`.

![Der Exportdialog](../../images/de/tutorial/turbine-31-export.png)

## In OpenFOAM

Führen Sie im Case-Ordner aus:

```sh
blockMesh
createNonConformalCouples
```

Damit sich der Rotor dreht, geben Sie dem Case ein `constant/dynamicMeshDict` mit einem Solid-Body-Mover
für die Zellzone `rotor`, der um die Achse `(0 0 1)` durch den Ursprung dreht. Das Tutorial
`incompressibleFluid/propeller` von OpenFOAM 14 enthält so eine Datei als Anfang; ändern Sie darin
Zellzone, Achse und Drehzahl.

## Weiter

- Die anderen [Tutorials](README.md), falls Sie mit diesem begonnen haben.
- Die [Arbeitsabläufe](../workflows.md) zeigen kürzere Wege durch häufige Aufgaben.
- [Werkzeuge](../tools.md) beschreibt jedes Werkzeug ganz, und die [Referenz](../reference.md) hat den
  Text jedes Fensters und jedes Befehls.
