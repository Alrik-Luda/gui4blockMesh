# Werkzeuge

_Erzeugt für gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

Was jeder Teil von gui4blockMesh tut, mit seinen Befehlen und deren Tasten in der Standard-Tastenbelegung. Jedes Fenster und jeder Befehl hat seinen vollen Text in der [Referenz](reference.md); die Begriffe werden im [Glossar](glossary.md) erklärt und jede Meldung unter [Meldungen](reports.md). Ganze Netze vom Anfang bis zum Ende zeigen die [Tutorials](tutorials/README.md); Wege durch häufige Aufgaben beschreiben die [Arbeitsabläufe](workflows.md); jede Taste steht unter [Tasten und Menüs](keys.md).

## Dateien und Verlauf

### Startbildschirm

Der Startbildschirm erscheint, solange kein Dictionary geöffnet ist. Beginnen Sie ein neues, leeres [blockMeshDict](glossary.md#glossary-blockmeshdict) oder eines aus einer [Vorlage](glossary.md#glossary-template), geschrieben, wo Sie wählen; öffnen Sie eine blockMeshDict-Datei; oder öffnen Sie einen Case-Ordner und lassen Sie seine Dictionarys finden. Darunter stehen die zuletzt geöffneten Dictionarys; klicken Sie auf eines, um es erneut zu öffnen, oder entfernen Sie es aus der Liste. [Mehr](reference.md#welcome-window)

#### Optionen im Fenster

- **Ein blockMeshDict öffnen…**: Jedes blockMeshDict: system/, system/<region>/, constant/polyMesh/, oder eine Datei für blockMesh -dict.
- **Einen Case-Ordner öffnen…**: Den Case-Ordner wählen; seine blockMesh-Dictionarys werden für Sie gefunden.
- **Neues blockMeshDict…**: Ein leeres Dictionary, geschrieben, wo Sie wählen; dann bauen Sie es mit Netz > Erstellen.
- **Neu aus einer Vorlage…**: Ein Quader, Kanal, O-Grid oder Keil als Anfang, geschrieben, wo Sie wählen.
- **Ein Netz aus constant/ ansehen**: Geplant: Netze aus constant/polyMesh lesen.
- **Entfernen**: Aus der Liste der zuletzt geöffneten entfernen

### Dateidialog

Der Dateidialog wählt eine Datei oder einen Ordner: Geben Sie oben den Ordner ein oder ändern Sie ihn, oder gehen Sie mit der Schaltfläche für den übergeordneten Ordner hoch; klicken Sie auf einen Ordner in der Liste, um hineinzugehen, oder auf eine Datei, um ihren Namen zu übernehmen; beim Schreiben geben Sie unten den Dateinamen ein. [Mehr](reference.md#file_dialog-window)

#### Optionen im Fenster

- **Hoch**: Übergeordneter Ordner

### Welches Dictionary?

Ein Case kann mehr als ein blockMeshDict enthalten: `system/blockMeshDict`, eines je [Netzregion](glossary.md#glossary-mesh_region) in `system/<region>/`, oder ein älteres in `constant/polyMesh/`. Dieses Fenster führt die im Case-Ordner gefundenen auf; wählen Sie das zu öffnende. gui4blockMesh arbeitet an einem Dictionary auf einmal. [Mehr](reference.md#file_dialog-case_choice_window)

### Exportieren

Der Exportdialog zeigt, was geschrieben wird, bevor es geschrieben wird: die Zieldatei, das Ergebnis der Prüfungen und was sonst geschieht. Öffnen Sie ihn mit [blockMeshDict exportieren…](reference.md#command-file-export) (`Ctrl+E`). [Mehr](reference.md#export-window)

#### Optionen im Fenster

- **Eigene Kommentare des Programms weglassen**: Eine saubere Datei zum Weitergeben schreiben: ohne die Schritte, Beziehungen, Sperren und lose Geometrie, die das Programm für sich aufhebt

### Nicht exportierte Arbeit wiederherstellen

Solange ein Dictionary nicht exportierte Änderungen hat, sichert gui4blockMesh sie automatisch, alle paar Minuten wie in den [Einstellungen](reference.md#preferences-window) festgelegt, und noch einmal, wenn Sie das Dictionary schließen, ein anderes öffnen oder das Programm beenden. Dieser Dialog erscheint, wenn Sie ein Dictionary öffnen, auf das solche Arbeit wartet. [Mehr](reference.md#recovery-window)

### Verlauf

Das Verlaufsfenster führt jeden aufbewahrten Schritt auf, vom ältesten aufbewahrten Stand an, und markiert den Schritt, an dem Sie stehen. Klicken Sie auf einen Schritt, um in einem Zug zu ihm zurück- oder vorzugehen. Öffnen Sie es mit [Verlauf… (Rückgängig-Taste halten)](reference.md#command-edit-history), oder indem Sie die Taste von [Rückgängig](reference.md#command-edit-undo) (`Ctrl+Z`) oder [Wiederherstellen](reference.md#command-edit-redo) (`Ctrl+Shift+Z`) halten. [Mehr](reference.md#history-window)

### Schritte

Jeder Schritt hat eine Zeile, der älteste steht oben. Eine Linie führt von einem Schritt zu denen, die benutzen, was er erzeugt hat; ein Schritt, der nichts benutzt, beginnt einen eigenen Zweig. Lassen Sie den Mauszeiger auf einem Schritt ruhen, um zu sehen, was er tut, und klicken Sie ihn an, um ihn mit seinen Werten zu öffnen. Ein voller Punkt ist ein Schritt, der ausgeführt wird, ein leerer einer, der es nicht wird. [Mehr](reference.md#step_tree-window)

#### Optionen im Fenster

- **Baum**: Die Schritte mit Linien von jedem zu denen, die benutzen, was er erzeugt hat
- **Liste**: Die Schritte der Reihe nach, mit dem, was jeder tut
- **Geöffnete Datei**: Was in der Datei war, als sie geöffnet wurde: Einheiten, Variablen, Geometrie und Referenzen, und ihre Elemente als Schritte darunter; ein Klick zeigt sie oder klappt sie zu

### Der Dialog eines Schritts

Ein Wert gilt, sobald Sie sein Feld verlassen, jeder als eigener Schritt zum Rückgängigmachen; die Form einer Kante, eine Gradierung, eine Kopplung sowie Name, Typ und Gruppen eines Patches warten auf Anwenden. Als *gewählt* bezeichnete Punkte gehören zu einem früheren Schritt: Ändern Sie sie dort. Koordinaten und [Zellen](glossary.md#glossary-cell_count) nehmen [Variablen](reference.md#variables-window) und Ausdrücke an und folgen ihnen. [Mehr](reference.md#step_tree-step)

#### Optionen im Fenster

- **um**: Ob die Punkte um diese Strecke oder an diesen Ort gehen; umgestellt bleiben sie, wo sie sind
- **Punkte verankern**: Beziehungen lassen diese Punkte, wo sie sind, wie jeden eingegebenen oder gefangenen Punkt

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Neues blockMeshDict…](reference.md#command-file-new_dictionary) | `Ctrl+N` | Ein leeres blockMeshDict beginnen und wählen, wohin es geschrieben wird |
| [blockMeshDict öffnen…](reference.md#command-file-open_dictionary) | `Ctrl+O` | Eine blockMeshDict-Datei öffnen |
| [Case-Ordner öffnen…](reference.md#command-file-open_case) | `Ctrl+Shift+O` | Das blockMeshDict eines OpenFOAM-Case-Ordners öffnen |
| [Geometrie importieren…](reference.md#command-file-import_geometry) | – | Eine STEP-, STL- oder OBJ-Datei lesen und zur Geometrie hinzufügen |
| [blockMeshDict exportieren…](reference.md#command-file-export) | `Ctrl+E` | Das Netz prüfen und als blockMeshDict schreiben |
| [Dictionary schließen](reference.md#command-file-close) | `Ctrl+W` | Das Dictionary schließen und zum Startbildschirm zurückkehren |
| [Beenden](reference.md#command-file-quit) | `Ctrl+Q` | gui4blockMesh schließen |
| [Rückgängig](reference.md#command-edit-undo) | `Ctrl+Z` | Die letzte Bearbeitung oder die letzte Auswahländerung zurücknehmen |
| [Wiederherstellen](reference.md#command-edit-redo) | `Ctrl+Shift+Z`, `Ctrl+Y` | Erneut ausführen, was zuletzt zurückgenommen wurde |
| [Verlauf… (Rückgängig-Taste halten)](reference.md#command-edit-history) | – | Jeden aufbewahrten Schritt zeigen, um zu einem davon zurück- oder vorzugehen |

![Der Startbildschirm](../images/de/tools/files-start-screen.png)

![Wahl unter den Dictionarys eines Case](../images/de/tools/files-case-choice.png)

![Der Exportdialog](../images/de/tools/files-export.png)

![Das Verlaufsfenster](../images/de/tools/files-history.png)

![Nicht exportierte Arbeit wiederherstellen](../images/de/tools/files-recovery.png)

![Ein Muster aus Blöcken und die Schritte, mit denen es entstand](../images/de/tools/step-tree.png)

![Ein geöffnetes Dictionary, bei dem ein Block unterdrückt ist](../images/de/tools/step-tree-opened.png)

## Die Ansicht

### Ansicht

Die Ansicht zeigt das Netz in 3D. Zeigen Sie auf ein Element, um zu sehen, was es ist, klicken Sie, um es zu wählen, und ziehen Sie, um die Ansicht oder, mit eingeschaltetem Transformationswerkzeug, die Auswahl zu bewegen. [Mehr](reference.md#viewport-window)

#### Optionen im Fenster

- **Drehpfeil, im Uhrzeigersinn (am Ansichtswürfel)**: Die Ansicht um 90° im Uhrzeigersinn drehen
- **Drehpfeil, gegen den Uhrzeigersinn (am Ansichtswürfel)**: Die Ansicht um 90° gegen den Uhrzeigersinn drehen

### Ansichten der Seitenbereiche

In der Viereransicht (Leertaste) zeigt jeder Seitenbereich eine Ansicht, anfangs Oben, Vorne und Rechts. Ein Rechtsklick auf den Namen oben im Bereich wählt eine andere dafür: eine der sechs Standardansichten, die Arbeitsebene (solange eine gesetzt ist) oder eine beliebige Referenzebene, gerade von vorn gesehen, orthografisch, mit den Achsen der Ebene nach rechts und oben; Standard gibt dem Bereich seine erste Ansicht zurück. Der Bereich passt das Modell in seine neue Ansicht ein. Eine Ebenenansicht folgt ihrer Ebene, wenn diese sich verschiebt oder dreht; wird die Ebene gelöscht (oder die Arbeitsebene ausgeschaltet), kehrt der Bereich zu seiner Standardansicht zurück. Die Rückkehr zur Viereransicht dreht jeden Seitenbereich wieder auf seine eigene Ansicht. [Mehr](reference.md#view_gizmos-pane_view)

### Legende

Die Legende führt die [Patches](glossary.md#glossary-patch) mit den Farben ihrer Flächen auf, und die [Regionen](glossary.md#glossary-cell_zone), wenn die Ansicht nach Region färbt. Patches in einer Gruppe stehen unter ihr. [Mehr](reference.md#legend-window)

#### Optionen im Fenster

- **Eine Patch-Zeile**: Diese Flächen auswählen (Shift: hinzufügen oder herausnehmen; Rechtsklick: mehr)
- **Eine Regionszeile**: Diese Blöcke auswählen (Shift: hinzufügen)

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Hervorhebung einpassen, sonst alles](reference.md#command-view-fit) | `F` | Die Auswahl in die Ansicht einpassen; ohne Auswahl die hervorgehobenen Elemente oder alles |
| [Alles einpassen](reference.md#command-view-fit_all) | `Shift+F` | Das ganze Netz in die Ansicht einpassen |
| [Startansicht](reference.md#command-view-home) | `H` | Zur Startansicht zurückkehren |
| [Vergrößern](reference.md#command-view-zoom_in) | `Plus`, `Equals` | Einen Schritt zur Mitte der Ansicht hin vergrößern |
| [Verkleinern](reference.md#command-view-zoom_out) | `Minus` | Einen Schritt verkleinern |
| [Standard-Kamerawinkel > Vorne](reference.md#command-view-front) | `Alt+1` | Das Netz von vorne ansehen |
| [Standard-Kamerawinkel > Hinten](reference.md#command-view-back) | `Alt+Shift+1` | Das Netz von hinten ansehen |
| [Standard-Kamerawinkel > Rechts](reference.md#command-view-right) | `Alt+2` | Das Netz von rechts ansehen |
| [Standard-Kamerawinkel > Links](reference.md#command-view-left) | `Alt+Shift+2` | Das Netz von links ansehen |
| [Standard-Kamerawinkel > Oben](reference.md#command-view-top) | `Alt+3` | Das Netz von oben ansehen |
| [Standard-Kamerawinkel > Unten](reference.md#command-view-bottom) | `Alt+Shift+3` | Das Netz von unten ansehen |
| [Standard-Kamerawinkel > Arbeitsebene](reference.md#command-view-work_plane_view) | – | Gerade auf die Arbeitsebene sehen, orthografisch, mit ihren Achsen nach rechts und oben |
| [Standard-Kamerawinkel > 90° im Uhrzeigersinn drehen](reference.md#command-view-turn_clockwise) | – | Die Ansicht um eine Vierteldrehung im Uhrzeigersinn um die Blickrichtung drehen |
| [Standard-Kamerawinkel > 90° gegen den Uhrzeigersinn drehen](reference.md#command-view-turn_counter_clockwise) | – | Die Ansicht um eine Vierteldrehung gegen den Uhrzeigersinn um die Blickrichtung drehen |
| [Viereransicht (der Bereich unter dem Zeiger allein)](reference.md#command-view-quad) | `Space` | Zwischen einer und vier Ansichten wechseln; in vier Ansichten die unter dem Zeiger allein zeigen |
| [Orthografisch](reference.md#command-view-orthographic) | `O` | Zwischen perspektivischer und orthografischer Projektion wechseln |
| [Drehung sperren](reference.md#command-view-lock_rotation) | `Alt+L` | Kreisen sperren oder erlauben; solange es gesperrt ist, schwenkt die Kreisgeste |
| [Nächster Orbitmodus (nur Tasten)](reference.md#command-view-next_orbit_mode) | `Alt+Shift+L` | Zum nächsten Orbitmodus wechseln: Trackball, oder Drehteller mit X, Y oder Z oben |
| [Skelett (Punkte und Linien)](reference.md#command-display-skeleton) | `F5` | Das Netz nur als Punkte und Linien zeichnen |
| [Oberfläche](reference.md#command-display-surface) | `F6` | Die äußeren Flächen des Netzes als feste Oberflächen zeichnen |
| [Röntgen](reference.md#command-display-xray) | `F7` | Die Flächen durchscheinend zeichnen, sodass Blöcke im Inneren zu sehen und zu wählen sind |
| [Innere Flächen im Röntgenmodus](reference.md#command-display-internal_faces) | `F8` | Die Flächen zwischen Blöcken im Röntgenmodus zeigen oder verbergen |
| [Zellunterteilungen](reference.md#command-display-divisions) | `F4` | Die Zellunterteilungen auf den Blockflächen zeigen oder verbergen |
| [Ursprung](reference.md#command-display-origin) | – | Die Marke am Weltursprung zeigen oder verbergen |
| [Weltachsen](reference.md#command-display-world_axes) | – | Die blassen Weltachsen durch den Ursprung zeigen oder verbergen |
| [Arbeitsebene > Aus](reference.md#command-view-work_plane_off) | – | Keine Arbeitsebene: Neue Geometrie kommt auf die Ihnen zugewandte Ebene, an den Weltachsen ausgerichtet |
| [Arbeitsebene > XY-Ebene](reference.md#command-view-work_plane_xy) | – | Neue Geometrie auf die XY-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen |
| [Arbeitsebene > YZ-Ebene](reference.md#command-view-work_plane_yz) | – | Neue Geometrie auf die YZ-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen |
| [Arbeitsebene > ZX-Ebene](reference.md#command-view-work_plane_zx) | – | Neue Geometrie auf die ZX-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen |
| [Arbeitsebene > Gewählte Referenzebene](reference.md#command-view-work_plane_picked) | – | Neue Geometrie auf die gewählte Referenzebene zeichnen, auf ihr Raster gefangen; zuerst eine Ebene wählen |
| [Nach Region färben](reference.md#command-display-colour_by_region) | `F3` | Die äußeren Flächen nach Region statt nach Patch färben, oder zurück |
| [Vollbild](reference.md#command-window-fullscreen) | `F11` | Vollbild ein- oder ausschalten |
| [Ansichtswürfel (nur Tasten)](reference.md#command-window-view_cube) | – | Den Ansichtswürfel zeigen oder verbergen |
| [3D-Ansicht: Achsen (nur Tasten)](reference.md#command-window-axes) | – | Die Achsen als Orientierungsmarke der 3D-Ansicht zeigen |
| [3D-Ansicht: Ansichtskugel (nur Tasten)](reference.md#command-window-view_ball) | – | Die Ansichtskugel als Orientierungsmarke der 3D-Ansicht zeigen |
| [Bedienelemente rechts (nur Tasten)](reference.md#command-window-controls_on_right) | – | Die Seiten der Ansicht für Bedienelemente und Informationen tauschen |
| [Animierte Ansichtswechsel (nur Tasten)](reference.md#command-window-transitions) | – | Kamerabewegungen animieren, oder direkt zur neuen Ansicht springen |
| [Allein gezeigte Seitenansichten bleiben fest (nur Tasten)](reference.md#command-window-side_views_fixed) | – | Eine allein gezeigte Seitenansicht fest halten, oder beim Drehen zur 3D-Ansicht wechseln |

![Ein geöffnetes Dictionary, mit einem Punkt unter dem Zeiger](../images/de/tools/view-opened.png)

![Die Viereransicht](../images/de/tools/view-quad.png)

![Die Viereransicht, deren Bereich Oben die Referenzebene Plane1 von vorne zeigt, gewählt aus dem Menü des Bereichsnamens](../images/de/tools/view-quad-plane.png)

![Skelett](../images/de/tools/view-skeleton.png)

![Röntgen](../images/de/tools/view-xray.png)

![Zellunterteilungen](../images/de/tools/view-divisions.png)

![Nach Region färben](../images/de/tools/view-colour-by-region.png)

![Die Ansichtskugel](../images/de/tools/view-ball.png)

## Auswählen

Ein Klick wählt, was unter dem Zeiger ist, ein Rahmen wählt, was darin liegt, und der Auswahlfilter entscheidet, welche Art von Element gefunden wird. Jeden Punkt einer Kante, Fläche oder eines Blocks zu wählen wählt auch dieses Element aus, als [mitgewähltes Element](glossary.md#glossary-implied_element).

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Auswahlmodus > Auto](reference.md#command-selection-filter_auto) | `0` | Wählen, was dem Zeiger am nächsten liegt: Punkt, Kante, Fläche oder Block |
| [Auswahlmodus > Punkte](reference.md#command-selection-filter_points) | `1` | Nur Punkte wählen |
| [Auswahlmodus > Linien](reference.md#command-selection-filter_lines) | `2` | Nur Kanten wählen |
| [Auswahlmodus > Flächen](reference.md#command-selection-filter_faces) | `3` | Nur Flächen wählen |
| [Auswahlmodus > Blöcke](reference.md#command-selection-filter_blocks) | `4` | Nur Blöcke wählen |
| [Auswählen > Rahmen](reference.md#command-tool-box) | `B` | Mit einem Rahmen auswählen, oder zum Auswahlwerkzeug zurückkehren |
| [Auswählen > Rahmen, umschaltend](reference.md#command-tool-box_toggle) | `Shift+B` | Die Auswahl dessen umschalten, was ein Rahmen umschließt, oder zum Auswahlwerkzeug zurückkehren |
| [Auswählen > Lasso-Auswahl (später)](reference.md#command-tool-lasso) | – | Mit einem Lasso auswählen (noch nicht verfügbar) |
| [Werkzeug verlassen (nur Tasten)](reference.md#command-tool-select) | `Escape` | Zum Auswahlwerkzeug zurückkehren; in einem Werkzeugdialog nur den Dialog verlassen; beim Ziehen nur das Ziehen abbrechen |
| [Auswählen > Alles auswählen](reference.md#command-selection-all) | `A` | Jedes Element der aktuellen Art wählen |
| [Auswählen > Nichts auswählen](reference.md#command-selection-none) | `Shift+A` | Nichts auswählen |
| [Auswählen > Auswahl umkehren](reference.md#command-selection-invert) | `I` | Die nicht ausgewählten Elemente der aktuellen Art wählen und den Rest loslassen |
| [Auswählen > Mitgewählte ausdrücklich wählen](reference.md#command-selection-make_explicit) | `Shift+I` | Die mitgewählten Elemente der aktuellen Art zu gewählten machen |

![Flächen gewählt, eine weitere unter dem Zeiger](../images/de/tools/select-faces.png)

![Punkte, die Flächen und einen Block mitwählen](../images/de/tools/select-implied.png)

![Rahmenauswahl](../images/de/tools/select-box.png)

## Verschieben, Drehen, Skalieren

### Werkzeugdialog

Der Werkzeugdialog nimmt eingegebene Werte für die Transformationswerkzeuge: im Abschnitt Werkzeug der [Seitenleiste](reference.md#side_panel-window), oder unter der Legende über der Ansicht, solange die Leiste verborgen ist. Gehen Sie mit [Werkzeugdialog](reference.md#command-transform-dialog) (`Tab`) hinein. [Mehr](reference.md#tool_dialog-window)

#### Optionen im Fenster

- **In den Ursprung verschieben**: Setzt den Bezugspunkt in den Ursprung (0, 0, 0), sodass die Auswahl um ihn dreht und skaliert. Nur der Bezugspunkt bewegt sich.
- **Lokale Koordinaten**: Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante arbeiten statt der Weltachsen (L)
- **auf Geometrieoberflächen**: Auf einen Eckpunkt, sonst eine Kante, sonst die Fläche einer Geometrieoberfläche unter dem Zeiger. Punkte des Modells gehen vor.

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Transformieren > Verschieben](reference.md#command-transform-move) | `M` | Die Auswahl verschieben, oder zum Auswahlwerkzeug zurückkehren |
| [Transformieren > Drehen](reference.md#command-transform-rotate) | `R` | Die Auswahl drehen, oder zum Auswahlwerkzeug zurückkehren |
| [Transformieren > Skalieren](reference.md#command-transform-scale) | `S` | Die Auswahl skalieren, oder zum Auswahlwerkzeug zurückkehren |
| [Transformieren > Auf X-Achse sperren](reference.md#command-transform-lock_x) | `X` | Die Transformation auf die X-Achse sperren, oder freigeben |
| [Transformieren > Auf Y-Achse sperren](reference.md#command-transform-lock_y) | `Y` | Die Transformation auf die Y-Achse sperren, oder freigeben |
| [Transformieren > Auf Z-Achse sperren](reference.md#command-transform-lock_z) | `Z` | Die Transformation auf die Z-Achse sperren, oder freigeben |
| [Transformieren > Auf YZ-Ebene sperren](reference.md#command-transform-lock_yz) | `Shift+X` | Die Transformation auf die YZ-Ebene sperren, oder freigeben |
| [Transformieren > Auf XZ-Ebene sperren](reference.md#command-transform-lock_xz) | `Shift+Y` | Die Transformation auf die XZ-Ebene sperren, oder freigeben |
| [Transformieren > Auf XY-Ebene sperren](reference.md#command-transform-lock_xy) | `Shift+Z` | Die Transformation auf die XY-Ebene sperren, oder freigeben |
| [Transformieren > Lokale Koordinaten](reference.md#command-transform-local_coordinates) | `L` | Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante verschieben, drehen und skalieren (L) |
| [Transformieren > Bezugspunkt](reference.md#command-transform-edit_pivot) | `P` | Den Bezugspunkt statt der Auswahl verschieben, oder zurück |
| [Transformieren > Werkzeugdialog](reference.md#command-transform-dialog) | `Tab` | In den Dialog des Werkzeugs an sein erstes Feld gehen, oder hinaus |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Transformieren > Verschieben](reference.md#command-transform-move) | Eine Auswahl. Punkte, die auf Geometrie projiziert sind, bleiben, wo sie sind. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. Liegt sein Drehpunkt auf einem Punkt, braucht er diesen. |
| [Transformieren > Drehen](reference.md#command-transform-rotate) | Wie [Verschieben](reference.md#command-transform-move) (`M`). |
| [Transformieren > Skalieren](reference.md#command-transform-scale) | Wie [Verschieben](reference.md#command-transform-move) (`M`). Referenzebenen und Referenzachsen allein haben keine Größe zum Skalieren. |

![Das Verschiebewerkzeug](../images/de/tools/transform-move.png)

![Transformationsmodus Bezugspunkt: Der Verschiebedialog setzt den Bezugspunkt, mit In den Ursprung verschieben](../images/de/tools/transform-pivot.png)

![Das Drehwerkzeug, auf z gesperrt](../images/de/tools/transform-rotate-locked.png)

![Das Skalierwerkzeug](../images/de/tools/transform-scale.png)

![Ein im Werkzeugdialog eingegebener Wert](../images/de/tools/transform-tool-dialog.png)

![Einen Punkt mit gehaltener Ctrl-Taste ziehen](../images/de/tools/transform-snap.png)

![Das Verschiebewerkzeug in lokalen Koordinaten auf einer schrägen Fläche: das Gizmo entlang der eigenen Achsen der Fläche, sein y auf der Normalen, der Bezugspunkt in der Mitte der Fläche](../images/de/tools/transform-local.png)

## Erstellen

Neue Punkte, Kanten, Flächen und Blöcke entstehen aus dem Ausgewählten, oder am Zeiger, wenn nichts ausgewählt ist. Extrudieren lässt neue Blöcke aus gewählten Flächen wachsen.

### Extrudieren

Nach [Extrudieren](reference.md#command-create-extrude) (`E`) zeigt der Dialog des Schritts die Tiefe der neuen [Blöcke](glossary.md#glossary-block) und ihre [Zellen](glossary.md#glossary-cell_count) entlang der Extrusion. Er öffnet sich wieder mit einem Klick auf den Schritt im [Schrittbaum](reference.md#step_tree-window). Ein Wert gilt, sobald Sie sein Feld verlassen, als Änderung des Schritts: Eine neue Tiefe verschiebt die äußeren Flächen entlang der Extrusion, eine neue Anzahl geht durch jeden Block, der diese Richtung teilt, und alle späteren Schritte folgen. Die neuen äußeren Flächen sind gewählt, sodass ein Transformationswerkzeug sie ebenfalls verschieben kann. [Mehr](reference.md#extrude-window)

#### Optionen im Fenster

- **Tiefe**: Wie weit die neuen Blöcke aus den Flächen reichen; eine neue Tiefe verschiebt ihre äußeren Flächen
- **Zellen entlang**: Zellen der neuen Blöcke entlang der Extrusion; jeder Block, der diese Richtung teilt, folgt

### Rotieren

Netz > Form > Rotieren ([Rotieren](reference.md#command-create-revolve) (`Shift+E`)) öffnet den Dialog Rotieren für die gewählten Punkte, Kanten und Flächen. Eine Fläche überstreicht einen Ring von Blöcken, eine Kante ein Band von Flächen, ein Punkt eine Kette von Bögen, einer je Segment, alle um denselben Winkel gedreht. Blöcke werden nicht rotiert: Wählen Sie ihre Flächen. Eine Kante, die eine Seite einer gewählten Fläche ist, oder ein Punkt, der eine Ecke einer gewählten Kante oder Fläche ist, wird mit ihr überstrichen. [Mehr](reference.md#revolve-window)

#### Optionen im Fenster

- **Segmente**: Wie viele Blöcke entlang der Drehung; jeder dreht sich um denselben Winkel
- **Zellen je Segment**: Zellen jedes neuen Blocks entlang der Drehung

### Referenzgeometrie

Netz > Referenzgeometrie öffnet diesen Dialog. Eine Referenzebene oder -achse wird nicht vernetzt: Sie ist eine Hilfe zum Zeichnen darauf, zum Fangen und zum Festhalten von Punkten. Wählen Sie zuerst, woraus sie entsteht (Punkte, Kanten, Flächen, andere Referenzebenen und -achsen), dann Ebene oder Achse. Der Dialog führt die Wege auf, die die Auswahl zulässt, den wahrscheinlichsten zuerst, wie SolidWorks sie anbietet: [Mehr](reference.md#references-window)

#### Optionen im Fenster

- **Ebene oder Achse**: Eine Ebene oder eine Achse machen
- **Erstellt durch**: Wie die Auswahl sie ergibt; die zulässigen Wege, der wahrscheinlichste zuerst
- **umkehren**: Die Normale der Ebene oder die Achse umdrehen
- **Name**: Ihr Name, eindeutig unter den Referenzen

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Erstellen > Punkt](reference.md#command-create-vertex) | `Alt+V` | Einen Punkt am Platzierungspunkt erstellen |
| [Erstellen > Kante](reference.md#command-create-edge) | `Alt+E` | Eine Kante erstellen: aus zwei neuen Punkten, von einem Punkt aus, oder zwischen zweien |
| [Erstellen > Fläche](reference.md#command-create-face) | `Alt+F` | Eine Fläche erstellen: aus nichts, aus drei oder vier Punkten, oder aus Kanten |
| [Erstellen > Block](reference.md#command-create-block) | `Alt+B` | Einen Block erstellen: aus nichts, aus acht Punkten, aus zwei Flächen oder aus einer geschlossenen Hülle |
| [Form > Extrudieren](reference.md#command-create-extrude) | `E` | Aus jeder gewählten Fläche einen Block wachsen lassen, entlang ihrer Normalen |
| [Form > Rotieren](reference.md#command-create-revolve) | `Shift+E` | Um eine Achse die gewählten Punkte zu Bögen, Kanten zu Flächen und Flächen zu Ringen von Blöcken überstreichen; eine Kante auf der Achse ergibt Keile |
| [Referenzgeometrie…](reference.md#command-mesh-reference_geometry) | – | Aus dem Gewählten eine Referenzebene oder -achse machen: versetzt, im Winkel, durch Punkte und mehr |
| [Auf Ebene fangen](reference.md#command-mesh-snap_to_plane) | – | Die gewählten Punkte gerade auf die gewählte Referenzebene oder die Arbeitsebene verschieben |
| [Auf Ebene sperren](reference.md#command-mesh-lock_to_plane) | – | Die gewählten Punkte auf die Referenzebene fangen und darauf halten, auch wenn sie sich bewegt |
| [Flächen und Blöcke automatisch schließen (nur Tasten)](reference.md#command-create-join_automatically) | – | Flächen und Blöcke von selbst schließen: Eine Kante, die eine Schleife schließt, ergibt eine Fläche, eine Fläche, die eine Hülle schließt, einen Block |
| [Löschen](reference.md#command-edit-delete) | `Delete`, `Backspace` | Die gewählten Elemente löschen, und was ohne sie nicht bestehen kann |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Erstellen > Punkt](reference.md#command-create-vertex) | Ein offenes Dictionary; gewählt sein muss nichts. |
| [Erstellen > Kante](reference.md#command-create-edge) | Bis zu zwei gewählte Punkte, die noch keine Kante verbindet; ein fehlendes Ende ist ein neuer Punkt. Der Schritt braucht alle seine gewählten Punkte. |
| [Erstellen > Fläche](reference.md#command-create-face) | Drei oder vier Ecken, die nicht auf einer Linie liegen, aus gewählten Punkten oder Kanten, und noch keine Fläche dort. Der Schritt braucht alles, was für ihn gewählt war. |
| [Erstellen > Block](reference.md#command-create-block) | Acht Punkte, zwei Flächen oder eine geschlossene Hülle aus Flächen, die einen richtigen Block oder Keil ergeben, und noch keinen Block dort. Der Schritt braucht alles, was für ihn gewählt war. |
| [Form > Extrudieren](reference.md#command-create-extrude) | Gewählte Flächen mit drei oder vier Ecken, die nicht zwischen zwei Blöcken liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Form > Rotieren](reference.md#command-create-revolve) | Gewählte Punkte, Kanten oder äußere oder lose Flächen, die gedreht etwas ergeben: Eine Fläche darf nicht quer über der Achse liegen, eine Kante oder ein Punkt nicht auf ihr. Jedes Segment dreht um weniger als 180°. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenzachse, um die er dreht. |
| [Referenzgeometrie…](reference.md#command-mesh-reference_geometry) | Gewählte Punkte, Kanten, Flächen oder Referenzen, die auf dem gewählten Weg eine Ebene oder Achse ergeben, und einen freien Namen. Der Schritt braucht sie alle, und die Ebene oder Achse folgt ihnen. |
| [Auf Ebene fangen](reference.md#command-mesh-snap_to_plane) | Gewählte Punkte und eine gewählte Referenzebene oder eine Arbeitsebene. Der Schritt geht mit den übrigen Punkten weiter, braucht aber die Referenzebene. |
| [Auf Ebene sperren](reference.md#command-mesh-lock_to_plane) | Gewählte Punkte und eine Referenzebene. Der Schritt geht mit den übrigen Punkten weiter, braucht aber die Ebene. |
| [Löschen](reference.md#command-edit-delete) | Eine Auswahl. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |

![Ein neuer Block und der Blockeditor](../images/de/tools/create-block.png)

![Extrudierte Flächen](../images/de/tools/create-extrude.png)

![Die Flächen des Auslasses, bereit, um eine Vierteldrehung in drei Segmenten rotiert zu werden; ihre untere Kante liegt auf der Achse, also werden die Blöcke Keile](../images/de/tools/create-revolve.png)

![Der Dialog Referenzgeometrie mit gewählter Auslassfläche: eine versetzte Ebene in der Vorschau, und eine zuvor erstellte Achse entlang x](../images/de/tools/reference-geometry.png)

![Eine um 30° um x gedrehte Referenzebene als Arbeitsebene: ihr Raster, jede fünfte Linie stärker und ihre Achsen am stärksten](../images/de/tools/work-plane.png)

![Ansicht > Standard-Kamerawinkel > Arbeitsebene: gerader Blick auf die geneigte Arbeitsebene, orthografisch, mit ihren Achsen nach rechts und oben](../images/de/tools/work-plane-view.png)

## Elemente bearbeiten

### Blockeditor

Der Blockeditor im Abschnitt Element der [Seitenleiste](reference.md#side_panel-window) legt fest, wie ein gewählter [Block](glossary.md#glossary-block) in Zellen geteilt wird: die [Zellanzahl](glossary.md#glossary-cell_count) und die [Gradierung](glossary.md#glossary-grading) in jeder seiner drei [Richtungen](glossary.md#glossary-block_direction), x1, x2 und x3. Er erscheint, sobald ein Block gewählt ist; [Block bearbeiten…](reference.md#command-create-edit_block) und [Element bearbeiten…](reference.md#command-mesh-edit_element) (`F2`) wählen den ausgewählten Block und bringen den Abschnitt in Sicht. Der gewählte Block zeigt, in welche Richtung seine Richtungen laufen. Seine [Region](glossary.md#glossary-cell_zone) wird über dem Editor im Abschnitt Element gesetzt und gilt sofort. [Mehr](reference.md#edit_block-window)

#### Optionen im Fenster

- **Verhältnis**: Expansionsverhältnis: die letzte Zelle über der ersten. Eine negative Zahl gilt als Kehrwert: -2 ergibt 0.5

  Das Verhältnis gilt für die ganze Kante, nicht von einer Zelle zur nächsten: Bei 20 Zellen macht ein Verhältnis von 10 jede Zelle etwa 13 % länger als die vorige. Die Zeile unter der Reihe zeigt die erste und letzte Zellgröße.

- **Anfang**: Kleine Zellen am Anfang, wachsend in einen gleichmäßigen Kern

  Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Der Anfang ist das Ende am Punkt 0 des Blocks. Die Hälfte der Zellen wächst von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

- **beide**: Kleine Zellen an beiden Enden, ein gleichmäßiger Kern dazwischen

  Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Jedes Ende bekommt 30 % der Zellen, wachsend von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

- **Ende**: Kleine Zellen am Ende, wachsend aus einem gleichmäßigen Kern

  Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Das Ende ist das vom Punkt 0 des Blocks abgewandte. Die Hälfte der Zellen wächst von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

- **Länge**: Anteil an der Länge (blockMesh skaliert die Anteile auf die Summe 1)

  Anteile von 1, 2 und 1 ergeben ein Viertel, eine Hälfte und ein Viertel der Länge, dasselbe wie 0.25, 0.5 und 0.25.

- **Zellen**: Anteil an den Zellen (skaliert wie die Längen, dann gerundet)

  Anteile von 1, 3 und 1 bei 50 Zellen ergeben 10, 30 und 10 Zellen. Das Segment mit dem größten Anteil nimmt, was die Rundung übrig lässt.

- **+ Segment**: Ein Segment nach dem letzten hinzufügen, wie dieses
- **Vorschau in der Ansicht**: Zeigt die bearbeiteten Zellanzahlen und die Gradierung vor Anwenden in der Ansicht, mit gezeichneten Zellunterteilungen

  Nichts ändert sich bis Anwenden; Abbrechen oder das Abwählen des Kästchens zeigt wieder das Netz, wie es ist. Dasselbe Kästchen steht im Flächeneditor.

- **🗑 (ein Segment)**: Dieses Segment entfernen
- **Kantengradierung**: Jede der vier Kanten einer Richtung für sich gradieren (edgeGrading); jede Kante geht auf die Blöcke über, die sie teilen

  Jede Richtung zeigt dann ihre vier Kanten, nach ihren Punkten benannt, jede mit eigener Zeile. Die Zellanzahl bleibt bei der Richtung.

- **Kante für Kante**: Die vier Kanten sind verschieden gradiert; bleibt so, außer Sie wählen ein Verhältnis oder Segmente, oder schalten die Kantengradierung ein
- **Zellanzahl einer Kante (nur angezeigt)**: Die Zellanzahl gehört zur Richtung des Blocks: im Blockeditor setzen
- **Region**: Die Region des Blocks, als seine Zellzone geschrieben; leer für keine

  Blöcke mit demselben Regionsnamen landen in einer Zellzone. Der Name muss ein einzelnes Wort sein.

- **Regionsliste**: Eine vorhandene Region wählen

### Flächeneditor

Der Flächeneditor im Abschnitt Element der [Seitenleiste](reference.md#side_panel-window) zeigt die gewählte [Fläche](glossary.md#glossary-face), sobald eine Fläche gewählt ist; [Fläche bearbeiten…](reference.md#command-mesh-edit_face) und [Element bearbeiten…](reference.md#command-mesh-edit_element) (`F2`) wählen die ausgewählte Fläche und bringen den Abschnitt in Sicht. [Mehr](reference.md#edit_face-window)

### Kanteneditor

Der Kanteneditor im Abschnitt Element der [Seitenleiste](reference.md#side_panel-window) zeigt die gewählte [Kante](glossary.md#glossary-edge), sobald eine Kante gewählt ist: ihre Form und, wenn sie zu einem Block gehört, ihre [Gradierung](glossary.md#glossary-grading). [Kante bearbeiten…](reference.md#command-mesh-edit_edge) und [Element bearbeiten…](reference.md#command-mesh-edit_element) (`F2`) wählen die ausgewählte Kante und bringen den Abschnitt in Sicht. [Mehr](reference.md#edit_edge-window)

#### Optionen im Fenster

- **Radius: Setzen**: Der Bogen nimmt diesen Radius an, auf der Seite, zu der er sich jetzt wölbt

  Die Enden bleiben, wo sie sind, und der Bogen geht weiter den kurzen oder den langen Weg herum. Ein Radius unter dem halben Abstand der Enden ist nicht erreichbar.

- **Umkehren (den Bogen)**: Zur anderen Seite wölben
- **+ Punkt**: Ein Punkt zwischen dem letzten und dem Ende, auf der Kurve
- **🗑 (ein Punkt)**: Diesen Punkt entfernen
- **… Punkte gleichmäßig verteilen**: Setzt so viele Punkte gleichmäßig entlang der Kurve, wie sie jetzt ist

  Die Kurve behält ihren Verlauf; nur die Punkte wandern entlang. Nützlich, nachdem Punkte ungleichmäßig gezogen wurden.

- **Gradierungspfeil (in der Ansicht)**: Der Pfeil auf der Kante zeigt, in welche Richtung die Gradierung läuft

  Die Gradierung läuft vom Ende zur Spitze: Ein Expansionsverhältnis über 1 lässt die Zellen zur Spitze hin wachsen.

- **Umkehren (die Gradierung)**: Die Gradierung umdrehen: Sie läuft vom anderen Ende

  Ein Verhältnis von 4 vom anderen Ende ist dasselbe wie 0.25 von diesem.

- **Block bearbeiten…**: Die Zellanzahl gehört zur Richtung des Blocks

  Wählt einen Block dieser Kante, sodass der Blockeditor ihn zeigt; dort wird die Anzahl seiner Richtung für alle Blöcke entlang von ihr gesetzt.

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Element bearbeiten…](reference.md#command-mesh-edit_element) | `F2` | Das Ausgewählte im Abschnitt Element zeigen: einen Block, sonst eine Fläche, sonst eine Kante |
| [Block bearbeiten…](reference.md#command-create-edit_block) | – | Den ausgewählten Block im Abschnitt Element zeigen: Zellanzahlen, Gradierung, Region |
| [Fläche bearbeiten…](reference.md#command-mesh-edit_face) | – | Die ausgewählte Fläche im Abschnitt Element zeigen: Patch, Zellanzahlen und Gradierung |
| [Kante bearbeiten…](reference.md#command-mesh-edit_edge) | – | Die ausgewählte Kante im Abschnitt Element zeigen: ihre Form und Gradierung |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Block bearbeiten…](reference.md#command-create-edit_block) | Einen Block. Der Schritt braucht den ganzen Block: Zerteilt ihn ein früherer Schritt, werden seine Zellen und Gradierungen nicht gesetzt. |
| [Fläche bearbeiten…](reference.md#command-mesh-edit_face) | Eine Fläche. Zerteilt sie ein früherer Schritt, bekommen alle Teile das Patch; ihre Zellen und Gradierungen brauchen den ganzen Block. |
| [Kante bearbeiten…](reference.md#command-mesh-edit_edge) | Eine Kante. Zerteilt sie ein früherer Schritt, bekommen alle Teile eine gerade oder projizierte Form; eine Kurve oder eine Gradierung braucht die ganze Kante. |

![Block bearbeiten mit Segmenten](../images/de/tools/edit-block.png)

![Eine geänderte, noch nicht angewendete Anzahl: Die Ansicht zeigt die Vorschau, Anwenden und Abbrechen warten darunter](../images/de/tools/edit-block-pending.png)

![Fläche bearbeiten](../images/de/tools/edit-face.png)

![Kante bearbeiten an einem Bogen](../images/de/tools/edit-edge-arc.png)

## Kantenformen

### Kanten projizieren

Das Fenster Kanten projizieren wählt die [Geometrie](glossary.md#glossary-geometry), der die gewählten Kanten folgen. Öffnen Sie es mit [Auf Geometrie projizieren…](reference.md#command-mesh-edge_project). [Mehr](reference.md#edge_shape-project_window)

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Kantenform > Gerade](reference.md#command-mesh-edge_straight) | – | Die gewählten Kanten wieder gerade machen |
| [Kantenform > Bogen](reference.md#command-mesh-edge_arc) | – | Die gewählten Kanten zu Bögen machen |
| [Kantenform > Spline](reference.md#command-mesh-edge_spline) | – | Die gewählten Kanten zu Splines durch Punkte entlang ihnen machen |
| [Kantenform > Polylinie](reference.md#command-mesh-edge_polyline) | – | Die gewählten Kanten zu Polylinien durch Punkte entlang ihnen machen |
| [Kantenform > B-Spline](reference.md#command-mesh-edge_bspline) | – | Die gewählten Kanten zu B-Splines nahe Punkten entlang ihnen machen |
| [Kantenform > Auf Geometrie projizieren…](reference.md#command-mesh-edge_project) | – | Die gewählten Kanten auf Geometrie projizieren, in einem Fenster gewählt |
| [Kantenform > Auf die passenden Kanten übertragen](reference.md#command-mesh-edge_copy_shape) | – | Die Form der gewählten Kante an die passenden Kanten geben |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Kantenform > Gerade](reference.md#command-mesh-edge_straight) | Gewählte Kanten. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Kantenform > Bogen](reference.md#command-mesh-edge_arc) | Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen. |
| [Kantenform > Spline](reference.md#command-mesh-edge_spline) | Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen. |
| [Kantenform > Polylinie](reference.md#command-mesh-edge_polyline) | Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen. |
| [Kantenform > B-Spline](reference.md#command-mesh-edge_bspline) | Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen. |
| [Kantenform > Auf Geometrie projizieren…](reference.md#command-mesh-edge_project) | Gewählte Kanten und eine oder zwei Geometrien. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Kantenform > Auf die passenden Kanten übertragen](reference.md#command-mesh-edge_copy_shape) | Eine gewählte Kante eines Blocks. Der Schritt braucht die ganze Kante. |

![Das Menü einer Kante](../images/de/tools/edge-menu.png)

![Ein neuer Spline mit seinen Rauten](../images/de/tools/edge-spline.png)

![Ein Spline, geformt durch Verschieben seines mittleren Punktes](../images/de/tools/edge-spline-shaped.png)

![Ein Bogen in Kante bearbeiten, der an die passenden Kanten gegeben werden soll](../images/de/tools/edge-arc-copy.png)

![Der Bogen an allen vier Kanten der Richtung](../images/de/tools/edge-arcs-copied.png)

![Das Fenster Kanten projizieren](../images/de/tools/edge-project.png)

![Eine auf eine Kugel projizierte Kante](../images/de/tools/edge-projected.png)

## Beziehungen, Sperren und Anker

### Beziehungen und Sperren

Das Fenster Beziehungen und Sperren hält die Form des Netzes beim Bearbeiten, wie die Bedingungen einer CAD-Skizze. Öffnen Sie es mit [Beziehungen und Sperren…](reference.md#command-mesh-relations). [Mehr](reference.md#relations-window)

#### Optionen im Fenster

- **Punkte verankern**: Keine Beziehung bewegt einen verankerten Punkt; nur Sie tun das.

  Punkte, die Sie eingeben oder auf etwas fangen, werden von selbst verankert. Anker lösen gibt die gewählten Punkte wieder frei.

- **Freiheitsgrade**: Freie Richtungen, in die sich die verbundenen Punkte und Bogenpunkte noch bewegen können, ohne eine Beziehung oder Sperre zu brechen. Voll bestimmt führt eine Kette von Beziehungen bis zu einer Sperre oder einem verankerten Punkt zurück.
- **überbestimmt**: Sie sagt nichts, was die Beziehungen und Sperren darüber nicht schon sagen; entfernen Sie sie oder eine von diesen.
- **Wie frei die Folgenden sind**: Wie frei ihre Folgenden noch sind
- **Tauschen**: Die Rollen umdrehen: Das erste folgende Element bleibt, die Referenz folgt

  War die Beziehung nicht erfüllt, bewegen sich die neuen Folgenden, um sie zu erfüllen; können sie es nicht, ändert sich nichts.

- **Umkehren**: Jetzt glatt: Die Kurve läuft durch den Punkt weiter. Umkehren: Sie kehrt dort um (eine Spitze)
- **Umkehren**: Jetzt eine Spitze: Beide Kanten verlassen den Punkt in dieselbe Richtung. Umkehren: glatt hindurch
- **Umkehren**: Jetzt paart sich Anfang mit Anfang. Umkehren: Anfang paart sich mit Ende
- **Umkehren**: Jetzt paart sich Anfang mit Ende. Umkehren: Anfang paart sich mit Anfang

### Variablen

Netz > Variablen öffnet diesen Dialog. Eine Variable ist ein Name mit einer Zahl oder einem Ausdruck aus anderen Variablen, etwa `L` mit `0.3` und `H` mit `L/2`. Sie werden oben in das blockMeshDict geschrieben, eine Zahl als `L 0.3;` und ein Ausdruck als `H #calc "$L / 2";`, in der Reihenfolge, in der sie voneinander abhängen. [Mehr](reference.md#variables-window)

#### Optionen im Fenster

- **Name**: Der Name der Variablen, wie das Dictionary ihn nach $ schreibt
- **Wert oder Ausdruck**: Eine Zahl, oder ein Ausdruck aus den anderen Variablen wie 2*L + 0.1
- **Entfernen**: Diese Variable entfernen; wird abgelehnt, solange noch etwas sie verwendet

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Beziehungen > Beziehungen und Sperren…](reference.md#command-mesh-relations) | – | Das Fenster Beziehungen und Sperren öffnen oder schließen |
| [Variablen…](reference.md#command-mesh-variables) | – | Zahlen und Ausdrücke benennen, die in jedem Zahlenfeld verwendet werden können |
| [Beziehungen > An Ort und Stelle sperren](reference.md#command-mesh-lock) | – | Die gewählten Elemente an Ort und Stelle sperren |
| [Beziehungen > Entsperren](reference.md#command-mesh-unlock) | – | Die Sperren von den gewählten Elementen nehmen |
| [Beziehungsmarken](reference.md#command-display-relation_marks) | – | Die Marken der Beziehungen und Sperren zeigen oder verbergen |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Beziehungen und Sperren](reference.md#relations-window) | Eine Auswahl, die zur Beziehung passt, wie ihre Schaltfläche sagt, wenn der Zeiger auf ihr ruht, und die sie zusammen mit den vorhandenen Beziehungen und Sperren erfüllen kann. Der Schritt braucht alle seine Elemente ganz: Er wird nicht ausgeführt, wenn eines fehlt oder zuvor zerteilt wurde. Punkte lassen sich einzeln verankern und lösen. |
| [Variablen…](reference.md#command-mesh-variables) | Namen aus Buchstaben, Ziffern und `_` und Ausdrücke, die sich ausrechnen lassen. Eine Variable, die ein Schritt benutzt, lässt sich nicht entfernen. |
| [Beziehungen > An Ort und Stelle sperren](reference.md#command-mesh-lock) | Gewählte Punkte, Kanten, Flächen oder Blöcke. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Beziehungen > Entsperren](reference.md#command-mesh-unlock) | Gewählte Elemente. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |

![Das Fenster Beziehungen und Sperren mit zwei parallelen Kanten](../images/de/tools/relations-window.png)

![Ein Verschieben eines gesperrten Punktes, mit dem Grund abgelehnt](../images/de/tools/relations-refused.png)

![Treibende Bemaßungen in der Ansicht: ein Abstand über den ersten Block, seine Länge entlang x, und der Winkel an der Ecke der Verjüngung; ein Doppelklick auf einen Wert ändert ihn](../images/de/tools/dimensions.png)

![Der Dialog Variablen mit zwei Zahlen und einem Ausdruck, und einer gewählten Ecke des Auslasses: ihr x durch die Variable L gegeben](../images/de/tools/variables.png)

## Patches und Regionen

### Patch zuweisen

Patch zuweisen legt Rand-[Flächen](glossary.md#glossary-face) in [Patches](glossary.md#glossary-patch). Öffnen Sie es mit [Patch](reference.md#command-mesh-assign_patch) (`P`): Der Auswahlfilter wechselt auf Flächen, und das Fenster bleibt offen, während Sie Flächen wie üblich wählen, per Klick oder mit einem Rahmen. [Mehr](reference.md#patch_editor-assign_patch_window)

### Region zuweisen

Region zuweisen legt [Blöcke](glossary.md#glossary-block) in [Regionen](glossary.md#glossary-cell_zone); blockMesh schreibt jede Region als Zellzone. Öffnen Sie es mit [Region](reference.md#command-mesh-assign_region) (`Shift+P`): Der Auswahlfilter wechselt auf Blöcke, und das Fenster bleibt offen, während Sie Blöcke wie üblich wählen. [Mehr](reference.md#patch_editor-assign_region_window)

### Patch-Editor

Der Patch-Editor ändert einen [Patch](glossary.md#glossary-patch): seinen Namen, seinen [Typ](glossary.md#glossary-patch_type) und die Gruppen, zu denen er gehört. Öffnen Sie ihn aus der Legende: Rechtsklick auf eine Patch-Zeile und Bearbeiten… wählen. Für den [Standard-Patch](glossary.md#glossary-default_patch) setzt er den Namen und Typ, den Flächen ohne Patch bekommen. Dasselbe Menü löscht einen Patch; seine Flächen kommen dann zum Standard-Patch. [Mehr](reference.md#patch_editor-window)

#### Optionen im Fenster

- **patch**: Ein einfacher Rand: Einlässe, Auslässe, offene Seiten.
- **wall**: Eine Wand (Wandfunktionen und Wandabstand verwenden sie).
- **empty**: Vorder- und Rückseite eines 2D-Netzes (eine Zelle quer).

  Geben Sie ihm jede Fläche parallel zur Strömungsebene, auf beiden Seiten; das Netz ist dazwischen eine Zelle dick.

- **symmetryPlane**: Eine ebene Symmetrieebene.
- **symmetry**: Symmetrie auf einer Oberfläche, die nicht eben sein muss.
- **wedge**: Die Seiten eines achsensymmetrischen Keils (eine Zelle quer).

  Zwei wedge-Patches, je einer auf jeder Seite einer dünnen Scheibe von einigen Grad um die Achse; das Netz ist darum eine Zelle dick.

- **cyclic**: Koppelt seine Flächen eins zu eins mit denen des Nachbar-Patches, über eine Transformation: periodische Seiten, oder ein zusammenfallendes Interface für einen Lüfter- oder Schikanensprung.

  Beide Patches brauchen dieselbe Zahl von Flächen. Mit automatischer Transformation ermittelt OpenFOAM die Drehung oder Verschiebung zwischen ihnen aus ihren Flächen.

- **cyclicSlip**: Ein cyclic, dessen Punkte entlang des Interface gleiten, wenn sich das Netz bewegt.
- **mapped**: Nimmt Werte von einem anderen Patch (hier oder in einer anderen Region), etwa ein rückgeführter Einlass.

  Nennen Sie den Nachbar-Patch, und seine Region, wenn er in einem anderen Netz liegt.

- **mappedWall**: Eine Wand, die Werte mit einem anderen Patch austauscht: gekoppelte Wände zwischen Regionen oder die zwei Seiten einer thermischen Schikane.
- **mappedInternal**: Nimmt Werte aus den Zellen in einem Versatz von seinen Flächen, etwa ein ausgebildeter Einlass.
- **mappedExtrudedWall**: Eine Wand, gekoppelt mit einer aus ihr extrudierten Region (ein Film oder eine thermische Schikanenregion).
- **Andere…**: Jedes andere Typwort von OpenFOAM 14, wie eingegeben geschrieben.
- **Beide Seiten koppeln**: Der Nachbar bekommt denselben Typ, der diesen Patch nennt, mit der umgekehrten Transformation; ein früherer Partner wird freigegeben

  Ohne dies geben Sie dem Nachbarn selbst einen passenden Typ: OpenFOAM 14 bricht ab, wenn der Nachbar eines cyclic nicht cyclic ist oder die zwei Transformationen nicht übereinstimmen.

- **Aus der Geometrie ermitteln**: Füllt die Transformation aus, die OpenFOAM 14 aus den Flächen der zwei Patches findet (eine gegebene Achse und ein gegebener Mittelpunkt bleiben)

  OpenFOAM prüft, dass die Transformation den Mittelpunkt einer Seite auf den Mittelpunkt der anderen trägt. Die Prüfungen hier tun dasselbe vor dem Export.

- **Region**: neighbourRegion: die Region, aus der die Werte kommen; leer für dieses Netz

  Eine Netzregion eines Mehrregionen-Case, etwa der Festkörper neben diesem Fluid. Ihr Patch wird dann unter "Patch dieser Region" gewählt.

### Neue Gruppe

Patches können zu Gruppen gehören (`inGroups`), sodass ein Case Randbedingungen für die ganze Gruppe auf einmal setzen kann statt Patch für Patch. Dieses Fenster benennt eine neue Gruppe für die Patches, für die es geöffnet wurde: aus einer Patch-Zeile der Legende, oder aus dem Rechtsklickmenü auf Flächen im Fenster Patch zuweisen, wo es die Patches der gewählten Flächen nimmt. [Mehr](reference.md#patch_editor-new_group_window)

### Nicht-konforme Kopplungen

Nicht-konforme Kopplungen verbinden zwei [Patches](glossary.md#glossary-patch), deren Flächen nicht übereinstimmen müssen, etwa das gleitende Interface um ein rotierendes Teil. OpenFOAM 14 tut dies nicht in blockMesh. blockMesh baut die zwei Seiten als einfache `patch` oder `wall`, und das Hilfsprogramm createNonConformalCouples koppelt sie danach, aus `createNonConformalCouplesDict`. Der Export schreibt dieses Dictionary neben das blockMeshDict. Öffnen Sie das Fenster mit [Nicht-konforme Kopplungen…](reference.md#command-mesh-non_conformal_couples). [Mehr](reference.md#couples-window)

#### Optionen im Fenster

- **Name**: createNonConformalCouples nennt die gekoppelten Patches <name>_on_<patch>

  Ein Wort, das keine andere Kopplung verwendet.

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Zuweisen > Patch](reference.md#command-mesh-assign_patch) | `P` | Das Fenster Patch zuweisen für die ausgewählten Flächen öffnen oder schließen |
| [Zuweisen > Region](reference.md#command-mesh-assign_region) | `Shift+P` | Das Fenster Region zuweisen für die ausgewählten Blöcke öffnen oder schließen |
| [Nicht-konforme Kopplungen…](reference.md#command-mesh-non_conformal_couples) | – | Das Fenster Nicht-konforme Kopplungen öffnen |
| [Zuweisen (in einem Zuweisen-Fenster) (nur Tasten)](reference.md#command-assign-assign) | `Enter` | Die gewählten Flächen oder Blöcke in den gewählten Patch oder die gewählte Region legen |
| [Zuweisung aufheben (in einem Zuweisen-Fenster) (nur Tasten)](reference.md#command-assign-unassign) | `U` | Die gewählten Flächen aus ihren Patches oder die gewählten Blöcke aus ihrer Region nehmen |
| [Neuer Patch oder neue Region (in einem Zuweisen-Fenster) (nur Tasten)](reference.md#command-assign-new) | `N` | Einen neuen Patch oder eine neue Region beginnen, im Namensfeld |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Patch-Editor](reference.md#patch_editor-window) | Das Patch und, wenn Sie den Namen ändern, einen freien; ein gekoppelter Typ braucht auch das Partnerpatch. Der Schritt braucht das Patch. |
| [Zuweisen > Patch](reference.md#command-mesh-assign_patch) | Gewählte äußere oder lose Flächen; Flächen zwischen zwei Blöcken werden ausgelassen. Ein neues Patch braucht einen freien Namen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. Er braucht das Patch, wenn ein früherer Schritt es erzeugt. |
| [Zuweisen > Region](reference.md#command-mesh-assign_region) | Gewählte Blöcke und den Namen der Region. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Nicht-konforme Kopplungen…](reference.md#command-mesh-non_conformal_couples) | Zwei verschiedene Patches und einen freien Namen. Der Schritt braucht beide Patches. |

![Das Fenster Patch zuweisen](../images/de/tools/patches-assign.png)

![Das Fenster Region zuweisen](../images/de/tools/patches-assign-region.png)

![Das Menü eines Patches in der Legende](../images/de/tools/patches-legend-menu.png)

![Ein cyclic-Patch im Patch-Editor](../images/de/tools/patches-editor-cyclic.png)

![Zwei cyclic-Seiten, die nicht mehr zusammenpassen](../images/de/tools/patches-cyclic-mismatch.png)

![Das Fenster Nicht-konforme Kopplungen](../images/de/tools/patches-couples.png)

## Netzwerkzeuge

### Muster

Muster kopiert, was ausgewählt ist: jeden ausgewählten Punkt und jede Linie, Fläche und jeden Block, dessen Punkte alle ausgewählt sind. Öffnen Sie es mit [Spiegeln](reference.md#command-mesh-mirror), [Linear](reference.md#command-mesh-linear_pattern) oder [Polar](reference.md#command-mesh-polar_pattern); das Fenster kann zwischen den dreien wechseln. [Mehr](reference.md#replicate-window)

#### Optionen im Fenster

- **Griffe in der Ansicht**: Oder den runden Griff in der Ansicht ziehen; der eckige dreht die Richtung
- **eine Instanz auseinander**: Jede Kopie beginnt, wo die vorige endet, und teilt deren Punkte

  Der Abstand ist dann die Länge der Auswahl entlang der Richtung, sodass die Kopien eine zusammenhängende Reihe bilden.

- **Volle Umdrehung**: Ganz herum: Die Kopien (oder Segmente) und das Original teilen den Kreis gleichmäßig
- **Winkel zwischen Kopien**: Die Drehung von einer Kopie (oder einem Segment) zur nächsten; der Winkel zur letzten folgt
- **Winkel zwischen Original und letzter Kopie**: Die Drehung vom Original zur letzten Kopie (oder zum Ende des letzten Segments); der Winkel dazwischen folgt
- **wählen**: In der Ansicht auf eine Kante oder eine Referenzachse klicken, um ihre Achse zu übernehmen: die Linie einer geraden Kante, die Kreisachse eines Bogens
- **Die Kopien anpassen**: Die Kopien übernehmen die Zellanzahlen der Blöcke, auf die sie treffen; jeder Block, der diese Richtungen teilt, folgt
- **Die vorhandenen Blöcke anpassen**: Die schon vorhandenen Blöcke übernehmen die Zellanzahlen der Kopien; jeder Block, der diese Richtungen teilt, folgt
- **Nicht verbinden: dünne Wand**: Die Kopien behalten auf diesen Flächen ihre eigenen Punkte, sodass jede Seite ihre eigene Fläche hat: eine dünne Wand im Gebiet, der ein Wand-Patch zu geben ist

### Punkte zusammenführen

Punkte zusammenführen vereint die ausgewählten [Punkte](glossary.md#glossary-point). Öffnen Sie es mit [Punkte zusammenführen…](reference.md#command-mesh-merge_points). [Mehr](reference.md#merge_points-window)

### Werkzeug Unterteilen

Unterteilen schneidet [Blöcke](glossary.md#glossary-block) in zwei. Schalten Sie das Werkzeug mit [Unterteilen](reference.md#command-mesh-subdivide) (`Ctrl+R`) ein und zeigen Sie dann auf eine Kante eines Blocks: Ein Ring zeigt, wo der Schnitt verlaufen würde. Klicken Sie, um dort zu schneiden, oder drücken Sie auf die Kante und ziehen Sie entlang, um den Ring vor dem Loslassen zu verschieben. [Mehr](reference.md#subdivide-window)

### Trennen

Trennen schneidet das Netz entlang einer Ebene in zwei Seiten, die sich berühren, aber keine Punkte teilen. Die Flächen dazwischen werden ein Paar aufeinanderliegender [Patches](glossary.md#glossary-patch), `<name>_a` auf der nahen Seite und `<name>_b` auf der Seite, in die die Normale zeigt: ein Interface für einen Lüfter, eine Schikane oder ein gleitendes Teil. Öffnen Sie es mit [Trennen (Interface)…](reference.md#command-mesh-split). [Mehr](reference.md#split-window)

#### Optionen im Fenster

- **Griffe in der Ansicht**: Oder den runden Griff in der Ansicht ziehen; der eckige dreht die Ebene
- **Ungekoppelt (patch)**: Zwei einfache Patches: später koppeln, etwa nicht-konform mit createNonConformalCouples nach blockMesh.
- **Gekoppelt (cyclic)**: Ein cyclic-Paar ohne Transformation: Die Strömung tritt durch, als wären die Seiten verbunden, und Sprungbedingungen (Lüfter, poröse Schikane) können darauf gesetzt werden.
- **Baffle, gekoppelte Wände (mappedWall)**: Zwei Wände, die Werte miteinander austauschen, für eine thermische Schikane.
- **Baffle, einfache Wände (wall)**: Zwei Wände: eine dünne feste Schikane.
- **Nicht-konforme Kopplung (nach blockMesh)**: Zwei einfache Patches, gekoppelt durch createNonConformalCouples nach blockMesh (in createNonConformalCouplesDict geschrieben): Die Zellen der beiden Seiten müssen nicht übereinstimmen, wie bei einem gleitenden oder rotierenden Interface.

### Vorlagen

Das Fenster Vorlagen fügt ein [fertiges Netz](glossary.md#glossary-template) hinzu. Die Vorlagen sind in vier Gruppen sortiert: Bausteine (vom Quader und den O-Grids bis zum Rohrkrümmer, Ringspalt, zur Kugel und zum Torus), Benchmark-Fälle mit veröffentlichten Vergleichsdaten (von der deckelgetriebenen Kavität und der rückspringenden Stufe bis zum NACA 0012, dem wandmontierten Würfel, der FDA-Düse und je einem Schaufelkanal von NASA Rotor 37 und Rotor 67), Anwendungen (Venturi-Rohr, Messblende, Düse, Labyrinthdichtung, Kanal mit Rippen, Windkanal) und blockMesh-Techniken (der achsensymmetrische Keil, Mehrfach-Gradierung, die gekrümmten Kantentypen, zyklische Patches). Vorlagen, die noch kommen, stehen ausgegraut unter „Geplant“ in ihrer Gruppe. [Mehr](reference.md#templates-window)

#### Optionen im Fenster

- **Erstellen…**: Wählen, wohin das neue blockMeshDict kommt; es öffnet sich sofort
- **Einfügen**: In das geöffnete Modell setzen, ein Rückgängig-Schritt

### Punkte neu ordnen

Punkte neu ordnen nimmt die acht Ecken eines [Blocks](glossary.md#glossary-block) in anderer Reihenfolge. Nichts bewegt sich: Nur welche Ecke Punkt 0 ist, und damit in welche Richtung die [Richtungen](glossary.md#glossary-block_direction) x1, x2 und x3 laufen. Die Zellanzahlen und die Gradierung gehen mit ihren Richtungen. Öffnen Sie es für einen ausgewählten Block mit [Punkte neu ordnen (erweitert)…](reference.md#command-mesh-reorder_vertices_advanced). [Mehr](reference.md#templates-reorder_window)

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Muster > Spiegeln](reference.md#command-mesh-mirror) | – | Die gewählten Blöcke an einer Ebene spiegeln |
| [Muster > Linear](reference.md#command-mesh-linear_pattern) | – | Die gewählten Blöcke entlang einer Richtung kopieren |
| [Muster > Polar](reference.md#command-mesh-polar_pattern) | – | Die gewählten Blöcke um eine Achse kopieren |
| [Punkte zusammenführen…](reference.md#command-mesh-merge_points) | – | Das Fenster Punkte zusammenführen öffnen, um nahe beieinander liegende Punkte zu vereinen |
| [Form > Unterteilen](reference.md#command-mesh-subdivide) | `Ctrl+R` | Das Werkzeug Unterteilen ein- oder ausschalten: einen Ring von Blöcken in zwei schneiden |
| [Blöcke verbinden](reference.md#command-mesh-join_blocks) | `Ctrl+J` | Die zwei gewählten Blöcke zu einem verbinden |
| [Trennen (Interface)…](reference.md#command-mesh-split) | – | Das Netz entlang einer Ebene in ein Paar zusammenfallender Patches trennen |
| [Vorlagen…](reference.md#command-mesh-templates) | – | Das Fenster Vorlagen öffnen, um ein fertiges Netz hinzuzufügen |
| [Punkte neu ordnen](reference.md#command-mesh-reorder_vertices) | – | Die Ecken der ausgewählten Blöcke neu ordnen: richtig herum, Richtungen nahe +X, +Y, +Z |
| [Punkte neu ordnen (erweitert)…](reference.md#command-mesh-reorder_vertices_advanced) | – | Das Fenster Punkte neu ordnen für den ausgewählten Block öffnen, um die Reihenfolge zu wählen |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Muster > Spiegeln](reference.md#command-mesh-mirror) | Eine Auswahl und eine Ebene. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenz, von der die Ebene stammt. |
| [Muster > Linear](reference.md#command-mesh-linear_pattern) | Eine Auswahl und eine Richtung. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist. |
| [Muster > Polar](reference.md#command-mesh-polar_pattern) | Eine Auswahl und eine Achse. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenzachse, um die er läuft. |
| [Punkte zusammenführen…](reference.md#command-mesh-merge_points) | Zwei oder mehr Punkte, nahe genug beieinander, wenn Sie nach Abstand zusammenführen. Kein Block darf weiter als zu einem Keil zusammenfallen. Der Schritt geht weiter, solange zwei der Punkte übrig sind. |
| [Form > Unterteilen](reference.md#command-mesh-subdivide) | Eine Kante eines Blocks. Ihr Ring muss durch jeden Block weiterlaufen, den er trifft, und darf keinen zweimal schneiden. Der Schritt braucht die ganze Kante. |
| [Blöcke verbinden](reference.md#command-mesh-join_blocks) | Zwei Blöcke mit einer gemeinsamen Fläche mit vier Ecken, in derselben Region, mit Seitenflächen in denselben Patches, die einen richtigen Block ergeben. Der Schritt braucht beide Blöcke. |
| [Trennen (Interface)…](reference.md#command-mesh-split) | Eine Ebene, die jeden Block, den sie trifft, in vier Kanten einer Richtung schneidet, mit Blöcken auf beiden Seiten, und zwei freie Patchnamen. Der Schritt schneidet, was die Ebene dann trifft. |
| [Vorlagen…](reference.md#command-mesh-templates) | Einen Ort, an dem kein Block der Vorlage genau auf einem vorhandenen liegt. |
| [Punkte neu ordnen](reference.md#command-mesh-reorder_vertices) | Gewählte Blöcke. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. |
| [Punkte neu ordnen (erweitert)…](reference.md#command-mesh-reorder_vertices_advanced) | Einen Block und zwei verschiedene Achsen für x1 und x2. |

![Muster, polar](../images/de/tools/tools-replicate-polar.png)

![Eine Spiegelung, deren Kopie den Kern an einer Fläche mit anderen Zellanzahlen treffen würde: die drei Wege](../images/de/tools/tools-pattern-cells-differ.png)

![Punkte zusammenführen](../images/de/tools/tools-merge-points.png)

![Unterteilen](../images/de/tools/tools-subdivide.png)

![Trennen](../images/de/tools/tools-split.png)

![Vorlagen](../images/de/tools/tools-templates.png)

![Ein Quader aus den Vorlagen](../images/de/tools/templates-inserted.png)

![Punkte neu ordnen](../images/de/tools/tools-reorder.png)

## Geometrie

### Geometrie

Das Geometriefenster führt die Oberflächen der [Geometrie](glossary.md#glossary-geometry)-Einträge des Dictionarys auf: Formen wie Quader, Kugel, Zylinder oder Ebene, und Oberflächendateien. Jede Zeile sagt, woraus sie gelesen wurde, und hat einen eigenen Schalter, um sie in der Ansicht zu zeigen; [Geometrieoberflächen](reference.md#command-display-geometry) (`Alt+G`) zeigt oder verbirgt alle. Öffnen Sie das Fenster mit [Geometrie…](reference.md#command-display-geometry_window). [Mehr](reference.md#geometry-window)

#### Optionen im Fenster

- **Datei importieren…**: Eine STEP-, STL- oder OBJ-Datei wählen: Sie wird ein Eintrag triSurface. Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie sucht.

### Geometrie importieren

Kanten lassen sich auf [Geometrie](glossary.md#glossary-geometry) projizieren, und Punkte fangen darauf. *Datei > Geometrie importieren* liest eine Datei dafür; bis Sie auf Importieren klicken, zeigt die Ansicht ihre scharfen Kanten dort, wo sie sein wird. [Mehr](reference.md#geometry-import_window)

#### Optionen im Fenster

- **Einheit der Datei**: Die Einheit, in der die Datei gezeichnet wurde; sie sagt es nicht selbst. Achten Sie auf die Größe darunter: Sie muss die des echten Teils sein
- **Größe**: Der Quader um die Datei, so groß, wie sie im Netz sein wird
- **Größte Abweichung**: Wie weit die Dreiecke von den ursprünglichen Flächen entfernt sein dürfen. Kleiner ist genauer und gibt mehr Dreiecke; bleiben Sie deutlich unter der Höhe der ersten Zelle an einer Wand
- **Importieren**: Die Datei in den Geometrieordner des Case legen und zur Geometrie des Dictionarys hinzufügen

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Geometrieoberflächen](reference.md#command-display-geometry) | `Alt+G` | Die Geometrieoberflächen zeigen oder verbergen |
| [Geometrie…](reference.md#command-display-geometry_window) | – | Das Geometriefenster öffnen oder schließen: die Oberflächen, jede gezeigt oder verborgen |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Geometrie importieren](reference.md#geometry-import_window) | Die Datei der Oberfläche, ihre Einheit und einen freien Namen. |

![Das Geometriefenster](../images/de/tools/geometry-window.png)

![Eine STEP-Datei vor dem Import, ihre Kanten in der Ansicht](../images/de/tools/geometry-import.png)

## Prüfungen und Meldungen

### Meldungsleiste

Das Modell wird beim Bearbeiten geprüft, und die Meldungsleiste führt auf, was die Prüfungen fanden. [Fehler](glossary.md#glossary-report) sind das, woran blockMesh abbrechen würde, Warnungen das, was es annimmt, was aber wahrscheinlich ein schlechtes oder ungewolltes Netz ergäbe, und Hinweise sind nur Information. Die Zahlen in der Statusleiste öffnen die Leiste. [Mehr](reference.md#reports-window)

#### Optionen im Fenster

- **Fehler, Warnungen, Hinweise**: Diese Meldungen zeigen oder verbergen
- **Eine Meldungszeile**: Zum Zeigen in der Ansicht klicken
- **Eine Meldung verwerfen**: Verwerfen: diese Meldung (oder Gruppe) in diesem Projekt ausblenden, bis ihr Problem gelöst ist und wiederkommt
- **Verworfene anzeigen**: Die verworfenen Meldungen zurück in die Liste holen
- **Ein Hinweis**: Zum Schließen klicken
- **Meldungszahlen in der Statusleiste**: Die Meldungsleiste zeigen

  Die Zahlen sind die Fehler, Warnungen und Hinweise, die die Prüfungen fanden, in ihren Farben; solange es keine gibt, sind sie grau.

- **Einheiten in der Statusleiste**: Wie das Dictionary seine Koordinaten skaliert, dann die Einheit, in der Längen gezeigt werden (Meter, außer das Dictionary oder Sie nennen eine andere); Rechtsklick zeigt sie in einer anderen Einheit

  Die hier gewählte Einheit gehört dem geöffneten Projekt, wie auf der Seite Allgemein der Einstellungen; ohne geöffnetes Dictionary ist es Ihr Standard.

- **Hochachse in der Statusleiste**: Die Weltachse, die in der Ansicht nach oben zeigt; Rechtsklick wählt eine andere

  Die Ansichten stehen aufrecht um sie. Im Drehteller-Orbit ist sie auch die Achse, um die sich die Ansicht dreht. Die Achsen in der Ecke der Ansicht bieten dasselbe Menü.

### Netzqualität

Netz > Netzqualität öffnet diesen Dialog. Er rechnet die Zellen so aus, wie blockMesh sie erzeugen würde, ohne OpenFOAM zu starten, und zeigt die Werte, die checkMesh für sie melden würde. Solange er offen ist, folgen die Werte jeder Änderung einen Moment später; blasse Werte sind die von vor der letzten Änderung. [Mehr](reference.md#mesh_quality-window)

#### Optionen im Fenster

- **Schlechteste Zellen zeigen**: Die schlechtesten Zellen in der Ansicht über dem Modell umranden
- **Berechnen**: Dieses Netz trotz seiner Größe ausrechnen; das kann dauern und viel Speicher brauchen

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Meldungsleiste](reference.md#command-window-reports) | `F9` | Die Meldungsleiste zeigen oder verbergen |
| [Netzqualität…](reference.md#command-mesh-quality) | – | Den Dialog Netzqualität öffnen oder schließen: was checkMesh zu diesem Netz sagen würde |

### Was die Werkzeuge brauchen

| Werkzeug | Braucht |
|---|---|
| [Netzqualität…](reference.md#command-mesh-quality) | Blöcke, deren Zellen zusammenpassen. Ein Netz mit mehr als 5 Millionen Zellen wird nur auf Wunsch ausgerechnet. |

![Die Meldungsleiste](../images/de/tools/reports-panel.png)

![Der Block einer Meldung, ausgewählt und in Sicht](../images/de/tools/reports-focused.png)

![Der Dialog Netzqualität an einem Kanal, dessen Oberseite seitlich verzogen ist, und die schlechtesten Zellen umrandet](../images/de/tools/mesh-quality.png)

## Die Seitenleiste

### Seitenleiste

Die Seitenleiste enthält, von oben: die [Legende](reference.md#legend-window) der Regionen und Patches; den Abschnitt Werkzeug, mit den Werkzeugen in Familien, je eine Zeile (Auswählen: Rahmen, Klick; Transformationsmodus: Geometrie, Bezugspunkt, ob eine Transformation die gewählten Punkte bewegt oder nur den Bezugspunkt, um den sie dreht und skaliert; Transformieren: Verschieben, Drehen, Skalieren; Form: Unterteilen, Extrudieren, Rotieren, die Blöcke bauen oder teilen und keinen Bezugspunkt brauchen; Muster: Spiegeln, Linear, Polar; Zuweisen: Patch, Region), den Auswahlmodus (Auto, Punkte, Linien, Flächen, Blöcke) und die Optionen des benutzten Werkzeugs (den [Werkzeugdialog](reference.md#tool_dialog-window), Unterteilen, die Zuweisen-Dialoge); den offenen Dialog (Extrudieren, Rotieren, Referenzgeometrie, Muster, Punkte zusammenführen, Trennen, Nicht-konforme Kopplungen, Kanten projizieren, Patch bearbeiten, Geometrie, Vorlagen, Punkte neu ordnen, Neue Patch-Gruppe) und [Beziehungen und Sperren](reference.md#relations-window); den Abschnitt Element; und das [Inventar](reference.md#inventory-window) des ganzen Modells, zugeklappt, bis Sie es öffnen. Verlauf und Einstellungen bleiben eigene Fenster. Sie scrollt als eine Spalte, sodass ein langer Dialog den Rest nach unten schiebt, statt das Modell zu verdecken. Ziehen Sie ihren Rand, um sie breiter oder schmaler zu machen. [Mehr](reference.md#side_panel-window)

### Inventar

Der Abschnitt Inventar unten in der Seitenleiste führt das ganze Modell auf, damit kein Element verloren geht. Er beginnt zugeklappt; klicken Sie auf seine Überschrift, um ihn zu öffnen. Seine erste Zeile zählt die Punkte, Kanten, Flächen und Blöcke; sind einige davon in keinem Block, sagt eine zweite Zeile, wie viele. blockMesh vernetzt nur Blöcke, also ist ein Punkt, eine Kante oder Fläche ohne Block entweder der Anfang von etwas noch nicht Fertigem (eine noch nicht extrudierte Fläche) oder übrig geblieben. [Mehr](reference.md#inventory-window)

#### Optionen im Fenster

- **Nach Typ**: Jedes Element nach seinem Typ aufführen: Punkte, Kanten, Flächen, Blöcke, Patches, Regionen
- **Nach Hierarchie**: Das Modell als Baum zeigen: Regionen enthalten Blöcke, Blöcke Flächen, Flächen Kanten, Kanten Punkte

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Seitenleiste](reference.md#command-window-side_panel) | – | Die Seitenleiste zeigen oder verbergen |

![Der Abschnitt Element mit einem gewählten Punkt: seine Position und wovon er Teil ist](../images/de/tools/element-point.png)

![Das Inventar nach Typ, mit der Punktliste geöffnet beim gerade gewählten Punkt](../images/de/tools/inventory-by-type.png)

![Das Inventar nach Hierarchie: der Weg von der Region über einen Block, eine Fläche und eine Kante zum gerade gewählten Punkt](../images/de/tools/inventory-tree.png)

## Einstellungen

### Einstellungen

Das Einstellungsfenster legt fest, wie gui4blockMesh aussieht und arbeitet. Jede Änderung gilt sofort. Öffnen Sie es mit [Einstellungen…](reference.md#command-edit-preferences) (`Ctrl+Comma`). [Mehr](reference.md#preferences-window)

#### Optionen im Fenster

- **Als Standard übernehmen**: Die Werte dieser Seite zu Ihren Standardwerten für jedes Projekt machen
- **Standardwerte verwenden**: Dieses Projekt folgt auf dieser Seite wieder Ihren Standardwerten
- **Herkunftsmarke: eigener Wert**: Der eigene Wert dieses Projekts gilt. Klicken, um stattdessen Ihren Standard zu verwenden.
- **Herkunftsmarke: eigener Wert, gleich dem Standard**: Der eigene Wert dieses Projekts gilt (gleich Ihrem Standard). Klicken, um Ihrem Standard zu folgen.
- **Herkunftsmarke: Standard**: Ihr Standard gilt. Ändern Sie den Wert, um den eigenen dieses Projekts zu setzen.
- **Anzeigeeinheit**: Worin Sie überall sehen und eingeben; das Modell bleibt darunter in Metern

  "Wie im Dictionary" zeigt die eigene Einheit des Dictionarys, wenn es eine nennt (`units [mm];`), und sonst Meter: Ein bloßer Faktor wie `scale 0.1` nennt keine Einheit. Die Statusleiste sagt immer, welche Einheit gezeigt wird.

- **Einheit beim Schreiben**: Der scale, den das Dictionary beim Export bekommt
- **Signifikante Stellen**: Behaltene Stellen jeder geschriebenen Koordinate, gezählt von der Größe des ganzen Modells, sodass kleine Geometrie in jeder Einheit ihre Einzelheiten behält und Rundungsreste (etwa 0.00000000000000287) als 0 geschrieben werden
- **Variablen beim Export**: Das Dictionary mit seinen Variablen und Ausdrücken schreiben oder mit jedem Ausdruck zu einer Zahl ausgerechnet. Der Exportdialog beginnt damit und kann für einen einzelnen Export abweichen
- **Kommentare beim Export**: Die Schritte, Beziehungen, Sperren und lose Geometrie als Kommentare im Dictionary behalten oder ein sauberes ohne sie schreiben. Der Exportdialog beginnt damit und kann für einen einzelnen Export abweichen
- **Oberflächengröße**: Die Größe der ganzen Oberfläche: Text, Menüs, Fenster, Leisten und die Legende der Regionen und Patches
- **Gizmo-Größe**: Eine Lupe für das Transformationsgizmo, die Ansichtsachsen, den Ansichtswürfel und die Ansichtskugel, und die Richtungsmarken
- **Flächen und Blöcke schließen**: Eine neue Kante, die eine Schleife schließt, ergibt die Fläche, eine neue Fläche, die eine Hülle schließt, den Block
- **Zusammenfallende Punkte zusammenführen**: Ein Punkt, der genau auf einen anderen fällt (wie beim Fangen mit Ctrl), wird mit dem schon vorhandenen zusammengeführt
- **Platzierte Punkte verankern**: Ein Punkt, den Sie eingeben oder fangen, wird verankert: Beziehungen bewegen ihn nie, nur Sie. Verankern und lösen von Hand im Fenster Beziehungen
- **Prüfen beim Ziehen**: Aus: Die Prüfung läuft, wenn das Ziehen endet (schneller bei großen Modellen)
- **Zellen eines neuen Blocks**: Je Richtung, wo kein Nachbarblock entscheidet
- **Bearbeitungen, die Beziehungen widersprechen**: Wenn die Beziehungen zwischen Kanten einer Bearbeitung nicht nachgeben können. Eine aufgehobene Beziehung wird entfernt (Rückgängig bringt sie zurück), und der Hinweis nennt sie. Sperren werden nie aufgehoben.
- **Flächeninhaltsbeziehungen: größtes Seitenverhältnis**: Wie weit eine Flächeninhaltsbeziehung (fest, gleich oder Verhältnis) eine Fläche strecken darf, um ihren Flächeninhalt zu halten: die mittlere Länge eines Paars gegenüberliegender Seiten über die des anderen. Eine Bearbeitung, die eine Fläche weiter strecken würde, wird abgelehnt, und der Hinweis nennt die Fläche; eine Fläche, die schon über der Grenze liegt, darf so bleiben
- **Flächeninhaltsbeziehungen: kleinster Eckwinkel**: Wie weit eine Flächeninhaltsbeziehung eine Ecke einer Fläche schließen darf, um ihren Flächeninhalt zu halten. Eine Bearbeitung, die eine Ecke weiter schließen würde, wird abgelehnt, und der Hinweis nennt die Fläche; eine Fläche, die schon über der Grenze liegt, darf so bleiben
- **alle zurücksetzen**: Jeder Aktion wieder die Tasten der zugrunde liegenden Vorlage geben
- **Tastenschaltfläche**: Klicken, dann die neue Taste drücken
- **keine**: Ohne Taste lassen
- **zurücksetzen**: Wieder die Tasten der zugrunde liegenden Vorlage

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Einstellungen…](reference.md#command-edit-preferences) | `Ctrl+Comma` | Die Einstellungen öffnen oder schließen: Darstellung, Einheiten, Tasten und Sprache |

![Die Einstellungen](../images/de/tools/preferences.png)

![Der Reiter Navigation der Einstellungen](../images/de/tools/preferences-navigation.png)

![Der Reiter Bearbeiten der Einstellungen](../images/de/tools/preferences-editing.png)

![Der Reiter Tasten der Einstellungen](../images/de/tools/preferences-keys.png)

## Hilfe

Das Hilfefenster zeigt den vollen Text dessen, was unter dem Zeiger ist, oder seinen Inhalt: das Glossar, die Erklärungen der Meldungen und jeden Befehl.

### Befehle

| Befehl | Tasten | Wirkung |
|---|---|---|
| [Hilfe zu dem, was unter dem Zeiger ist (nur Tasten)](reference.md#command-help-show) | `F1` | Die Dokumentation dessen zeigen, was unter dem Zeiger ist |
| [Hilfe-Inhalt](reference.md#command-help-contents) | – | Den Inhalt der Hilfe zeigen: das Glossar und jeden Befehl |

![Das Hilfefenster](../images/de/tools/help-window.png)

![Die Erklärung einer Meldung](../images/de/tools/help-report-explanation.png)
