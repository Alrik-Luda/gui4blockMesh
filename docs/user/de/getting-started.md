# Erste Schritte

_Last changed: 2026-12-26_

## Installieren

Zu installieren gibt es nichts: Entpacken Sie das Archiv und starten Sie das Programm.

**Windows:** Entpacken Sie `gui4blockMesh-windows-x86_64.zip` und doppelklicken Sie auf
`gui4blockMesh.exe`. Das Programm ist nicht signiert, deshalb warnt Windows SmartScreen beim
ersten Mal vielleicht davor; wählen Sie "Weitere Informationen" und dann "Trotzdem ausführen".
Das Programm zeichnet mit DirectX 12, oder mit OpenGL, wo es das nicht gibt.

**macOS** (11 oder neuer, Apple Silicon oder Intel): Entpacken Sie
`gui4blockMesh-macos-universal.zip` und legen Sie `gui4blockMesh.app` in den Ordner Programme.
Die App ist nicht signiert, deshalb verweigert macOS den ersten Start; öffnen Sie
Systemeinstellungen > Datenschutz & Sicherheit und wählen Sie neben dem Hinweis zu gui4blockMesh
"Dennoch öffnen". Oder einmal in einem Terminal:
`xattr -dr com.apple.quarantine /Applications/gui4blockMesh.app`. Die Tasten, die das Programm als
`Ctrl` und `Alt` anzeigt, sind auf einem Mac `Cmd` und `Option`.

**Linux:** Entpacken Sie das Programm und starten Sie es in einem Terminal:

```sh
tar -xzf gui4blockMesh-linux-x86_64.tar.gz
./gui4blockMesh
```

Es braucht X11 oder Wayland und Grafiktreiber mit Vulkan oder OpenGL (Mesa bringt beide mit).

`gui4blockMesh pfad/zu/blockMeshDict` öffnet ein Dictionary direkt; `--version` gibt die Version
aus.

## Der erste Start

**Die Sprache:** Das Programm startet auf Englisch. Auf Deutsch stellen Sie es unter Edit >
Preferences… (`Ctrl+Comma`), Seite General, **Language**.

Der Startbildschirm bietet an, ein Dictionary oder einen Case-Ordner zu öffnen oder ein neues
Dictionary zu beginnen, leer oder aus einer Vorlage; er führt auch die zuletzt geöffneten auf.

![Der Startbildschirm](../images/de/tools/files-start-screen.png)

- **Ein blockMeshDict öffnen** (`Ctrl+O`): irgendein `blockMeshDict`.
- **Einen Case-Ordner öffnen** (`Ctrl+Shift+O`): Wählen Sie den Ordner, in dem `system/` liegt. Das
  Programm findet `system/blockMeshDict`, die Dictionarys der Regionen
  (`system/<region>/blockMeshDict`) und das ältere `constant/polyMesh/blockMeshDict` und fragt,
  welches Sie meinen, wenn es mehrere gibt.

  ![Die Auswahl unter den Dictionarys eines Cases](../images/de/tools/files-case-choice.png)
- **Neues blockMeshDict** (`Ctrl+N`): ein leeres Dictionary, das dort geschrieben wird, wo Sie es
  wollen (etwa als `system/blockMeshDict` eines neuen Case-Ordners), und gleich geöffnet ist. Bauen
  Sie es mit Netz > Erstellen auf; die Meldungen erinnern Sie daran, bis es den ersten Block hat,
  den blockMesh braucht. [Ein einfaches Netz erstellen](workflows.md#ein-einfaches-netz-erstellen)
  macht von dort weiter.
- **Neu aus einer Vorlage**: ein Quader, ein Kanal, ein O-Grid, ein Keil und viele mehr, geschrieben,
  wo Sie wollen, und gleich geöffnet.

Makros (`$variable`, `#calc`, `#include`) werden beim Lesen einer Datei ausgewertet.
Geometriedateien, die das Dictionary nennt, werden aus dem Ordner `constant/geometry` des Cases
gelesen (oder aus `constant/triSurface`, wo OpenFOAM 14 sie in älteren Cases noch sucht).

## Sich zurechtfinden

![Ein geöffnetes Dictionary, mit einem Punkt unter dem Zeiger](../images/de/tools/view-opened.png)

| Maus | Wirkung |
|---|---|
| Mit der rechten Taste ziehen | Um den Punkt unter dem Zeiger kreisen |
| Mit der mittleren Taste ziehen | Schwenken |
| Mausrad | Zum Zeiger hin zoomen |
| `Shift` + Mausrad | In Blickrichtung fliegen |
| `Shift` mit einem davon | Feinere Bewegung |
| Linksklick | Auswählen (`Shift` + Klick nimmt hinzu oder heraus) |

`F` passt die Auswahl in die Ansicht ein, `Shift+F` alles, und `Space` wechselt in die
Viereransicht (oben, vorne, rechts und 3D). Der Ansichtswürfel in der Ecke dreht die Ansicht auf eine
Fläche, Kante oder Ecke. Wer Blender oder ParaView kennt, stellt Maus und Tasten unter Bearbeiten >
Einstellungen… auf den Seiten Navigation und Tasten auf das Gewohnte um.

![Die Viereransicht](../images/de/tools/view-quad.png)

![Die Seite Navigation der Einstellungen](../images/de/tools/preferences-navigation.png)

![Die Seite Tasten der Einstellungen](../images/de/tools/preferences-keys.png)

`F5`, `F6` und `F7` wechseln zwischen Skelett (Punkte und Linien), Oberfläche (Flächen in den Farben
ihrer Patches) und Röntgen (durchsichtig). `F4` zeigt die Zellunterteilungen, wie blockMesh sie
machen wird.

![Skelett](../images/de/tools/view-skeleton.png)

![Röntgen](../images/de/tools/view-xray.png)

## Schritte

Die Leiste links führt jede Bearbeitung als Schritt auf: als Baum, der zeigt, welcher Schritt auf
welchem aufbaut, oder als einfache Liste. Klicken Sie auf einen Schritt, um seine Werte zu ändern;
die Schritte danach werden dann neu ausgeführt. Mit einem Rechtsklick unterdrücken Sie ihn, führen
ihn wieder aus oder blenden aus, was er gemacht hat.

![Ein Muster aus Blöcken und die Schritte, mit denen es entstand](../images/de/tools/step-tree.png)

Auch was in einer geöffneten Datei stand, ist da, nach Arten zusammengeklappt: Unterdrücken Sie einen
einzelnen Block, um das Netz ohne ihn zu sehen, oder geben Sie für einen Punkt einen anderen Ort ein.

![Ein geöffnetes Dictionary mit einem unterdrückten Block](../images/de/tools/step-tree-opened.png)

## Meldungen

Probleme erscheinen schon bei der Arbeit in der Meldungsleiste (`F9`), als Fehler, Warnungen und
Hinweise: Bei einem Fehler würde blockMesh abbrechen, eine Warnung zeigt auf schlechte Zellen oder
zweifelhafte Einstellungen. Klicken Sie auf eine Meldung, um das Element auszuwählen und zu zeigen,
das sie nennt.

![Ein Fehler in der Meldungsleiste](../images/de/tools/reports-panel.png)

## Exportieren

`Ctrl+E` prüft das Modell und zeigt eine Zusammenfassung, bevor geschrieben wird. Normalerweise wird
die geöffnete Datei ersetzt; ihre vorige Fassung bleibt als `blockMeshDict.gui4blockMesh.bak`
daneben liegen.

![Der Exportdialog](../images/de/tools/files-export.png)

Dann vernetzen Sie den Case wie gewohnt in OpenFOAM 14:

```sh
blockMesh -case pfad/zum/case
```

Gut zu wissen über die exportierte Datei:

- Makros werden als einfache Zahlen geschrieben. Kommentare der ursprünglichen Datei bleiben nicht
  erhalten; der Exportdialog warnt, wenn es welche gab.
- Lose Geometrie (Kanten und Flächen, die zu keinem Block gehören), Beziehungen und verankerte Punkte
  bleiben als Kommentarzeilen `// gui4blockMesh ...` erhalten, die blockMesh übergeht und
  gui4blockMesh wieder einliest.
- Ebenso die Schritte, sobald Sie etwas geändert haben; sie sind wieder da, wenn Sie die Datei öffnen.
  "Eigene Kommentare des Programms weglassen" im Exportdialog schreibt eine saubere Datei zum
  Weitergeben.

## Nicht exportierte Arbeit

Solange ein Dictionary Änderungen hat, die nicht exportiert sind, werden sie alle paar Minuten
gesichert (Einstellungen > Allgemein, "Automatisch speichern alle"), und auch, wenn Sie es schließen
oder das Programm beenden. Endet das Programm ohne Export, bietet es beim nächsten Öffnen dieses
Dictionarys an, die Arbeit wiederherzustellen oder zu verwerfen.

![Nicht exportierte Arbeit wiederherstellen](../images/de/tools/files-recovery.png)

## Wo die Einstellungen liegen

Einstellungen (`Ctrl+Comma`), zuletzt geöffnete Dateien, gemerkte Ansichten und die Einstellungen je
Projekt liegen unter Linux und macOS in `~/.gui4blockMesh` und unter Windows in
`%USERPROFILE%\.gui4blockMesh`. Stürzt das Programm ab, schreibt es einen Bericht in den Ordner
`crash-reports` darin; hängen Sie ihn bitte an, wenn Sie
[das Problem melden](https://github.com/Alrik-Luda/gui4blockMesh/issues).

## Wie es weitergeht

- [Arbeitsabläufe](workflows.md): Schritt für Schritt durch häufige Aufgaben
- [Tutorials](tutorials/README.md): acht Netze vom Anfang bis zum Ende, das erste in 20 Minuten
- [Werkzeuge](tools.md): jedes Werkzeug und jedes Fenster mit seinen Befehlen
- [Referenz](reference.md): der volle Text jedes Fensters und jedes Befehls
- [Glossar](glossary.md): die Begriffe von blockMesh und vom Programm
- [Meldungen](reports.md): was jede Meldung bedeutet und wie man sie behebt
- [Tasten und Menüs](keys.md)
