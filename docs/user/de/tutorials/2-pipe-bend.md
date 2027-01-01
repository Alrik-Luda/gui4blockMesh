# Ein Rohrkrümmer mit Wandschichten

_Last changed: 2026-12-26_

Ein Rohr von 50 mm, das um 90° abbiegt, mit einem geraden Stück davor und dahinter. Der
Querschnitt ist ein O-Grid: ein quadratischer Kern und vier Blöcke darum, sodass die Zellen an der
Wand dünn sein können, ohne es auch in der Mitte zu sein. Das dauert etwa 20 Minuten.

Der fertige Case liegt in [`examples/pipe-bend`](../../examples/pipe-bend/system/blockMeshDict).
Legen Sie zuerst ein neues Dictionary in Millimetern an, wie im
[ersten Tutorial](1-backward-step.md).

## 1. Der Querschnitt aus einer Vorlage

Öffnen Sie Netz > Vorlagen…. Wählen Sie unter **Bausteine** das **O-Grid (1 + 4)** und geben Sie
ein:

| Feld | Wert |
|---|---|
| Tiefe (z) | 150 |
| Radius | 25 |
| Zellen je Richtung | 20 |

Fügen Sie es im Ursprung ein.

![Das O-Grid im Dialog Vorlagen](../../images/de/tutorial/pipe-01-template.png)

Sie bekommen das erste gerade Stück: fünf Blöcke, mit den Patches `inlet`, `outlet` und `wall`.

![Das erste gerade Stück](../../images/de/tutorial/pipe-02-inserted.png)

## 2. Schichten an der Wand

Wie dünn soll die erste Zelle sein? Ein Modell, das die Strömung an der Wand auflöst, will y⁺ um
1. Bei Wasser mit 0,2 m/s in diesem Rohr (Re = 10 000) ist die Schubspannungsgeschwindigkeit etwa
0,012 m/s, also liegt y⁺ = 1 etwa 0,08 mm von der Wand. Eine erste Zelle von 0,2 mm hat dort ihre
Mitte.

Drücken Sie `4`, klicken Sie auf einen der vier äußeren Blöcke und drücken Sie `F2`:

1. Wählen Sie in der Richtung vom Kern zur Wand **Segmente**, geben Sie neben "verfeinern mit
   erster Zelle" `0.2` ein und klicken Sie **Ende**, wenn der Pfeil zur Wand zeigt, **Anfang**,
   wenn er zum Kern zeigt.
2. Geben Sie in der Richtung das Rohr entlang `50` Zellen ein.
3. Anwenden.

![Dünne Zellen an der Wand](../../images/de/tutorial/pipe-03-layers.png)

Die anderen drei äußeren Blöcke übernehmen die Schichten, da sie Kanten mit diesem teilen.

## 3. Der Bogen

Drücken Sie `3` und wählen Sie die fünf Flächen am fernen Ende des Rohrs (z = 150). Drücken Sie
`Shift+E` für **Rotieren** und füllen Sie aus:

| Feld | Wert |
|---|---|
| Achse | Y |
| Achse durch | 75, 0, 150 |
| Segmente | 3 |
| Winkel zwischen Segmenten | 30 |
| Zellen je Segment | 14 |

![Der Bogen als Umriss vor dem Anwenden](../../images/de/tutorial/pipe-04-revolve.png)

Die Linien in der Ansicht zeigen, wohin er geht. Dreht er in die andere Richtung, geben Sie −30
ein. Anwenden. Drei Segmente statt eines halten den runden Querschnitt rund: blockMesh kennt nur
die Kanten und füllt, was dazwischen liegt.

## 4. Das zweite gerade Stück

Die fünf Endflächen sind gewählt. Drücken Sie `E` und geben Sie `150` als **Tiefe** und `50` als
**Zellen entlang** ein. Der Patch `outlet` geht mit ans neue Ende.

![Das zweite gerade Stück](../../images/de/tutorial/pipe-05-leg.png)

## 5. Die Wand

Die Meldungen (`F9`) warnen vor 16 Flächen ohne Patch: der Wand des Bogens und des zweiten Stücks.

![Sechzehn Flächen ohne Patch](../../images/de/tutorial/pipe-06-check.png)

1. Drücken Sie `P`, dann klicken Sie in der Legende auf `defaultFaces`: Das wählt sie alle.
2. Wählen Sie `wall` aus der Liste im Dialog und drücken Sie `Enter`.

![Die Flächen kommen in den Patch wall](../../images/de/tutorial/pipe-07-wall.png)

Die Meldung ist weg. Mit gezeigten Zellen (`F4`) sieht der Einlass so aus:

![Das O-Grid am Einlass](../../images/de/tutorial/pipe-08-inlet.png)

## 6. Export

`Ctrl+E`, **Exportieren**, dann `blockMesh` im Case-Ordner: 284 000 Zellen.

![Der Exportdialog](../../images/de/tutorial/pipe-09-export.png)

## Zum Ausprobieren

- Klicken Sie auf den Schritt **Rotieren** und geben Sie einen anderen Winkel oder Radius (**Achse
  durch**) ein. Das zweite Stück bleibt am Ende des Bogens.
- Klicken Sie auf den Schritt, der das O-Grid eingefügt hat, und geben Sie dem Rohr einen anderen
  Radius.

## Weiter

[Umströmung eines Zylinders](3-cylinder.md) oder ein anderes aus der [Liste](README.md).
