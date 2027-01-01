# Ein Profil im C-Netz

_Last changed: 2026-12-26_

Ein NACA 0012 mit 1 m Profiltiefe im C-Netz: Die Netzlinien laufen um die Nase und verlassen das
Profil mit dem Nachlauf, sodass die dünnen Zellen der Wand dort weitergehen, wo der Nachlauf sie
braucht. Sie geben das halbe Profil ein, spiegeln es und fügen den Nachlauf an. Das dauert etwa 40
Minuten.

Der fertige Case liegt in [`examples/aerofoil`](../../examples/aerofoil/system/blockMeshDict).
Legen Sie zuerst ein neues Dictionary an und lassen Sie es bei Metern.

## 1. Zwei Flächen über dem Profil

Legen Sie sechs Punkte an:

| Punkt | x | y | z |
|---|---|---|---|
| Nase | 0 | 0 | 0 |
| dickste Stelle | 0.3 | 0.06001 | 0 |
| Hinterkante | 1 | 0 | 0 |
| über der Hinterkante | 1 | 12 | 0 |
| wo sich die beiden Blöcke am Fernfeld treffen | −6.7135 | 9.1925 | 0 |
| davor | −11 | 0 | 0 |

Die drei Punkte weit außen liegen auf einem Kreis von 12 m um die Hinterkante.

Dann zwei Flächen, jede aus vier Punkten und `Alt+F`: Nase, dickste Stelle, Treffpunkt und der
Punkt davor; und dickste Stelle, Hinterkante, der Punkt über der Hinterkante und der Treffpunkt.

![Die beiden Flächen, noch mit geraden Kanten](../../images/de/tutorial/aerofoil-01-face.png)

Warum zwei? Die Ecke eines Blocks muss deutlich unter 180° bleiben. Bei einem einzigen Block von
der Nase bis zur Hinterkante wäre seine Ecke an der Nase flach, und das Programm würde ihn
ablehnen.

## 2. Die Kontur

Drücken Sie `2`, klicken Sie auf die Kante von der Nase zur dicksten Stelle und drücken Sie `F2`.
Stellen Sie im Editor die **Form** auf **Spline** und geben Sie seine Punkte ein. **+ Punkt** fügt
eine Zeile an:

| x | y |
|---|---|
| 0.0015 | 0.00679 |
| 0.006 | 0.01334 |
| 0.015 | 0.02064 |
| 0.035 | 0.03043 |
| 0.07 | 0.04086 |
| 0.13 | 0.05119 |
| 0.21 | 0.05791 |

![Die Punkte der Nase](../../images/de/tutorial/aerofoil-02-spline.png)

Achten Sie auf die beiden Punkte, die über der Tabelle stehen: Die Zeilen laufen vom ersten zum
zweiten. Ist das von der dicksten Stelle zur Nase, geben Sie sie andersherum ein. Anwenden, und
formen Sie die Kante von der dicksten Stelle zur Hinterkante mit diesen:

| x | y |
|---|---|
| 0.4 | 0.058 |
| 0.52 | 0.05154 |
| 0.66 | 0.04018 |
| 0.8 | 0.02572 |
| 0.92 | 0.01105 |

An der Nase, wo sich das Profil am stärksten krümmt, liegen die Punkte dicht.

## 3. Das Fernfeld

Klicken Sie auf die äußere Kante vom Punkt davor zum Treffpunkt, stellen Sie ihre **Form** auf
**Bogen**, geben Sie `12` als **Radius** ein und klicken Sie **Setzen**. Wölbt sie sich nach
innen, klicken Sie **Umkehren**. Anwenden, und ebenso die Kante vom Treffpunkt zum Punkt über der
Hinterkante.

![Der erste Bogen des Fernfelds](../../images/de/tutorial/aerofoil-03-arc.png)

## 4. Blöcke und Zellen

1. Drücken Sie `3` und `A`, dann `E`. **Tiefe** `1`, **Zellen entlang** `1`.
2. Drücken Sie `4`, klicken Sie auf den vorderen Block und drücken Sie `F2`:

   | Richtung | Zellen | Verhältnis |
   |---|---|---|
   | an der Nase entlang, von der Nase aus | 40 | 6 |
   | hinaus zum Fernfeld, von der Wand aus | 80 | 1000 |

   Wo der Pfeil andersherum zeigt, geben Sie den Kehrwert ein (0.1667 und 0.001). Anwenden.

![Die Zellen des vorderen Blocks](../../images/de/tutorial/aerofoil-04-cells.png)

3. Der hintere Block braucht am Profil entlang seine eigene Anzahl: `50` Zellen, mit einem
   Verhältnis von `0.25` zur Hinterkante hin, damit sie dort klein werden. Anwenden.

Setzen Sie die Zellen vor dem Spiegeln: Die Kopien nehmen sie mit.

## 5. Die untere Hälfte

Drücken Sie `A`, um beide Blöcke zu wählen, und wählen Sie Netz > Muster > Spiegeln. Die
**Ebenennormale** ist **Y**, die Ebene geht durch `0`, `0`, `0`. Anwenden.

![Die obere Hälfte, gleich gespiegelt](../../images/de/tutorial/aerofoil-05-mirror.png)

Vor der Nase teilen sich die beiden Hälften eine Fläche und sind ein Netz.

## 6. Der Nachlauf

Wählen Sie die beiden Flächen hinter der Hinterkante (x = 1), drücken Sie `E` und geben Sie `12`
und `60` ein.

![Der Nachlauf](../../images/de/tutorial/aerofoil-06-wake.png)

Seine Zellen sollen klein beginnen: auf der Linie des Nachlaufs etwa so lang wie die an der
Hinterkante, weit darüber aber zehnmal so lang, weil die Netzlinien dort weiter auseinander liegen.
Ein Verhältnis kann nicht beides, also gradieren Sie die Kanten einzeln. Drücken Sie `4`, klicken
Sie auf den oberen Nachlaufblock, drücken Sie `F2`, haken Sie **Kantengradierung** an und geben Sie
in der Richtung stromab ein:

- `150` für die beiden Kanten auf der Linie des Nachlaufs (y = 0),
- `6` für die beiden weit darüber (y = 12).

Anwenden. Der untere Block teilt die Kanten auf der Linie; geben Sie seinen beiden weit unten
ebenfalls `6`.

![Zellen um das Profil und in den Nachlauf](../../images/de/tutorial/aerofoil-07-divisions.png)

![Das ganze C-Netz](../../images/de/tutorial/aerofoil-08-all.png)

## 7. Patches, Prüfung, Export

| Patch | Typ | Flächen |
|---|---|---|
| `aerofoil` | wall | die vier auf dem Profil |
| `outlet` | patch | die beiden am Ende des Nachlaufs |
| `farField` | patch | die sechs außen herum |
| `frontAndBack` | empty | der Standard-Patch, umbenannt |

![Die Patches, und nichts zu verbessern](../../images/de/tutorial/aerofoil-09-check.png)

`Ctrl+E`, **Exportieren**, `blockMesh`: 24 000 Zellen.

![Der Exportdialog](../../images/de/tutorial/aerofoil-10-export.png)

Die erste Zelle an der Wand ist 1 mm hoch. Das passt zu Wandfunktionen; für eine bis zur Wand
aufgelöste Grenzschicht nehmen Sie mehr Zellen und quer dazu zwei oder mehr Segmente.

## Weiter

[Eine Düse mit Variablen](5-nozzle.md) oder ein anderes aus der [Liste](README.md).
