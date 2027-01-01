# Eine rückspringende Stufe

_Last changed: 2026-12-26_

Sie vernetzen einen ebenen Kanal, der sich plötzlich weitet: drei Blöcke, Zellen, die zu den
Wänden und zur Stufe hin kleiner werden, und die Patches eines 2D-Falls. Die Maße sind die des
Versuchs von Armaly und anderen (1983): ein Einlass von 5,2 mm Höhe und eine Stufe von 4,9 mm. Das
dauert etwa 20 Minuten. Lesen Sie vorher kurz,
[was alle Tutorials voraussetzen](README.md#was-alle-voraussetzen).

Der fertige Case liegt in
[`examples/backward-step`](../../examples/backward-step/system/blockMeshDict).

## 1. Ein neues Dictionary

Drücken Sie `Ctrl+N`. Gehen Sie in einen neuen Ordner `backward-step`, in dem ein Ordner
`system` liegt, und klicken Sie **Erstellen**.

![Der Dateidialog für ein neues Dictionary](../../images/de/tutorial/step-01-new.png)

## 2. Millimeter

Öffnen Sie Bearbeiten > Einstellungen… (`Ctrl+Comma`). Stellen Sie auf der Seite **Allgemein**
die **Anzeigeeinheit** und die **Einheit beim Schreiben** auf `mm`. Der Haken daneben zeigt, dass
es nur für dieses Projekt gilt. Von jetzt an geben Sie Millimeter ein, und auch die Datei bekommt
sie, mit `scale 0.001`.

![Millimeter in den Einstellungen](../../images/de/tutorial/step-02-units.png)

## 3. Der Einlasskanal

1. Drücken Sie `Alt+1` für den Blick von vorn, zeigen Sie auf die Mitte der Ansicht und drücken
   Sie `Alt+B`. Unter dem Zeiger erscheint ein Block und ist gewählt.
2. Geben Sie rechts im Abschnitt **Element** ein, wo er liegt und wie groß er ist:

   | Feld | Wert |
   |---|---|
   | Punkt 0 bei | −20, 0, 0 |
   | Länge x1 | 20 |
   | Länge x2 | 5.2 |
   | Länge x3 | 1 |

3. `Shift+F` zeigt ihn ganz.

![Der erste Block mit Lage und Längen](../../images/de/tutorial/step-03-inlet.png)

Die Pfeile am Block zeigen, wohin x1, x2 und x3 laufen. Das Netz ist einen Millimeter dick und
später eine Zelle: Auf so einer Scheibe rechnet OpenFOAM 2D-Fälle. Links ist jede Bearbeitung ein
Schritt; darauf kommen Sie am Ende zurück.

## 4. Der Kanal hinter der Stufe

Drehen Sie die Ansicht ein wenig (Ziehen mit der rechten Maustaste). Drücken Sie `3` für Flächen,
klicken Sie auf das rechte Ende des Blocks und drücken Sie `E`. Aus der Fläche wächst ein Block.
Geben Sie im Dialog des Schritts `100` als **Tiefe** ein.

![Der zweite Block, aus dem ersten extrudiert](../../images/de/tutorial/step-04-extrude.png)

## 5. Die Stufe hinunter

Drehen Sie die Ansicht, bis Sie die Unterseite sehen. Klicken Sie auf die untere Fläche des neuen
Blocks, drücken Sie `E` und geben Sie `4.9` ein. Die Ecke zwischen den beiden unteren Wänden ist
die Stufe.

![Der dritte Block unter dem zweiten](../../images/de/tutorial/step-05-step.png)

## 6. Die Zellen

Drücken Sie `4` für Blöcke, klicken Sie auf den Einlassblock und drücken Sie `F2`. Der Editor im
Abschnitt Element hat eine Zeile je Richtung. Wählen Sie in x1 und x2 **Segmente**; "verfeinern
mit erster Zelle" nimmt dann die Größe der kleinsten Zelle:

| Richtung | Zellen | Erste Zelle | Schaltfläche |
|---|---|---|---|
| x1, den Kanal entlang | 40 | 0.1 | **Ende** |
| x2, quer dazu | 30 | 0.05 | **beide** |
| x3 | 1 | | |

Klicken Sie **Anwenden**.

![Die Zellen des Einlassblocks](../../images/de/tutorial/step-06-cells.png)

"beide" macht kleine Zellen an beiden Wänden, die in eine gleichmäßige Mitte wachsen. "Ende"
macht sie an der Spitze des Pfeils, hier an der Stufe.

Dann die beiden anderen Blöcke:

- Der obere Block hinter der Stufe: `120` Zellen den Kanal entlang, erste Zelle `0.1`, klein an
  der Stufe. Zeigt sein Pfeil von der Stufe weg, ist das **Anfang**.
- Der untere Block: `30` Zellen von oben nach unten, erste Zelle `0.05`, **beide**.

Was Blöcke teilen, müssen Sie nicht wiederholen: Zellen und Gradierung gehen auf jeden Block an
denselben Kanten über. `F4` zeigt die Zellen, wie blockMesh sie machen wird.

![Die Zellteilung an der Stufe](../../images/de/tutorial/step-07-divisions.png)

## 7. Die Patches

1. Drücken Sie `P`. Klicken Sie auf die Einlassfläche am linken Ende, wählen Sie **Neuer
   Patch…**, geben Sie `inlet` als Namen ein, lassen Sie den Typ auf `patch` und drücken Sie
   `Enter`.

   ![Die Einlassfläche und der Dialog Zuweisen](../../images/de/tutorial/step-08-assign.png)

2. Ebenso die beiden Flächen am rechten Ende: `outlet`, Typ `patch`.
3. Die fünf Flächen der Kanalwände sind der neue Patch `walls`, Typ `wall`: zwei oben, der Boden
   des Einlasses, die Stufe selbst und der Boden dahinter. `P` schließt den Dialog wieder.
4. Übrig sind Vorder- und Rückseite. Sie kommen in den Standard-Patch. Klicken Sie in der Legende
   mit der rechten Maustaste auf `defaultFaces`, wählen Sie **Standard-Patch bearbeiten…**, nennen
   Sie ihn `frontAndBack`, lassen Sie den Typ auf `empty`, den OpenFOAM für die beiden Seiten
   eines 2D-Netzes will, und Anwenden.

![Der Standard-Patch, benannt und empty](../../images/de/tutorial/step-09-default-patch.png)

## 8. Prüfen und exportieren

Öffnen Sie mit `F9` die Meldungen. Keine Fehler, keine Warnungen; der eine Hinweis sagt, wohin die
Flächen ohne Patch kommen, und so soll es sein.

![Nichts zu verbessern](../../images/de/tutorial/step-10-check.png)

Drücken Sie `Ctrl+E` und klicken Sie **Exportieren**.

![Der Exportdialog](../../images/de/tutorial/step-11-export.png)

Im Case-Ordner macht `blockMesh` daraus 8400 Zellen, und `checkMesh` endet mit "Mesh OK".

## 9. Eine andere Stufe

Die Stufe soll doppelt so hoch werden? Fangen Sie nicht von vorn an: Klicken Sie links in der
Liste auf das zweite **Flächen extrudieren** und geben Sie `9.8` als Tiefe ein. Der Block, seine
Zellen und seine Patches folgen.

![Die Tiefe der Stufe, links in der Liste geändert](../../images/de/tutorial/step-12-change.png)

So lässt sich jeder Schritt ändern, auch nach dem Export und wenn Sie die Datei wieder öffnen: Die
Schritte stehen darin als Kommentare. Ein Rechtsklick auf einen Schritt unterdrückt ihn, um das
Netz ohne ihn zu sehen.

## Weiter

[Ein Rohrkrümmer mit Wandschichten](2-pipe-bend.md) oder ein anderes aus der [Liste](README.md).
