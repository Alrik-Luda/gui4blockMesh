# Ein CAD-Teil

_Last changed: 2026-12-26_

Ein S-förmiger Kanal aus einer STEP-Datei: am Einlass rund, am Auslass elliptisch, der 60 mm höher
liegt. Sie legen ein O-Grid hindurch und lassen blockMesh dessen Wand auf das Teil ziehen. Das
dauert etwa 30 Minuten.

Sie brauchen [`s-duct.step`](../../examples/s-duct/s-duct.step). Der fertige Case liegt im
[selben Ordner](../../examples/s-duct). Legen Sie zuerst ein neues Dictionary in Millimetern an,
wie im [ersten Tutorial](1-backward-step.md).

## 1. Das Teil

Wählen Sie Datei > Geometrie importieren… und öffnen Sie `s-duct.step`.

![Das Teil, gelesen, aber noch nicht importiert](../../images/de/tutorial/projection-01-import.png)

blockMesh projiziert auf Dreiecke, nicht auf CAD-Flächen. **Größte Abweichung** sagt, wie weit die
Dreiecke daneben liegen dürfen: 0,1 mm genügt hier und ist weit unter einer Zelle. Klicken Sie
**Importieren**. Die Dreiecke kommen nach `constant/geometry` in Ihrem Case, und die Ansicht zeigt
das Teil.

![Das Teil](../../images/de/tutorial/projection-02-part.png)

## 2. Ein O-Grid von Ende zu Ende

1. Netz > Vorlagen…, **O-Grid, verbessert (4 + 8)**: **Tiefe (z)** `300`, **Radius** `50`,
   **Zellen je Richtung** `10`, im Ursprung.
2. Bringen Sie sein fernes Ende auf den Auslass. Drücken Sie `1` und `B`, schauen Sie von rechts
   (`Alt+2`) und ziehen Sie einen Rahmen um die Punkte des fernen Endes: 17 Stück.
3. Drücken Sie `S` und geben Sie `1.6` für x und `0.7` für y ein: Aus dem Kreis von 50 mm wird eine
   Ellipse von 80 mal 35 mm. Der Bezugspunkt ist die Mitte der Auswahl, das Ende bleibt also, wo es
   ist.
4. Drücken Sie `M` und geben Sie `60` für y ein.

![Das ferne Ende am Auslass des Teils](../../images/de/tutorial/projection-03-ends.png)

`F7` schaltet auf Röntgen, das die Blöcke im Teil zeigt.

Die Vorlage mit acht statt vier Blöcken um den Kern lohnt sich: Jede Kante beginnt dann nahe am
Teil. blockMesh verschiebt die Punkte einer Kante zur nächsten Stelle der Oberfläche, und von
Weitem ist die nächste Stelle leicht eine falsche.

## 3. Die Kanten den Kanal entlang

Drücken Sie `2` und wählen Sie die acht langen Kanten außen; für die hinteren drehen Sie die
Ansicht. Wählen Sie Netz > Kantenform > Auf Geometrie projizieren…; der Dialog nennt `s_duct`
schon. Klicken Sie **Projizieren**.

![Acht Kanten, und wohin sie gehen](../../images/de/tutorial/projection-04-project.png)

## 4. Ringe

Zwischen ihren Kanten wird die Fläche eines Blocks nur interpoliert. Ein einziges Stück von 300 mm
würde die Kurven des S abschneiden, also bekommt es Ringe dazwischen.

Drücken Sie `Ctrl+R` für **Unterteilen**, stellen Sie **Schnitte** auf `3` und klicken Sie auf eine
der langen Kanten. Die Schnitte gehen durch alle Blöcke. Da die Kanten projiziert sind, sind es
auch die neuen Punkte.

![Drei Schnitte entlang der gewählten Kante](../../images/de/tutorial/projection-05-subdivide.png)

Drücken Sie `Esc`. Wählen Sie nun die Kanten außen um die drei Ringe, zusammen 24, und projizieren
Sie sie wie vorher.

![Die Kanten der drei Ringe](../../images/de/tutorial/projection-06-rings.png)

Lassen Sie die Kanten an den beiden Enden, wie sie sind, Bögen des Kreises und der Ellipse. Das
Teil hat flache Enden, und für einen Punkt in der Ebene eines solchen Endes ist die nächste Stelle
des Teils genau da, wo er ist: Projiziert würden diese Kanten gerade.

![Die Blöcke auf dem Teil](../../images/de/tutorial/projection-07-projected.png)

## 5. Zellen und Prüfung

Geben Sie den Blöcken jedes der vier Stücke `15` Zellen den Kanal entlang. Ein Block je Stück
genügt, die anderen folgen.

![Zellen entlang des Teils](../../images/de/tutorial/projection-08-check.png)

Die Patches `inlet`, `outlet` und `wall` kamen mit der Vorlage. Die Meldungen haben nur einen
Hinweis zur Geometrie.

## 6. Export

![Der Exportdialog](../../images/de/tutorial/projection-09-export.png)

`blockMesh` macht 72 000 Zellen. Ihr Volumen liegt 0,3 % unter dem des Teils, und die Wand liegt
größtenteils höchstens einen halben Millimeter daneben, am Auslass bis zu zwei. Mehr Ringe bringen
sie näher heran: Klicken Sie auf den Schritt **Unterteilen**, geben Sie eine andere Zahl von
Schnitten ein, projizieren Sie dann die neuen Kanten und setzen Sie die Zellen der neuen Stücke.

## Weiter

[Eine kleine Turbine](8-turbine.md) oder ein anderes aus der [Liste](README.md).
