# Tutorials

_Last changed: 2026-12-26_

Acht Netze vom Anfang bis zum Ende. Jedes endet mit einem Dictionary, aus dem blockMesh von
OpenFOAM 14 ein Netz macht, das checkMesh annimmt. Beginnen Sie mit dem ersten; danach ist die
Reihenfolge gleich.

| | Tutorial | Zeit | Sie lernen |
|---|---|---|---|
| 1 | [Eine rückspringende Stufe](1-backward-step.md) | 20 min | Blöcke, Extrudieren, Zellen zur Wand hin, Patches, einen Schritt ändern |
| 2 | [Ein Rohrkrümmer mit Wandschichten](2-pipe-bend.md) | 20 min | Vorlagen, O-Grids, die erste Zelle an der Wand, Rotieren |
| 3 | [Umströmung eines Zylinders](3-cylinder.md) | 25 min | Punkte und Flächen, Bögen aus einem gedrehten Punkt, ein Ring aus Blöcken |
| 4 | [Ein Profil im C-Netz](4-aerofoil.md) | 40 min | Splines, Spiegeln, Kanten einzeln gradieren |
| 5 | [Eine Düse mit Variablen](5-nozzle.md) | 30 min | Variablen und Ausdrücke, achsensymmetrische Keile, ein Netz für viele Größen |
| 6 | [Ein Dictionary reparieren](6-repair.md) | 15 min | Meldungen lesen, eine Datei in Ordnung bringen |
| 7 | [Ein CAD-Teil](7-cad-part.md) | 30 min | Eine STEP-Datei importieren, Kanten darauf projizieren |
| 8 | [Eine kleine Turbine](8-turbine.md) | 2 h | Beziehungen, Tangenten, Muster, Regionen, nicht-konforme Kopplungen |

Die fertigen Cases liegen in [`docs/user/examples`](../../examples). Jeder enthält seine
Schritte: Sie können einen öffnen, die Liste links durchklicken und vergleichen.

## Was alle voraussetzen

- **Die Sprache:** Diese Seiten nennen die deutschen Beschriftungen. Sie stellen sie unter Edit >
  Preferences…, Seite General, **Language** ein.
- **Die Tasten** sind die der Standard-Tastenbelegung; jeder Befehl steht auch in den Menüs. Wie
  man die Ansicht bewegt, steht in den [ersten Schritten](../getting-started.md).
- **Ein neuer Case:** `Ctrl+N`, in einen neuen Ordner gehen, in dem ein Ordner `system` liegt,
  und Erstellen.
- **Einheiten:** Bearbeiten > Einstellungen… (`Ctrl+Comma`), Seite Allgemein: Stellen Sie
  **Anzeigeeinheit** und **Einheit beim Schreiben** auf die Einheit, die das Tutorial nennt,
  gleich nachdem das Dictionary angelegt ist.
- **Ein Punkt an einem Ort:** `Alt+V`, dann x, y und z in den Dialog des Schritts rechts
  eingeben, jeweils mit `Enter` oder `Tab`. Die Tutorials schreiben dafür: "Legen Sie den Punkt
  17 0 −100 an".
- **Auswählen:** `0` bis `4` bestimmen, was ein Klick findet: alles, Punkte, Linien, Flächen,
  Blöcke. `Shift` und Klick nimmt etwas zur Auswahl hinzu. "Wählen Sie die Fläche" heißt also `3`
  und ein Klick.
- **Ein Wert gilt, sobald Sie sein Feld verlassen.** Die Editoren für Blöcke, Flächen und Kanten
  und die Dialoge mit einer Schaltfläche Anwenden warten auf diese.
- **Falsch abgebogen:** `Ctrl+Z`, oder den Schritt links anklicken und einen anderen Wert
  eingeben.
