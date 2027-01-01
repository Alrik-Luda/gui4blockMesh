# Referenz

_Erzeugt für gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

Der volle Text jedes Fensters und Befehls, wie das Hilfefenster ihn zeigt, in der Reihenfolge der [Werkzeuge](tools.md).

## Dateien und Verlauf

<a id="welcome-window"></a>
### Startbildschirm

_Der Startbildschirm: ein neues Netz beginnen, eines öffnen, oder mit einer Vorlage anfangen_

Der Startbildschirm erscheint, solange kein Dictionary geöffnet ist. Beginnen Sie ein neues, leeres [blockMeshDict](glossary.md#glossary-blockmeshdict) oder eines aus einer [Vorlage](glossary.md#glossary-template), geschrieben, wo Sie wählen; öffnen Sie eine blockMeshDict-Datei; oder öffnen Sie einen Case-Ordner und lassen Sie seine Dictionarys finden. Darunter stehen die zuletzt geöffneten Dictionarys; klicken Sie auf eines, um es erneut zu öffnen, oder entfernen Sie es aus der Liste.

Ein aus einem Case geöffnetes Dictionary zeigt die [Geometrie](glossary.md#glossary-geometry) des Case, und der Export schreibt dorthin zurück. Netze aus `constant/polyMesh` zu lesen ist geplant.

<a id="file_dialog-window"></a>
### Dateidialog

_Eine Datei oder einen Ordner wählen_

Der Dateidialog wählt eine Datei oder einen Ordner: Geben Sie oben den Ordner ein oder ändern Sie ihn, oder gehen Sie mit der Schaltfläche für den übergeordneten Ordner hoch; klicken Sie auf einen Ordner in der Liste, um hineinzugehen, oder auf eine Datei, um ihren Namen zu übernehmen; beim Schreiben geben Sie unten den Dateinamen ein.

<a id="file_dialog-case_choice_window"></a>
### Welches Dictionary?

_Der Case hat mehr als ein blockMeshDict: das zu öffnende wählen_

Ein Case kann mehr als ein blockMeshDict enthalten: `system/blockMeshDict`, eines je [Netzregion](glossary.md#glossary-mesh_region) in `system/<region>/`, oder ein älteres in `constant/polyMesh/`. Dieses Fenster führt die im Case-Ordner gefundenen auf; wählen Sie das zu öffnende. gui4blockMesh arbeitet an einem Dictionary auf einmal.

<a id="export-window"></a>
### Exportieren

_Prüfen, was geschrieben wird, dann das blockMeshDict schreiben_

Der Exportdialog zeigt, was geschrieben wird, bevor es geschrieben wird: die Zieldatei, das Ergebnis der Prüfungen und was sonst geschieht. Öffnen Sie ihn mit [blockMeshDict exportieren…](#command-file-export) (`Ctrl+E`).

Haben die Prüfungen Fehler gefunden, wird blockMesh wahrscheinlich daran abbrechen; sie stehen in der Meldungsleiste, und die Datei kann trotzdem geschrieben werden. Eine ersetzte Datei wird als Sicherung daneben aufbewahrt. Kanten und Flächen, die zu keinem Block gehören, können als Kommentare behalten oder weggelassen werden. Die [Variablen](#variables-window) des Modells werden oben in das Dictionary geschrieben und dort verwendet, wo sie eine Koordinate oder eine Zellanzahl angeben; "Nur Zahlen schreiben" rechnet für diesen Export stattdessen jeden Ausdruck aus und schreibt keine Variablen; womit der Dialog beginnt, steht in den Einstellungen, Seite Allgemein. Was das Original mit `#include` oder `#eval` berechnet hat, wird als einfache Zahlen geschrieben; das Original bleibt in der Sicherung. Das Dictionary der [nicht-konformen Kopplungen](#couples-window) wird neben das blockMeshDict geschrieben, wenn es Kopplungen gibt.

"Andere Datei wählen" schreibt woandershin. Die [Schritte](#step_tree-window), mit denen das Netz entstand, [Beziehungen](glossary.md#glossary-relation) und Sperren werden als Kommentare in das Dictionary geschrieben, die blockMesh übergeht und gui4blockMesh wieder einliest.

<a id="recovery-window"></a>
### Nicht exportierte Arbeit wiederherstellen

_Nicht exportierte Arbeit an diesem Dictionary wurde automatisch gesichert: wiederherstellen oder verwerfen_

Solange ein Dictionary nicht exportierte Änderungen hat, sichert gui4blockMesh sie automatisch, alle paar Minuten wie in den [Einstellungen](#preferences-window) festgelegt, und noch einmal, wenn Sie das Dictionary schließen, ein anderes öffnen oder das Programm beenden. Dieser Dialog erscheint, wenn Sie ein Dictionary öffnen, auf das solche Arbeit wartet.

**Wiederherstellen** setzt die gesicherte Arbeit an die Stelle dessen, was aus der Datei gelesen wurde. Sie gilt als nicht exportiert, exportieren Sie sie also, um sie in die Datei zu schreiben. **Verwerfen** entfernt die Sicherung und behält, was die Datei enthält.

Wurde die Datei außerhalb von gui4blockMesh geändert, seit die Arbeit begann, sagt der Dialog es. Wiederherstellen bringt dann die Arbeit zurück, wie sie in gui4blockMesh war, und der nächste Export ersetzt die Datei, die als Sicherung aufbewahrt wird.

Die automatische Sicherung wird nach jedem Export entfernt, und wenn Sie ohne nicht exportierte Arbeit schließen.

<a id="history-window"></a>
### Verlauf

_Jeder aufbewahrte Schritt: einen anklicken, um zu ihm zurück- oder vorzugehen_

Das Verlaufsfenster führt jeden aufbewahrten Schritt auf, vom ältesten aufbewahrten Stand an, und markiert den Schritt, an dem Sie stehen. Klicken Sie auf einen Schritt, um in einem Zug zu ihm zurück- oder vorzugehen. Öffnen Sie es mit [Verlauf… (Rückgängig-Taste halten)](#command-edit-history), oder indem Sie die Taste von [Rückgängig](#command-edit-undo) (`Ctrl+Z`) oder [Wiederherstellen](#command-edit-redo) (`Ctrl+Shift+Z`) halten.

Änderungen am Netz und an der Auswahl teilen sich einen Verlauf. Eine Folge von Auswahländerungen ohne Bearbeitung dazwischen zählt als ein Schritt, sodass Rückgängig die Auswahl von vor der letzten Änderung zurückbringt und das nächste Rückgängig die von vor der Folge. Wie viele Schritte aufbewahrt werden, steht in den [Einstellungen](#preferences-window); die ältesten werden vergessen.

<a id="step_tree-window"></a>
### Schritte

_Die Schritte, mit denen das Netz entstand, und welcher auf welchem aufbaut_

Jeder Schritt hat eine Zeile, der älteste steht oben. Eine Linie führt von einem Schritt zu denen, die benutzen, was er erzeugt hat; ein Schritt, der nichts benutzt, beginnt einen eigenen Zweig. Lassen Sie den Mauszeiger auf einem Schritt ruhen, um zu sehen, was er tut, und klicken Sie ihn an, um ihn mit seinen Werten zu öffnen. Ein voller Punkt ist ein Schritt, der ausgeführt wird, ein leerer einer, der es nicht wird.

Ein Rechtsklick auf einen Schritt unterdrückt ihn: Er wird nicht ausgeführt, und auch die Schritte nicht, die ohne das von ihm Erzeugte nicht auskommen. Alle anderen bleiben: Wo ein Schritt mit mehreren Elementen dasselbe tut, genügt eines, das übrig ist. Was ein Werkzeug braucht, steht in dieser Hilfe bei ihm. Führen Sie ihn wieder aus, kommen auch sie von selbst zurück. Ausblenden nimmt das von einem Schritt Erzeugte nur aus der Ansicht; es bleibt im Netz, lässt sich aber nicht wählen.

*Baum* und *Liste* oben zeigen dieselben Schritte auf zwei Weisen: mit den Linien, oder untereinander mit dem, was jeder tut, neben seinem Namen.

Was in der Datei war, als Sie sie geöffnet haben, steht zuerst: ein Schritt für jeden Punkt, jeden Block, jede gebogene Kante, jedes Patch und jede Beziehung, nach Art zusammengeklappt, mit den Nummern des Dictionarys. Ein Klick auf eine Art klappt sie auf. Diese Schritte lassen sich wie Ihre eigenen ändern und unterdrücken: Unterdrücken Sie einen Block, um das Netz ohne ihn zu sehen, oder geben Sie für einen Punkt einen anderen Ort ein.

Verschieben, drehen oder skalieren Sie dieselben Elemente noch einmal, geht es im selben Schritt weiter, bis ein anderer Schritt sie benutzt: Ein Punkt, der viermal verschoben wird, bis er sitzt, ist ein Verschieben, und die Felder des Werkzeugs zeigen die Summe. Ein Klick auf einen solchen Schritt nimmt sein Werkzeug wieder auf. Auch ein Löschen ist ein Schritt; unterdrückt bringt es zurück, was es entfernt hat.

Muster, Rotieren, Unterteilen, Trennen, Blöcke verbinden und Punkte zusammenführen richten Sie in ihren eigenen Fenstern ein; einmal angewendet, stehen ihre Werte im Schritt. Zerteilt ein früherer Schritt, was ein späterer bekommen hat, wirkt der spätere auf alle Teile; verbindet er es oder führt er es zusammen, auf das, was daraus wurde.

Auch die Form einer Kante, [Zellen](glossary.md#glossary-cell_count) und Gradierungen sowie die Länge eines Blocks sind Schritte. Setzen Sie dasselbe am selben Element noch einmal, geht es im selben Schritt weiter. Eine Form geht mit, wenn ein früherer Schritt ihre Kante verschiebt, dreht oder streckt. Zerteilt ein früherer Schritt die Kante oder den Block, geht eine gerade oder projizierte Form auf alle Teile über; Kurven, Zellen, Gradierungen und Längen werden nicht ausgeführt, denn sie galten dem Ganzen.

Auch Patches, Regionen, Referenzen und Vorlagen sind Schritte. Eine Referenzebene oder Referenzachse folgt den Elementen, aus denen sie entstand, und was auf sie gefangen oder um sie gemustert wurde, folgt ihr. Ändern Sie den Namen eines Patches oder einer Referenz in ihrem Schritt, arbeiten die späteren Schritte mit dem neuen Namen weiter. Eine Vorlage kann andere Größen bekommen; was auf ihr steht, bleibt.

Auch Beziehungen, Sperren, Anker und nicht konforme Kopplungen sind Schritte. Eine Beziehung wirkt auf die Schritte nach ihr weiter: Unterdrücken Sie sie, bleiben diese, aber was ihr gefolgt ist, geht nicht mehr mit. Ihr Wert, ihre Rollen und die Weise, auf die sie gilt, lassen sich in ihrem Schritt ändern. Beendet eine Bearbeitung eine Beziehung, weil sie nicht mehr passt oder weil Sie Beziehungen im Weg brechen lassen, steht vor der Bearbeitung ein Schritt "Beziehung entfernen"; unterdrücken Sie beide, um sie zurückzuholen. Was gelöscht wird, nimmt seine Beziehungen ohne eigenen Schritt mit.

[Variablen](#variables-window) sind keine Schritte: Es gibt eine Tabelle für das ganze Netz. Ein neuer Wert führt alle Schritte noch einmal aus, und ein neuer Name geht in jeden Schritt, der die Variable benutzt. Eine Variable, die ein Schritt benutzt, auch ein unterdrückter, lässt sich nicht entfernen. Ein Schritt, der mit dem neuen Wert nicht möglich ist, wird nicht ausgeführt, bis ein anderer Wert passt.

Ein Export behält die Schritte als Kommentare im Dictionary, sodass sie beim Öffnen der Datei wieder da sind, auch unterdrückte. Wurde die Datei inzwischen außerhalb des Programms geändert, folgen ihr die Schritte, so weit sie können: Verschobene Punkte werden ein Schritt "Außerhalb geändert" am Ende, Hinzugefügtes wird zu Schritten, die es erzeugen, andere Zellen, Gradierungen, Kantenformen, Patches, Regionen, Beziehungen, Sperren und Kopplungen werden zu Schritten, die sie setzen, und Schritte, deren Elemente fehlen, werden unterdrückt.

<a id="step_tree-step"></a>
### Der Dialog eines Schritts

_Die Werte dieses Schritts; ein neuer führt ihn und die Schritte danach noch einmal aus_

Ein Wert gilt, sobald Sie sein Feld verlassen, jeder als eigener Schritt zum Rückgängigmachen; die Form einer Kante, eine Gradierung, eine Kopplung sowie Name, Typ und Gruppen eines Patches warten auf Anwenden. Als *gewählt* bezeichnete Punkte gehören zu einem früheren Schritt: Ändern Sie sie dort. Koordinaten und [Zellen](glossary.md#glossary-cell_count) nehmen [Variablen](#variables-window) und Ausdrücke an und folgen ihnen.

Ein Verschieben geht entlang jeder Achse *um* eine Strecke oder *auf* einen Ort; ein Punkt, der auf einen anderen gefangen wurde, geht *auf* ihn, wo auch immer der dann ist. Eine Drehung oder Skalierung wirkt um die Mitte der Auswahl, wo auch immer die dann ist, oder um den Drehpunkt, den Sie gesetzt haben; auf einen Punkt gesetzt, folgt er diesem.

<a id="command-file-new_dictionary"></a>
### Neues blockMeshDict…

_Ein leeres blockMeshDict beginnen und wählen, wohin es geschrieben wird_ \
Menü: Datei > Neues blockMeshDict… · Tasten: `Ctrl+N`

Beginnt ein neues, leeres [blockMeshDict](glossary.md#glossary-blockmeshdict). Wählen Sie zuerst, wohin es geschrieben wird; dann bauen Sie das Netz mit den Erstellen-Befehlen, oder fügen Sie eine [Vorlage](#templates-window) hinzu.

<a id="command-file-open_dictionary"></a>
### blockMeshDict öffnen…

_Eine blockMeshDict-Datei öffnen_ \
Menü: Datei > blockMeshDict öffnen… · Tasten: `Ctrl+O`

Öffnet eine blockMeshDict-Datei: aus `system/`, `system/<region>/`, `constant/polyMesh/`, oder eine Datei für `blockMesh -dict`. Beim Lesen gefundene Probleme stehen in der Meldungsleiste.

<a id="command-file-open_case"></a>
### Case-Ordner öffnen…

_Das blockMeshDict eines OpenFOAM-Case-Ordners öffnen_ \
Menü: Datei > Case-Ordner öffnen… · Tasten: `Ctrl+Shift+O`

Öffnet einen Case-Ordner und findet sein blockMeshDict. Gibt es mehr als eines, fragt das [Fenster zur Wahl im Case](#file_dialog-case_choice_window), welches geöffnet wird.

<a id="command-file-import_geometry"></a>
### Geometrie importieren…

_Eine STEP-, STL- oder OBJ-Datei lesen und zur Geometrie hinzufügen_ \
Menü: Datei > Geometrie importieren…

Fragt nach einer STEP-, STL- oder OBJ-Datei und öffnet [Geometrie importieren](#geometry-import_window); das fügt sie der [Geometrie](glossary.md#glossary-geometry) des Dictionarys hinzu, um Kanten darauf zu projizieren und darauf zu fangen.

<a id="command-file-export"></a>
### blockMeshDict exportieren…

_Das Netz prüfen und als blockMeshDict schreiben_ \
Menü: Datei > blockMeshDict exportieren… · Tasten: `Ctrl+E`

Prüft das Netz und öffnet den [Exportdialog](#export-window), der zeigt, was wohin geschrieben wird, bevor er das blockMeshDict schreibt.

<a id="command-file-close"></a>
### Dictionary schließen

_Das Dictionary schließen und zum Startbildschirm zurückkehren_ \
Menü: Datei > Dictionary schließen · Tasten: `Ctrl+W`

Schließt das geöffnete Dictionary und kehrt zum Startbildschirm zurück. Nicht exportierte Änderungen werden zuerst automatisch gesichert und beim erneuten Öffnen des Dictionarys im [Wiederherstellungsdialog](#recovery-window) wieder angeboten. Ein `*` im Fenstertitel zeigt, dass es solche Änderungen gibt.

<a id="command-file-quit"></a>
### Beenden

_gui4blockMesh schließen_ \
Menü: Datei > Beenden · Tasten: `Ctrl+Q`

Schließt gui4blockMesh. Wie bei [Dictionary schließen](#command-file-close) (`Ctrl+W`) werden nicht exportierte Änderungen zuerst automatisch gesichert und beim nächsten Öffnen des Dictionarys wieder angeboten.

<a id="command-edit-undo"></a>
### Rückgängig

_Die letzte Bearbeitung oder die letzte Auswahländerung zurücknehmen_ \
Menü: Bearbeiten > Rückgängig · Tasten: `Ctrl+Z`

Nimmt die letzte Bearbeitung oder die letzte Änderung der Auswahl zurück. Auswahländerungen ohne Bearbeitung dazwischen zählen als ein Schritt. Die Taste zu halten öffnet stattdessen das [Verlaufsfenster](#history-window). Bei einem großen Netz kann ein Rückgängig einen Moment dauern; ein Band zeigt dann den gerade bearbeiteten Schritt.

<a id="command-edit-redo"></a>
### Wiederherstellen

_Erneut ausführen, was zuletzt zurückgenommen wurde_ \
Menü: Bearbeiten > Wiederherstellen · Tasten: `Ctrl+Shift+Z`, `Ctrl+Y`

Führt den zuletzt zurückgenommenen Schritt erneut aus. Die Taste zu halten öffnet das [Verlaufsfenster](#history-window).

<a id="command-edit-history"></a>
### Verlauf… (Rückgängig-Taste halten)

_Jeden aufbewahrten Schritt zeigen, um zu einem davon zurück- oder vorzugehen_ \
Menü: Bearbeiten > Verlauf… (Rückgängig-Taste halten)

Öffnet das [Verlaufsfenster](#history-window), um in einem Zug zu einem aufbewahrten Schritt zurück- oder vorzugehen.

## Die Ansicht

<a id="viewport-window"></a>
### Ansicht

_Das Netz in 3D: darauf zeigen, zum Wählen klicken, zum Bewegen der Ansicht ziehen_

Die Ansicht zeigt das Netz in 3D. Zeigen Sie auf ein Element, um zu sehen, was es ist, klicken Sie, um es zu wählen, und ziehen Sie, um die Ansicht oder, mit eingeschaltetem Transformationswerkzeug, die Auswahl zu bewegen.

**Wählen.** Ein Klick wählt, was unter dem Zeiger ist, und ein Klick ins Leere lässt alles los. Halten Sie beim Klicken Shift, um ein Element hinzuzufügen oder wieder herauszunehmen. Ein Rechtsklick auf eine Kante öffnet ihr Menü: ihre Form, die Form an die passenden Kanten geben, den [Kanteneditor](#edit_edge-window), und Beziehungen und Sperren. Ein Rechtsklick auf eine Fläche öffnet die Befehle der Fläche (Fläche bearbeiten, Flächen extrudieren, Patch zuweisen) und darunter die Befehle des Blocks, zu dem sie gehört: Block bearbeiten, Region zuweisen, die gespiegelten, linearen und polaren Kopien, Sperren, Beziehungen und Löschen. Ein Blockbefehl wählt zuerst den Block. Mit dem Blockfilter (`4`) öffnet ein Rechtsklick auf einen Block nur die Blockbefehle. Ein Rechtsklick auf die Achsen in der Ecke der Ansicht wählt, welche Achse nach oben zeigt.

**Die Ansicht bewegen.** Mit der mitgelieferten Mausbelegung kreist Rechtsziehen um den Punkt unter dem Zeiger, Mittelziehen schwenkt, und das Mausrad zoomt zum Zeiger hin; halten Sie Shift, um Kreisen und Schwenken feiner zu machen und mit dem Mausrad entlang der Ansicht zu fliegen. Die linke Taste gehört dem aktiven Werkzeug. Belegungen wie die von Blender und ParaView lassen sich in den [Einstellungen](#preferences-window) wählen.

**Kameras.** [Hervorhebung einpassen, sonst alles](#command-view-fit) (`F`) passt die Auswahl ein, [Alles einpassen](#command-view-fit_all) (`Shift+F`) das ganze Netz, und [Startansicht](#command-view-home) (`H`) kehrt zur Startansicht zurück. Die Standardansichten wie [Vorne](#command-view-front) (`Alt+1`) und [Oben](#command-view-top) (`Alt+3`) sehen entlang der Achsen. [Viereransicht (der Bereich unter dem Zeiger allein)](#command-view-quad) (`Space`) zeigt oben, vorne, rechts und 3D nebeneinander, wie eine technische Zeichnung; jeder Bereich hat seine eigene Kamera, und die Seitenbereiche schwenken und zoomen nur.

**Was gezeichnet wird.** [Skelett (Punkte und Linien)](#command-display-skeleton) (`F5`) zeigt Punkte und Linien, [Oberfläche](#command-display-surface) (`F6`) die äußeren Flächen in ihren Patch-Farben, und [Röntgen](#command-display-xray) (`F7`) alles durchscheinend. [Zellunterteilungen](#command-display-divisions) (`F4`) zeichnet die Zellen, die blockMesh auf den Blockflächen erzeugen wird, mit ihrer Gradierung, als Raster. Der Ansichtswürfel oder die Ansichtskugel in der Ecke zeigt, in welche Richtung Sie sehen; klicken Sie darauf, um von einer Seite, Kante oder Ecke aus zu sehen.

Wo mehrere Elemente genau übereinander liegen, markiert ein kleiner Ring den [Stapel](glossary.md#glossary-stack); lassen Sie den Zeiger darauf ruhen, um eines zu wählen.

<a id="view_gizmos-pane_view"></a>
### Ansichten der Seitenbereiche

_Rechtsklick wählt, was dieser Bereich zeigt: eine Standardansicht, die Arbeitsebene oder eine Referenzebene_

In der Viereransicht (Leertaste) zeigt jeder Seitenbereich eine Ansicht, anfangs Oben, Vorne und Rechts. Ein Rechtsklick auf den Namen oben im Bereich wählt eine andere dafür: eine der sechs Standardansichten, die Arbeitsebene (solange eine gesetzt ist) oder eine beliebige Referenzebene, gerade von vorn gesehen, orthografisch, mit den Achsen der Ebene nach rechts und oben; Standard gibt dem Bereich seine erste Ansicht zurück. Der Bereich passt das Modell in seine neue Ansicht ein. Eine Ebenenansicht folgt ihrer Ebene, wenn diese sich verschiebt oder dreht; wird die Ebene gelöscht (oder die Arbeitsebene ausgeschaltet), kehrt der Bereich zu seiner Standardansicht zurück. Die Rückkehr zur Viereransicht dreht jeden Seitenbereich wieder auf seine eigene Ansicht.

<a id="legend-window"></a>
### Legende

_Wofür die Farben und Marken in der Ansicht stehen_

Die Legende führt die [Patches](glossary.md#glossary-patch) mit den Farben ihrer Flächen auf, und die [Regionen](glossary.md#glossary-cell_zone), wenn die Ansicht nach Region färbt. Patches in einer Gruppe stehen unter ihr.

Klicken Sie auf eine Zeile, um ihre Flächen oder Blöcke auszuwählen; halten Sie Shift, um sie hinzuzufügen oder wieder herauszunehmen. Ein Rechtsklick auf eine Patch-Zeile bearbeitet den Patch im [Patch-Editor](#patch_editor-window), legt ihn in eine Gruppe, beginnt eine neue Gruppe oder löscht ihn. Der [Standard-Patch](glossary.md#glossary-default_patch) lässt sich ebenso bearbeiten.

Die Legende ist der erste Abschnitt der [Seitenleiste](#side_panel-window); solange die Leiste verborgen ist, liegt sie über der Ansicht, auf der Informationsseite.

<a id="command-view-fit"></a>
### Hervorhebung einpassen, sonst alles

_Die Auswahl in die Ansicht einpassen; ohne Auswahl die hervorgehobenen Elemente oder alles_ \
Menü: Ansicht > Hervorhebung einpassen, sonst alles · Tasten: `F`

Passt die ausgewählten Elemente in die Ansicht ein; ohne Auswahl die hervorgehobenen; ohne Hervorhebung das ganze Netz.

<a id="command-view-fit_all"></a>
### Alles einpassen

_Das ganze Netz in die Ansicht einpassen_ \
Menü: Ansicht > Alles einpassen · Tasten: `Shift+F`

Passt das ganze Netz in die Ansicht ein, egal was ausgewählt oder hervorgehoben ist.

<a id="command-view-home"></a>
### Startansicht

_Zur Startansicht zurückkehren_ \
Menü: Ansicht > Startansicht · Tasten: `H`

Kehrt zur Startansicht zurück: Blick auf das Netz von oben über eine Ecke, Kreisen als Trackball, und das ganze Netz in die Ansicht eingepasst.

<a id="command-view-zoom_in"></a>
### Vergrößern

_Einen Schritt zur Mitte der Ansicht hin vergrößern_ \
Menü: Ansicht > Vergrößern · Tasten: `Plus`, `Equals`

Vergrößert einen Schritt zur Mitte der Ansicht hin. Das Mausrad zoomt stattdessen zum Zeiger hin.

<a id="command-view-zoom_out"></a>
### Verkleinern

_Einen Schritt verkleinern_ \
Menü: Ansicht > Verkleinern · Tasten: `Minus`

Verkleinert einen Schritt von der Mitte der Ansicht aus.

<a id="command-view-front"></a>
### Vorne

_Das Netz von vorne ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Vorne · Tasten: `Alt+1`

Sieht das Netz von vorne an. Mit Y oben heißt das entlang −Z sehen mit X nach rechts; mit Z oben entlang +Y. Die Hochachse wird in den [Einstellungen](#preferences-window) festgelegt.

<a id="command-view-back"></a>
### Hinten

_Das Netz von hinten ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Hinten · Tasten: `Alt+Shift+1`

Sieht das Netz von hinten an, das Gegenteil der Vorderansicht.

<a id="command-view-right"></a>
### Rechts

_Das Netz von rechts ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Rechts · Tasten: `Alt+2`

Sieht das Netz von der rechten Seite an.

<a id="command-view-left"></a>
### Links

_Das Netz von links ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Links · Tasten: `Alt+Shift+2`

Sieht das Netz von der linken Seite an, das Gegenteil der rechten Ansicht.

<a id="command-view-top"></a>
### Oben

_Das Netz von oben ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Oben · Tasten: `Alt+3`

Sieht von oben auf das Netz hinab, entlang der Hochachse.

<a id="command-view-bottom"></a>
### Unten

_Das Netz von unten ansehen_ \
Menü: Ansicht > Standard-Kamerawinkel > Unten · Tasten: `Alt+Shift+3`

Sieht von unten zum Netz hinauf, das Gegenteil der Draufsicht.

<a id="command-view-work_plane_view"></a>
### Arbeitsebene

_Gerade auf die Arbeitsebene sehen, orthografisch, mit ihren Achsen nach rechts und oben_ \
Menü: Ansicht > Standard-Kamerawinkel > Arbeitsebene

Dreht die Ansicht, um gerade auf die [Arbeitsebene](#command-view-work_plane_xy) zu sehen, von der Seite, auf der die Kamera ist, orthografisch, mit den eigenen Achsen der Ebene nach rechts und oben entlang des Bildschirms, und passt das Modell ein: eine eigene Standardansicht für eine Referenzebene in beliebigem Winkel (bei einer Weltebene ist es die passende Standardansicht). Braucht eine Arbeitsebene.

<a id="command-view-turn_clockwise"></a>
### 90° im Uhrzeigersinn drehen

_Die Ansicht um eine Vierteldrehung im Uhrzeigersinn um die Blickrichtung drehen_ \
Menü: Ansicht > Standard-Kamerawinkel > 90° im Uhrzeigersinn drehen

Dreht die Ansicht um eine Vierteldrehung im Uhrzeigersinn um die Blickrichtung, wie der Pfeil über dem Ansichtswürfel.

<a id="command-view-turn_counter_clockwise"></a>
### 90° gegen den Uhrzeigersinn drehen

_Die Ansicht um eine Vierteldrehung gegen den Uhrzeigersinn um die Blickrichtung drehen_ \
Menü: Ansicht > Standard-Kamerawinkel > 90° gegen den Uhrzeigersinn drehen

Dreht die Ansicht um eine Vierteldrehung gegen den Uhrzeigersinn um die Blickrichtung, wie der Pfeil über dem Ansichtswürfel.

<a id="command-view-quad"></a>
### Viereransicht (der Bereich unter dem Zeiger allein)

_Zwischen einer und vier Ansichten wechseln; in vier Ansichten die unter dem Zeiger allein zeigen_ \
Menü: Ansicht > Viereransicht (der Bereich unter dem Zeiger allein) · Tasten: `Space`

Wechselt zu vier Bereichen: oben, vorne und rechts, orthografisch und an den Achsen ausgerichtet, und die 3D-Ansicht. In den vier Bereichen zeigt es den Bereich unter dem Zeiger allein; erneut verwendet, kehrt es zu den vieren zurück. Tasten wirken auf den Bereich unter dem Zeiger.

<a id="command-view-orthographic"></a>
### Orthografisch

_Zwischen perspektivischer und orthografischer Projektion wechseln_ \
Menü: Ansicht > Orthografisch · Tasten: `O`

Wechselt zwischen perspektivischer Projektion, in der Fernes kleiner aussieht, und orthografischer, in der Größen und parallele Linien wahr bleiben, wie in einer technischen Zeichnung.

<a id="command-view-lock_rotation"></a>
### Drehung sperren

_Kreisen sperren oder erlauben; solange es gesperrt ist, schwenkt die Kreisgeste_ \
Menü: Ansicht > Drehung sperren · Tasten: `Alt+L`

Sperrt das Kreisen, oder erlaubt es wieder. Solange das Kreisen gesperrt ist, schwenkt die Kreisgeste stattdessen, was eine 2D-Ansicht vor dem Umkippen bewahrt.

<a id="command-view-next_orbit_mode"></a>
### Nächster Orbitmodus

_Zum nächsten Orbitmodus wechseln: Trackball, oder Drehteller mit X, Y oder Z oben_ \
Menü: Ansicht > Nächster Orbitmodus (nur Tasten) · Tasten: `Alt+Shift+L`

Wechselt, wie das Kreisen die Ansicht dreht: Trackball, der frei dreht, dann Drehteller mit X, Y oder Z aufrecht gehalten.

<a id="command-display-skeleton"></a>
### Skelett (Punkte und Linien)

_Das Netz nur als Punkte und Linien zeichnen_ \
Menü: Ansicht > Skelett (Punkte und Linien) · Tasten: `F5`

Zeichnet das Netz nur als Punkte und Linien, ohne Flächen. Alles ist zu sehen und zu wählen.

<a id="command-display-surface"></a>
### Oberfläche

_Die äußeren Flächen des Netzes als feste Oberflächen zeichnen_ \
Menü: Ansicht > Oberfläche · Tasten: `F6`

Zeichnet die äußeren Flächen des Netzes als feste Oberflächen in den Farben ihrer Patches oder Regionen. Linien und Punkte hinter den Flächen sind verborgen.

<a id="command-display-xray"></a>
### Röntgen

_Die Flächen durchscheinend zeichnen, sodass Blöcke im Inneren zu sehen und zu wählen sind_ \
Menü: Ansicht > Röntgen · Tasten: `F7`

Zeichnet die Flächen durchscheinend, sodass Blöcke im Inneren des Netzes zu sehen und zu wählen sind, und jede Linie und jeder Punkt wird gezeichnet. [Innere Flächen im Röntgenmodus](#command-display-internal_faces) (`F8`) fügt die Flächen zwischen Blöcken hinzu.

<a id="command-display-internal_faces"></a>
### Innere Flächen im Röntgenmodus

_Die Flächen zwischen Blöcken im Röntgenmodus zeigen oder verbergen_ \
Menü: Ansicht > Innere Flächen im Röntgenmodus · Tasten: `F8`

Zeigt oder verbirgt die Flächen zwischen Blöcken im Röntgenmodus. In den anderen Modi sind sie verborgen.

<a id="command-display-divisions"></a>
### Zellunterteilungen

_Die Zellunterteilungen auf den Blockflächen zeigen oder verbergen_ \
Menü: Ansicht > Zellunterteilungen · Tasten: `F4`

Zeigt oder verbirgt die Zellunterteilungen: auf jeder Blockfläche das Raster der Zellen, die blockMesh erzeugen wird, aus den [Zellanzahlen](glossary.md#glossary-cell_count) und der [Gradierung](glossary.md#glossary-grading) des Blocks. Die Punkte entlang jeder Kante werden so gesetzt, wie blockMesh sie setzt. Die Zellen im Inneren eines Blocks werden nicht gezeichnet, und auf einer Fläche mit mehr als einer Million Zellen nur jede zweite, dritte oder weitere Linie.

<a id="command-display-origin"></a>
### Ursprung

_Die Marke am Weltursprung zeigen oder verbergen_ \
Menü: Ansicht > Ursprung

Zeigt oder verbirgt einen kleinen Ring am Weltursprung, (0 0 0), zur Orientierung in der Ansicht. Er wird unter dem Modell gezeichnet, sodass das Modell ihn verdeckt.

<a id="command-display-world_axes"></a>
### Weltachsen

_Die blassen Weltachsen durch den Ursprung zeigen oder verbergen_ \
Menü: Ansicht > Weltachsen

Zeigt oder verbirgt drei blasse Linien durch den Weltursprung entlang X (rot), Y (grün) und Z (blau), zur Orientierung in der Ansicht. Sie werden unter dem Modell gezeichnet und reichen bis an die Ränder der Ansicht.

<a id="command-view-work_plane_off"></a>
### Aus

_Keine Arbeitsebene: Neue Geometrie kommt auf die Ihnen zugewandte Ebene, an den Weltachsen ausgerichtet_ \
Menü: Ansicht > Arbeitsebene > Aus

Schaltet die Arbeitsebene aus. Neue Punkte, Kanten und Flächen kommen auf die Ihnen zugewandte Ebene durch den Fokus der Kamera (oder an die gewählten Elemente), an den Weltachsen ausgerichtet, die der Rechten und dem Oben des Bildschirms am nächsten liegen, wie ohne Arbeitsebene.

<a id="command-view-work_plane_xy"></a>
### XY-Ebene

_Neue Geometrie auf die XY-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen_ \
Menü: Ansicht > Arbeitsebene > XY-Ebene

Macht die XY-Ebene durch den Ursprung zur Arbeitsebene. Ihr Raster wird in der Ansicht gezeichnet, und ohne Auswahl kommen neue Punkte, Kanten und Flächen unter dem Zeiger darauf, auf das Raster gefangen; neue Quadrate und Quader richten sich an ihren Achsen aus. Mit einer Auswahl kommt neue Geometrie wie immer dorthin. Der Rasterabstand folgt dem Zoom; jede fünfte Linie ist stärker und die eigenen Achsen der Ebene sind am stärksten.

<a id="command-view-work_plane_yz"></a>
### YZ-Ebene

_Neue Geometrie auf die YZ-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen_ \
Menü: Ansicht > Arbeitsebene > YZ-Ebene

Macht die YZ-Ebene durch den Ursprung zur Arbeitsebene, wie [XY-Ebene](#command-view-work_plane_xy) es für XY tut.

<a id="command-view-work_plane_zx"></a>
### ZX-Ebene

_Neue Geometrie auf die ZX-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen_ \
Menü: Ansicht > Arbeitsebene > ZX-Ebene

Macht die ZX-Ebene durch den Ursprung zur Arbeitsebene, wie [XY-Ebene](#command-view-work_plane_xy) es für XY tut.

<a id="command-view-work_plane_picked"></a>
### Gewählte Referenzebene

_Neue Geometrie auf die gewählte Referenzebene zeichnen, auf ihr Raster gefangen; zuerst eine Ebene wählen_ \
Menü: Ansicht > Arbeitsebene > Gewählte Referenzebene

Macht die gewählte [Referenzebene](#references-window) zur Arbeitsebene, in beliebigem Winkel: Ihr Raster wird darauf gezeichnet, gezählt vom Punkt der Ebene, und neue Geometrie kommt darauf, auf dieses Raster gefangen und an den Achsen der Ebene ausgerichtet. Die Ebene zu verschieben oder zu drehen nimmt die Arbeitsebene mit; die Ebene zu löschen schaltet die Arbeitsebene aus.

<a id="command-display-colour_by_region"></a>
### Nach Region färben

_Die äußeren Flächen nach Region statt nach Patch färben, oder zurück_ \
Menü: Ansicht > Nach Region färben · Tasten: `F3`

Färbt die äußeren Flächen nach der [Region](glossary.md#glossary-cell_zone) ihres Blocks statt nach ihrem Patch, und die Legende führt die Regionen auf. Erneut verwendet, kehrt es zu den Patch-Farben zurück.

<a id="command-window-fullscreen"></a>
### Vollbild

_Vollbild ein- oder ausschalten_ \
Menü: Ansicht > Vollbild · Tasten: `F11`

Schaltet das Vollbild ein oder aus.

<a id="command-window-view_cube"></a>
### Ansichtswürfel

_Den Ansichtswürfel zeigen oder verbergen_ \
Menü: Ansicht > Ansichtswürfel (nur Tasten)

Zeigt oder verbirgt den Ansichtswürfel in der Ecke der 3D-Ansicht. Klicken Sie auf eine Fläche, Kante oder Ecke, um von dort zu sehen, ziehen Sie ihn, um zu kreisen, und drehen Sie die Ansicht mit seinen Pfeilen um eine Vierteldrehung.

<a id="command-window-axes"></a>
### 3D-Ansicht: Achsen

_Die Achsen als Orientierungsmarke der 3D-Ansicht zeigen_ \
Menü: Ansicht > 3D-Ansicht: Achsen (nur Tasten)

Zeigt kleine X-, Y- und Z-Achsen in der Ecke der 3D-Ansicht, die sich mit der Kamera drehen, als ihre Orientierungsmarke.

<a id="command-window-view_ball"></a>
### 3D-Ansicht: Ansichtskugel

_Die Ansichtskugel als Orientierungsmarke der 3D-Ansicht zeigen_ \
Menü: Ansicht > 3D-Ansicht: Ansichtskugel (nur Tasten)

Zeigt die Ansichtskugel in der Ecke der 3D-Ansicht als ihre Orientierungsmarke: eine Scheibe mit den sechs Achsrichtungen. Klicken Sie auf eine, um von dieser Achse aus zu sehen, erneut, um von der Gegenseite zu sehen; ziehen Sie die Scheibe, um zu kreisen.

<a id="command-window-controls_on_right"></a>
### Bedienelemente rechts

_Die Seiten der Ansicht für Bedienelemente und Informationen tauschen_ \
Menü: Ansicht > Bedienelemente rechts (nur Tasten)

Tauscht die zwei Seiten der Ansicht: die Bedienelemente (Ansichtswürfel, Gizmos) und die Informationen: die [Seitenleiste](#side_panel-window) oder, solange sie verborgen ist, die Legende und den Werkzeugdialog.

<a id="command-window-transitions"></a>
### Animierte Ansichtswechsel

_Kamerabewegungen animieren, oder direkt zur neuen Ansicht springen_ \
Menü: Ansicht > Animierte Ansichtswechsel (nur Tasten)

Schaltet zwischen animierten Kamerabewegungen und dem direkten Sprung zur neuen Ansicht um.

<a id="command-window-side_views_fixed"></a>
### Allein gezeigte Seitenansichten bleiben fest

_Eine allein gezeigte Seitenansicht fest halten, oder beim Drehen zur 3D-Ansicht wechseln_ \
Menü: Ansicht > Allein gezeigte Seitenansichten bleiben fest (nur Tasten)

Bestimmt, was das Kreisen mit einer allein gezeigten Seitenansicht (oben, vorne, rechts) tut: sie fest halten, sodass die Kreisgeste schwenkt, oder an die 3D-Ansicht übergeben.

## Auswählen

<a id="command-selection-filter_auto"></a>
### Auto

_Wählen, was dem Zeiger am nächsten liegt: Punkt, Kante, Fläche oder Block_ \
Menü: Ansicht > Auswahlmodus > Auto · Tasten: `0`

Setzt den Auswahlfilter auf Auto: Ein Klick findet einen Punkt, sonst eine Kante, sonst eine Fläche unter dem Zeiger, und die gefundene Art wird die aktive Art. Blöcke werden nur mit [Blöcke](#command-selection-filter_blocks) (`4`) gefunden. Shift mit einem Klick findet nur die aktive Art, sodass ein Shift-Klick, der einen Punkt verfehlt und eine Kante trifft, nichts tut.

<a id="command-selection-filter_points"></a>
### Punkte

_Nur Punkte wählen_ \
Menü: Ansicht > Auswahlmodus > Punkte · Tasten: `1`

Setzt den Auswahlfilter auf Punkte: Zeigen und Klicken finden nur [Punkte](glossary.md#glossary-point), und die anderen Elemente werden abgeblendet. Den Filter zu ändern ändert weder, was ausgewählt, noch was mitgewählt ist.

<a id="command-selection-filter_lines"></a>
### Linien

_Nur Kanten wählen_ \
Menü: Ansicht > Auswahlmodus > Linien · Tasten: `2`

Setzt den Auswahlfilter auf Kanten: Zeigen und Klicken finden nur [Kanten](glossary.md#glossary-edge), und die anderen Elemente werden abgeblendet.

<a id="command-selection-filter_faces"></a>
### Flächen

_Nur Flächen wählen_ \
Menü: Ansicht > Auswahlmodus > Flächen · Tasten: `3`

Setzt den Auswahlfilter auf Flächen: Zeigen und Klicken finden nur [Flächen](glossary.md#glossary-face), und die anderen Elemente werden abgeblendet.

<a id="command-selection-filter_blocks"></a>
### Blöcke

_Nur Blöcke wählen_ \
Menü: Ansicht > Auswahlmodus > Blöcke · Tasten: `4`

Setzt den Auswahlfilter auf Blöcke: Zeigen und Klicken finden nur [Blöcke](glossary.md#glossary-block), und die anderen Elemente werden abgeblendet. Auto findet nie Blöcke, also ist dieser Filter der Weg, sie zu wählen.

<a id="command-tool-box"></a>
### Rahmen

_Mit einem Rahmen auswählen, oder zum Auswahlwerkzeug zurückkehren_ \
Menü: Werkzeuge > Auswählen > Rahmen · Tasten: `B`

Startet das Rahmenwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ziehen Sie einen Rahmen in der Ansicht: Die Elemente der aktuellen Art darin werden die Auswahl. Halten Sie beim Ziehen Shift, um sie stattdessen umzuschalten. In Oberfläche zählt nur, was Sie sehen: Punkte, Kanten und Flächen brauchen alle ihre Punkte in Sicht. Ein Block zählt, wenn alle seine Ecken im Rahmen liegen und eine davon in Sicht ist, da seine hinteren Ecken immer hinter seinen eigenen Flächen liegen. Im Röntgenmodus zählt alles darin.

<a id="command-tool-box_toggle"></a>
### Rahmen, umschaltend

_Die Auswahl dessen umschalten, was ein Rahmen umschließt, oder zum Auswahlwerkzeug zurückkehren_ \
Menü: Werkzeuge > Auswählen > Rahmen, umschaltend · Tasten: `Shift+B`

Startet das Rahmenwerkzeug im umschaltenden Modus, oder kehrt zum Auswahlwerkzeug zurück. Jedes Element im Rahmen kippt: Ausgewählte werden herausgenommen, die anderen hinzugefügt. Das deckt Hinzufügen und Herausnehmen ab.

<a id="command-tool-lasso"></a>
### Lasso-Auswahl (später)

_Mit einem Lasso auswählen (noch nicht verfügbar)_ \
Menü: Werkzeuge > Auswählen > Lasso-Auswahl (später)

Die Lasso-Auswahl ist geplant, aber noch nicht verfügbar.

<a id="command-tool-select"></a>
### Werkzeug verlassen

_Zum Auswahlwerkzeug zurückkehren; in einem Werkzeugdialog nur den Dialog verlassen; beim Ziehen nur das Ziehen abbrechen_ \
Menü: Werkzeuge > Werkzeug verlassen (nur Tasten) · Tasten: `Escape`

Kehrt zum Auswahlwerkzeug zurück, in dem ein Klick wählt, was unter dem Zeiger ist. Es tut weniger, wenn es etwas Kleineres zu verlassen gibt: Im [Werkzeugdialog](#tool_dialog-window) verlässt es nur den Dialog, beim Ziehen nimmt es nur das Ziehen zurück, und mit einer ausstehenden Änderung im Abschnitt Element verwirft es nur diese Änderung.

<a id="command-selection-all"></a>
### Alles auswählen

_Jedes Element der aktuellen Art wählen_ \
Menü: Werkzeuge > Auswählen > Alles auswählen · Tasten: `A`

Wählt jedes Element der aktuellen Art: jeden Punkt, jede Kante, Fläche oder jeden Block, wie der Filter oder die aktive Art sagt. Was sonst gewählt war, bleibt gewählt. Bei Punkten folgen die Kanten, Flächen und Blöcke als [mitgewählte](glossary.md#glossary-implied_element) Elemente, und eine Transformation verschiebt das ganze Netz.

<a id="command-selection-none"></a>
### Nichts auswählen

_Nichts auswählen_ \
Menü: Werkzeuge > Auswählen > Nichts auswählen · Tasten: `Shift+A`

Leert die Auswahl.

<a id="command-selection-invert"></a>
### Auswahl umkehren

_Die nicht ausgewählten Elemente der aktuellen Art wählen und den Rest loslassen_ \
Menü: Werkzeuge > Auswählen > Auswahl umkehren · Tasten: `I`

Wählt die Elemente der aktuellen Art, die weder gewählt noch mitgewählt sind, und lässt alles andere los, sodass nichts die alte Auswahl wieder mitwählt.

<a id="command-selection-make_explicit"></a>
### Mitgewählte ausdrücklich wählen

_Die mitgewählten Elemente der aktuellen Art zu gewählten machen_ \
Menü: Werkzeuge > Auswählen > Mitgewählte ausdrücklich wählen · Tasten: `Shift+I`

Macht die [mitgewählten](glossary.md#glossary-implied_element) Elemente der aktuellen Art zu gewählten. Werkzeuge, die mit einer Art arbeiten, etwa Patch zuweisen oder Extrudieren, verwenden nur gewählte Elemente; so übergibt man ihnen Flächen oder Blöcke, die durch ihre Punkte mitgewählt waren.

## Verschieben, Drehen, Skalieren

<a id="tool_dialog-window"></a>
### Werkzeugdialog

_Die genaue Verschiebung, Drehung oder Skalierung des Transformationswerkzeugs eingeben_

Der Werkzeugdialog nimmt eingegebene Werte für die Transformationswerkzeuge: im Abschnitt Werkzeug der [Seitenleiste](#side_panel-window), oder unter der Legende über der Ansicht, solange die Leiste verborgen ist. Gehen Sie mit [Werkzeugdialog](#command-transform-dialog) (`Tab`) hinein.

Er zeigt die Summe des Schritts, mit dem das Werkzeug weitermacht, nicht die nächste Bewegung. **Verschieben:** entlang x, y und z in den Einheiten des Dictionarys, jeweils als Versatz oder als der Ort, an den es geht. **Drehen:** ein Winkel in Grad um eine Achse durch den Bezugspunkt; ein positiver Winkel dreht gegen den Uhrzeigersinn, wenn man die Achse hinabsieht. **Skalieren:** ein Faktor für x, y und z. Während der Bezugspunkt bearbeitet wird, setzen die Felder ihn, um einen Versatz (Δ) oder an eine absolute Position, und In den Ursprung verschieben setzt ihn auf (0, 0, 0).

Die Felder kommen nacheinander, und mit Tab in ein Feld zu gehen wählt seinen Wert aus, sodass Sie den neuen direkt darüber tippen können; ein Feld abzuschließen wendet es an. [Werkzeug verlassen](#command-tool-select) (`Escape`) verlässt ein Feld, ohne es anzuwenden. Die Felder nehmen auch [Variablen und Ausdrücke](#variables-window). Beim Ziehen zeigen die Felder, was das Ziehen tut. Halten Sie beim Ziehen Ctrl, um beim Verschieben auf Punkte, das Raster oder Geometrieoberflächen zu fangen, beim Drehen auf Schritte von 15° und beim Skalieren auf Schritte von 0.1.

<a id="command-transform-move"></a>
### Verschieben

_Die Auswahl verschieben, oder zum Auswahlwerkzeug zurückkehren_ \
Menü: Werkzeuge > Transformieren > Verschieben · Tasten: `M`

Startet das Verschiebewerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ziehen Sie irgendwo in der Ansicht, um die ausgewählten [Punkte](glossary.md#glossary-point) in der Ebene durch den Bezugspunkt zu verschieben, die der Ansicht zugewandt ist, oder ziehen Sie einen Griff des Gizmos, um entlang seiner Achse oder Ebene zu verschieben; das Werkzeug verschiebt Punkte nie in die Tiefe, wo Sie es nicht sehen. Halten Sie Ctrl, um auf Punkte, das Raster oder Geometrieoberflächen zu fangen. Geben Sie genaue Werte im [Werkzeugdialog](#tool_dialog-window) ein.

Loslassen macht die Verschiebung zu einem einzelnen Schritt zum Rückgängigmachen; [Werkzeug verlassen](#command-tool-select) (`Escape`) während des Ziehens nimmt sie zurück. Jede Bearbeitung erhält die [Beziehungen](glossary.md#glossary-relation) und [Sperren](glossary.md#glossary-lock), und auf Geometrie projizierte Punkte bleiben, wo sie sind.

**Braucht:** Eine Auswahl. Punkte, die auf Geometrie projiziert sind, bleiben, wo sie sind. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. Liegt sein Drehpunkt auf einem Punkt, braucht er diesen.

<a id="command-transform-rotate"></a>
### Drehen

_Die Auswahl drehen, oder zum Auswahlwerkzeug zurückkehren_ \
Menü: Werkzeuge > Transformieren > Drehen · Tasten: `R`

Startet das Drehwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ein Ziehen dreht die Auswahl um den Bezugspunkt um den Winkel, um den sich der Zeiger um ihn dreht, wie in Blender; ein Griff des Gizmos oder eine Achssperre dreht sie um eine Achse. Halten Sie Ctrl für Schritte von 15°. Geben Sie genaue Winkel im [Werkzeugdialog](#tool_dialog-window) ein.

**Braucht:** Wie [Verschieben](#command-transform-move) (`M`).

<a id="command-transform-scale"></a>
### Skalieren

_Die Auswahl skalieren, oder zum Auswahlwerkzeug zurückkehren_ \
Menü: Werkzeuge > Transformieren > Skalieren · Tasten: `S`

Startet das Skalierwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ein Ziehen skaliert die Auswahl um den Bezugspunkt um so viel, wie sich der Abstand des Zeigers von ihm ändert; ein Griff des Gizmos oder eine Achssperre skaliert nur entlang einer Achse. Halten Sie Ctrl für Schritte von 0.1. Geben Sie genaue Faktoren im [Werkzeugdialog](#tool_dialog-window) ein.

**Braucht:** Wie [Verschieben](#command-transform-move) (`M`). Referenzebenen und Referenzachsen allein haben keine Größe zum Skalieren.

<a id="command-transform-lock_x"></a>
### Auf X-Achse sperren

_Die Transformation auf die X-Achse sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf X-Achse sperren · Tasten: `X`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die X-Achse: verschieben entlang X, drehen um X, skalieren entlang X. Erneut verwendet, gibt es die Transformation frei. Die anderen Achs- und Ebenensperren wirken ebenso.

<a id="command-transform-lock_y"></a>
### Auf Y-Achse sperren

_Die Transformation auf die Y-Achse sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf Y-Achse sperren · Tasten: `Y`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die Y-Achse: verschieben entlang Y, drehen um Y, skalieren entlang Y. Erneut verwendet, gibt es die Transformation frei.

<a id="command-transform-lock_z"></a>
### Auf Z-Achse sperren

_Die Transformation auf die Z-Achse sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf Z-Achse sperren · Tasten: `Z`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die Z-Achse: verschieben entlang Z, drehen um Z, skalieren entlang Z. Erneut verwendet, gibt es die Transformation frei.

<a id="command-transform-lock_yz"></a>
### Auf YZ-Ebene sperren

_Die Transformation auf die YZ-Ebene sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf YZ-Ebene sperren · Tasten: `Shift+X`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die YZ-Ebene und lässt X unberührt. Erneut verwendet, gibt es die Transformation frei.

<a id="command-transform-lock_xz"></a>
### Auf XZ-Ebene sperren

_Die Transformation auf die XZ-Ebene sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf XZ-Ebene sperren · Tasten: `Shift+Y`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die XZ-Ebene und lässt Y unberührt. Erneut verwendet, gibt es die Transformation frei.

<a id="command-transform-lock_xy"></a>
### Auf XY-Ebene sperren

_Die Transformation auf die XY-Ebene sperren, oder freigeben_ \
Menü: Werkzeuge > Transformieren > Auf XY-Ebene sperren · Tasten: `Shift+Z`

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die XY-Ebene und lässt Z unberührt. Erneut verwendet, gibt es die Transformation frei.

<a id="command-transform-local_coordinates"></a>
### Lokale Koordinaten

_Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante verschieben, drehen und skalieren (L)_ \
Menü: Werkzeuge > Transformieren > Lokale Koordinaten · Tasten: `L`

Schaltet die Transformationswerkzeuge zwischen Weltkoordinaten und einem lokalen System um, das die Auswahl vorgibt: bei einer Fläche die Hochachse (Y, oder Z bei Z oben) entlang ihrer Normalen und x entlang ihrer ersten Seite, mit dem Bezugspunkt in der Mitte der Fläche; bei einer Referenzebene die Hochachse entlang ihrer Normalen; bei einer Kante oder Referenzachse die Hochachse entlang dieser. Das Gizmo zeigt die lokalen Achsen, die Achs- und Ebenensperren (X, Y, Z und Shift damit) und das Fangen auf das Raster entlang einer Sperre wirken entlang ihnen, und die Δ-Verschiebungen, Winkel und Skalierungsfaktoren des Werkzeugdialogs sind lokal; absolute Positionen bleiben Weltpositionen. Punkte allein geben kein System vor, also bleiben die Werkzeuge für sie in Weltkoordinaten. Die Wahl bleibt, wenn die Werkzeuge verlassen werden.

<a id="command-transform-edit_pivot"></a>
### Bezugspunkt

_Den Bezugspunkt statt der Auswahl verschieben, oder zurück_ \
Menü: Werkzeuge > Transformieren > Bezugspunkt · Tasten: `P`

Schaltet zwischen dem Verschieben der Auswahl und dem Verschieben des Bezugspunkts um. Der Bezugspunkt ist, worum Drehen und Skalieren drehen und wachsen: die Mitte der Auswahl, außer Sie haben ihn verschoben. Während der Bezugspunkt bearbeitet wird, verschiebt jedes Transformationswerkzeug ihn statt der Auswahl. Ein verschobener Bezugspunkt bleibt, bis sich die Auswahl ändert oder die Transformationswerkzeuge verlassen werden.

<a id="command-transform-dialog"></a>
### Werkzeugdialog

_In den Dialog des Werkzeugs an sein erstes Feld gehen, oder hinaus_ \
Menü: Werkzeuge > Transformieren > Werkzeugdialog · Tasten: `Tab`

Geht in den [Werkzeugdialog](#tool_dialog-window) des Transformationswerkzeugs an sein erstes Feld, oder wieder hinaus, um eine genaue Verschiebung, einen Winkel oder einen Faktor einzugeben.

## Erstellen

<a id="extrude-window"></a>
### Extrudieren

_Die Tiefe der gerade extrudierten Blöcke und ihre Zellen entlang dieser_

Nach [Extrudieren](#command-create-extrude) (`E`) zeigt der Dialog des Schritts die Tiefe der neuen [Blöcke](glossary.md#glossary-block) und ihre [Zellen](glossary.md#glossary-cell_count) entlang der Extrusion. Er öffnet sich wieder mit einem Klick auf den Schritt im [Schrittbaum](#step_tree-window). Ein Wert gilt, sobald Sie sein Feld verlassen, als Änderung des Schritts: Eine neue Tiefe verschiebt die äußeren Flächen entlang der Extrusion, eine neue Anzahl geht durch jeden Block, der diese Richtung teilt, und alle späteren Schritte folgen. Die neuen äußeren Flächen sind gewählt, sodass ein Transformationswerkzeug sie ebenfalls verschieben kann.

<a id="revolve-window"></a>
### Rotieren

_Die gewählten Punkte, Kanten und Flächen um eine Achse überstreichen, in gleichen Segmenten_

Netz > Form > Rotieren ([Rotieren](#command-create-revolve) (`Shift+E`)) öffnet den Dialog Rotieren für die gewählten Punkte, Kanten und Flächen. Eine Fläche überstreicht einen Ring von Blöcken, eine Kante ein Band von Flächen, ein Punkt eine Kette von Bögen, einer je Segment, alle um denselben Winkel gedreht. Blöcke werden nicht rotiert: Wählen Sie ihre Flächen. Eine Kante, die eine Seite einer gewählten Fläche ist, oder ein Punkt, der eine Ecke einer gewählten Kante oder Fläche ist, wird mit ihr überstrichen.

Die Achszeilen sind die des Polarmodus von Muster: X, Y, Z, eine eingegebene Richtung, oder "wählen" und dann in der Ansicht auf eine gerade Kante, einen Bogen (die Achse seines Kreises) oder eine Referenzachse klicken. Die Achse läuft durch einen eingegebenen Punkt, den Bezugspunkt, oder einen Punkt, den Sie in der Ansicht an ihrem runden Griff ziehen (ihre eckige Spitze dreht sie). Wählen Sie eine Kante unter den anderen Elementen, läuft die Achse entlang dieser Kante, und sie wird nicht überstrichen.

Mit eingeschalteter Voller Umdrehung geht das Überstreichen ganz herum und schließt sich an den gewählten Elementen. Aus erscheinen zwei verbundene Felder: der Winkel zwischen Segmenten und der Winkel zwischen Original und letztem Segment (der erste mal die Segmente; ändern Sie einen, folgt der andere), positiv rechtshändig um die Achse drehend. Kein Segment darf sich um 179° oder mehr drehen, also braucht eine volle Umdrehung mindestens drei Segmente. Jeder Block bekommt die Zellen je Segment entlang der Drehung und quer dazu die Zellen der Blöcke, mit denen er Kanten teilt.

Eine Ecke auf der Achse bleibt, wo sie ist: Eine Flächenkante auf der Achse ergibt Keilblöcke (die gedrehten Blöcke treffen sich in dieser Kante, wie bei einem achsensymmetrischen Fall), ein Kantenende auf der Achse ergibt Dreiecke, und ein Punkt auf der Achse überstreicht nichts. Die Kanten, die die Ecken überstreichen, sind Bögen, und eine gekrümmte gewählte Kante oder Flächenseite wird auf jedes Segment gedreht. Der Patch der gewählten Fläche geht an die Endfläche einer Teildrehung. Die Ansicht zeigt bis Anwenden, wo alles enden würde; Anwenden überstreicht als ein Rückgängig-Schritt und wählt die Enden einer Teildrehung, oder alles, was eine volle Umdrehung erzeugt hat.

<a id="references-window"></a>
### Referenzgeometrie

_Aus dem Gewählten eine Referenzebene oder -achse machen; sie helfen, das Netz zu platzieren und zu halten_

Netz > Referenzgeometrie öffnet diesen Dialog. Eine Referenzebene oder -achse wird nicht vernetzt: Sie ist eine Hilfe zum Zeichnen darauf, zum Fangen und zum Festhalten von Punkten. Wählen Sie zuerst, woraus sie entsteht (Punkte, Kanten, Flächen, andere Referenzebenen und -achsen), dann Ebene oder Achse. Der Dialog führt die Wege auf, die die Auswahl zulässt, den wahrscheinlichsten zuerst, wie SolidWorks sie anbietet:

- Ebenen: versetzt zu einer Ebene oder ebenen Fläche um einen Abstand; parallel dazu durch einen Punkt; in einem Winkel um eine Linie (eine Kante oder Achse), aus einer Ebene gedreht; durch drei Punkte; durch eine Linie und einen Punkt; die Mittelebene zwischen zwei Ebenen (halbwegs zwischen parallelen, sonst ihren Winkel halbierend); senkrecht zu einer Linie in einem Punkt; oder eine Weltebene (YZ, ZX, XY) durch den ersten gewählten Punkt oder den Ursprung. - Achsen: entlang einer geraden Kante oder Achse; durch zwei Punkte; wo sich zwei Ebenen schneiden; senkrecht zu einer Ebene durch einen Punkt; die Achse des Kreises eines Bogens; oder eine Weltachse durch den ersten gewählten Punkt oder den Ursprung.

Umkehren dreht die Normale der Ebene oder die Achse um. Die Ansicht zeigt die Ebene oder Achse vor Erstellen, das sie als einen Rückgängig-Schritt unter ihrem Namen hinzufügt und wählt. Ebenen werden als durchscheinende Quadrate gezeichnet und Achsen als Strichpunktlinien, passend zum Modell bemessen und benannt; klicken Sie auf den Rahmen oder die Linie, um sie zu wählen (das Netz unter dem Zeiger geht vor). Verschieben und Drehen nehmen gewählte Referenzen mit dem Rest der Auswahl mit; Skalieren lässt sie. Löschen entfernt sie. Sie werden im blockMeshDict als Kommentare behalten, die blockMesh übergeht, und im Inventar aufgeführt.

<a id="command-create-vertex"></a>
### Punkt

_Einen Punkt am Platzierungspunkt erstellen_ \
Menü: Netz > Erstellen > Punkt · Tasten: `Alt+V`

Erstellt einen [Punkt](glossary.md#glossary-point) am Platzierungspunkt: der Mitte der Auswahl, sonst unter dem Zeiger auf der Ebene, die der Ansicht zugewandt ist, sonst dem Punkt, auf den die Kamera sieht. Der neue Punkt wird ausgewählt, sodass ein Transformationswerkzeug ihn sofort verschieben kann.

**Braucht:** Ein offenes Dictionary; gewählt sein muss nichts.

<a id="command-create-edge"></a>
### Kante

_Eine Kante erstellen: aus zwei neuen Punkten, von einem Punkt aus, oder zwischen zweien_ \
Menü: Netz > Erstellen > Kante · Tasten: `Alt+E`

Erstellt eine [Kante](glossary.md#glossary-edge). Zwischen zwei ausgewählten Punkten verbindet sie diese; von einem ausgewählten Punkt läuft sie zu einem neuen Punkt unter dem Zeiger; ohne Auswahl erzeugt sie zwei neue Punkte um den Platzierungspunkt, entlang der Achse, die der Waagerechten des Bildschirms am nächsten liegt. Neue Kanten haben eine bequeme Länge auf dem Bildschirm, gerundet auf 1, 2 oder 5 mal eine Zehnerpotenz. Die neue Kante wird ausgewählt.

**Braucht:** Bis zu zwei gewählte Punkte, die noch keine Kante verbindet; ein fehlendes Ende ist ein neuer Punkt. Der Schritt braucht alle seine gewählten Punkte.

<a id="command-create-face"></a>
### Fläche

_Eine Fläche erstellen: aus nichts, aus drei oder vier Punkten, oder aus Kanten_ \
Menü: Netz > Erstellen > Fläche · Tasten: `Alt+F`

Erstellt eine [Fläche](glossary.md#glossary-face) mit drei oder vier Ecken. Gewählte Punkte werden um ihre Mitte geordnet. Gewählte Kanten werden als Schleife gelesen: Eine geschlossene Schleife aus drei oder vier ist diese Fläche, eine offene Kette aus zwei oder drei wird durch eine weitere Kante geschlossen, zwei getrennte Kanten werden zu einem Viereck verbunden, und eine einzelne Kante wird eine Seite eines neuen Quadrats, auf der Seite des Zeigers. Ohne Auswahl entsteht ein Quadrat in der Achsenebene, die dem Bildschirm am nächsten liegt.

**Braucht:** Drei oder vier Ecken, die nicht auf einer Linie liegen, aus gewählten Punkten oder Kanten, und noch keine Fläche dort. Der Schritt braucht alles, was für ihn gewählt war.

<a id="command-create-block"></a>
### Block

_Einen Block erstellen: aus nichts, aus acht Punkten, aus zwei Flächen oder aus einer geschlossenen Hülle_ \
Menü: Netz > Erstellen > Block · Tasten: `Alt+B`

Erstellt einen [Block](glossary.md#glossary-block): aus acht ausgewählten Punkten; aus zwei gewählten Flächen den Block zwischen ihnen; aus einer geschlossenen Hülle gewählter Flächen den Block, den sie begrenzen; oder, ohne Auswahl, einen Quader am Platzierungspunkt. Zwei Flächen mit gemeinsamer Kante, oder zwei Dreiecke, ergeben einen Keil: einen Block mit einer zusammengefallenen Kante. Die Ecken werden rechtshändig geordnet.

Der neue Block übernimmt die Zellanzahlen und die Gradierung der Blöcke, mit denen er Kanten teilt, und sonst 10 gleichmäßige Zellen. Er wird ausgewählt, und der [Blockeditor](#edit_block-window) öffnet sich für ihn.

**Braucht:** Acht Punkte, zwei Flächen oder eine geschlossene Hülle aus Flächen, die einen richtigen Block oder Keil ergeben, und noch keinen Block dort. Der Schritt braucht alles, was für ihn gewählt war.

<a id="command-create-extrude"></a>
### Extrudieren

_Aus jeder gewählten Fläche einen Block wachsen lassen, entlang ihrer Normalen_ \
Menü: Netz > Form > Extrudieren · Tasten: `E`

Lässt aus jeder gewählten [Fläche](glossary.md#glossary-face) einen neuen [Block](glossary.md#glossary-block) wachsen, entlang ihrer Normalen: weg von ihrem Block, oder zu Ihnen hin bei einer Fläche ohne Block. Flächen mit gemeinsamer Kante ergeben Blöcke mit gemeinsamer Seite. Die gewählte Fläche wird eine innere Fläche, und die neue äußere Fläche übernimmt ihren [Patch](glossary.md#glossary-patch). Flächen zwischen zwei Blöcken werden mit einem Hinweis ausgelassen.

Die neuen Blöcke übernehmen die Zellanzahlen der Blöcke darunter, und 10 Zellen quer dazu. Ihre äußeren Flächen werden ausgewählt, sodass ein Transformationswerkzeug sie sofort verschieben kann, und der [Dialog Extrudieren](#extrude-window) öffnet sich mit ihrer Tiefe und ihren Zellen entlang dieser.

**Braucht:** Gewählte Flächen mit drei oder vier Ecken, die nicht zwischen zwei Blöcken liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-create-revolve"></a>
### Rotieren

_Um eine Achse die gewählten Punkte zu Bögen, Kanten zu Flächen und Flächen zu Ringen von Blöcken überstreichen; eine Kante auf der Achse ergibt Keile_ \
Menü: Netz > Form > Rotieren · Tasten: `Shift+E`

Öffnet den [Dialog Rotieren](#revolve-window) für die gewählten Punkte, Kanten und [Flächen](glossary.md#glossary-face): Um eine Achse überstreichen Punkte Bögen, Kanten Flächen und Flächen Ringe von [Blöcken](glossary.md#glossary-block), in gleiche Segmente entlang der Drehung geteilt. Wählen Sie eine Kante darunter, um um sie zu drehen.

**Braucht:** Gewählte Punkte, Kanten oder äußere oder lose Flächen, die gedreht etwas ergeben: Eine Fläche darf nicht quer über der Achse liegen, eine Kante oder ein Punkt nicht auf ihr. Jedes Segment dreht um weniger als 180°. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenzachse, um die er dreht.

<a id="command-mesh-reference_geometry"></a>
### Referenzgeometrie…

_Aus dem Gewählten eine Referenzebene oder -achse machen: versetzt, im Winkel, durch Punkte und mehr_ \
Menü: Netz > Referenzgeometrie…

Öffnet den [Dialog Referenzgeometrie](#references-window): eine Ebene oder Achse aus den gewählten Punkten, Kanten, Flächen und Referenzgeometrien, so wie SolidWorks sie macht.

**Braucht:** Gewählte Punkte, Kanten, Flächen oder Referenzen, die auf dem gewählten Weg eine Ebene oder Achse ergeben, und einen freien Namen. Der Schritt braucht sie alle, und die Ebene oder Achse folgt ihnen.

<a id="command-mesh-snap_to_plane"></a>
### Auf Ebene fangen

_Die gewählten Punkte gerade auf die gewählte Referenzebene oder die Arbeitsebene verschieben_ \
Menü: Netz > Auf Ebene fangen

Verschiebt jeden gewählten Punkt (auch die Ecken gewählter Kanten, Flächen und Blöcke) gerade auf die gewählte [Referenzebene](#references-window), oder, ohne Wahl, auf die Arbeitsebene: jeden an seine nächste Stelle darauf, die Kurven daran folgen, als ein Rückgängig-Schritt. Punkte, die schon auf der Ebene liegen, bleiben. [Auf Ebene sperren](#command-mesh-lock_to_plane) hält sie außerdem dort.

**Braucht:** Gewählte Punkte und eine gewählte Referenzebene oder eine Arbeitsebene. Der Schritt geht mit den übrigen Punkten weiter, braucht aber die Referenzebene.

<a id="command-mesh-lock_to_plane"></a>
### Auf Ebene sperren

_Die gewählten Punkte auf die Referenzebene fangen und darauf halten, auch wenn sie sich bewegt_ \
Menü: Netz > Auf Ebene sperren

Tut, was [Auf Ebene fangen](#command-mesh-snap_to_plane) tut, und fügt die Beziehung Auf einer Ebene hinzu: Die [Beziehungen](#relations-window) halten die Punkte bei späteren Bearbeitungen auf dieser Referenzebene, und die Ebene zu verschieben oder zu drehen nimmt sie mit. Es braucht eine Referenzebene (gewählt, oder die Arbeitsebene); die Weltebenen sind keine Referenz. Die Beziehung steht mit den anderen in der Liste und wird entfernt, wenn die Ebene gelöscht wird.

**Braucht:** Gewählte Punkte und eine Referenzebene. Der Schritt geht mit den übrigen Punkten weiter, braucht aber die Ebene.

<a id="command-create-join_automatically"></a>
### Flächen und Blöcke automatisch schließen

_Flächen und Blöcke von selbst schließen: Eine Kante, die eine Schleife schließt, ergibt eine Fläche, eine Fläche, die eine Hülle schließt, einen Block_ \
Menü: Bearbeiten > Flächen und Blöcke automatisch schließen (nur Tasten)

Schaltet das Schließen ein oder aus. Solange es an ist, ergibt eine Kante, die eine Schleife aus drei oder vier Kanten schließt, deren [Fläche](glossary.md#glossary-face), und eine Fläche, die eine Hülle schließt, den [Block](glossary.md#glossary-block) darin, als Teil desselben Schritts. Es ist standardmäßig aus.

<a id="command-edit-delete"></a>
### Löschen

_Die gewählten Elemente löschen, und was ohne sie nicht bestehen kann_ \
Menü: Netz > Löschen · Tasten: `Delete`, `Backspace`

Löscht die gewählten Elemente und alles, was ohne sie nicht bestehen kann: Ein Punkt nimmt seine Kanten, die Flächen durch ihn und die Blöcke auf ihm mit; eine Kante die Flächen und Blöcke, die sie begrenzt; eine Fläche die Blöcke auf ihr. Ein gewählter Block nimmt auch seine Flächen, Kanten und Ecken mit, die nichts anderes verwendet, sodass ein Nachbar behält, was er teilt. Gelöschte Flächen verlassen ihre Patches. Es ist ein einzelner Schritt zum Rückgängigmachen.

**Braucht:** Eine Auswahl. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

## Elemente bearbeiten

<a id="edit_block-window"></a>
### Blockeditor

_Zellanzahlen und Gradierung des gewählten Blocks, im Abschnitt Element_

Der Blockeditor im Abschnitt Element der [Seitenleiste](#side_panel-window) legt fest, wie ein gewählter [Block](glossary.md#glossary-block) in Zellen geteilt wird: die [Zellanzahl](glossary.md#glossary-cell_count) und die [Gradierung](glossary.md#glossary-grading) in jeder seiner drei [Richtungen](glossary.md#glossary-block_direction), x1, x2 und x3. Er erscheint, sobald ein Block gewählt ist; [Block bearbeiten…](#command-create-edit_block) und [Element bearbeiten…](#command-mesh-edit_element) (`F2`) wählen den ausgewählten Block und bringen den Abschnitt in Sicht. Der gewählte Block zeigt, in welche Richtung seine Richtungen laufen. Seine [Region](glossary.md#glossary-cell_zone) wird über dem Editor im Abschnitt Element gesetzt und gilt sofort.

Jede Richtung ist eine Zeile. Mit **ein Verhältnis** gradiert ein einziges [Expansionsverhältnis](glossary.md#glossary-expansion_ratio) die ganze Richtung. Mit **Segmente** wird die Richtung in [Segmente](glossary.md#glossary-grading_segment) geteilt, jedes mit seinem Anteil an der Länge, seinem Anteil an den Zellen und seinem eigenen Verhältnis. Unter jeder Zeile zeigt der Editor, was blockMesh daraus machen wird: wie lang die Richtung ist, die erste und letzte Zellgröße und die Zellen jedes Segments.

Um zu einer Wand hin zu verfeinern, wählen Sie Segmente, geben Sie die erste Zellgröße nach "verfeinern mit erster Zelle" ein, und klicken Sie Anfang, Ende oder beide. Der Editor legt Segmente an, die an den gewählten Enden mit dieser Größe beginnen und glatt in einen Kern gleichmäßiger Zellen wachsen. Anfang ist das Ende am Punkt 0 des Blocks. Unterscheiden sich benachbarte Zellen in der Größe mehr, als die Prüfungen erlauben, sagt die Zeile, wie steil der steilste Sprung ist.

Zellanzahlen und Gradierungen gehören zu Kanten, und jeder Block, der eine Kante teilt, muss ihr zustimmen. Eine Änderung geht daher auf alle Blöcke über, die entlang dieser Richtung verbunden sind; der Editor sagt, wie viele folgen. Sind zwei Richtungen dieses Blocks über seine Nachbarn verbunden, brauchen sie dieselbe Anzahl und Gradierung, und der Editor sagt Ihnen, wenn nicht.

**Kantengradierung** zeigt die vier Kanten jeder Richtung einzeln, für einen Block, dessen Kanten verschieden gradiert sind ([edgeGrading](glossary.md#glossary-simple_edge_grading)). Eine Richtung, deren Kanten sich unterscheiden, zeigt "Kante für Kante" und bleibt so, bis Sie ihr wieder ein Verhältnis oder Segmente geben.

Während Sie bearbeiten, ändert sich nichts am Netz: Die Ansicht zeigt die Änderung in der Vorschau, und Anwenden und Abbrechen erscheinen darunter. Anwenden macht alles zu einem einzelnen Schritt zum Rückgängigmachen. Abbrechen, [Werkzeug verlassen](#command-tool-select) (`Escape`) oder die Wahl eines anderen Elements lässt das Netz, wie es war. Direkt nach [Extrudieren](#command-create-extrude) (`E`) zeigt der Editor auch die Tiefe der Extrusion, solange die neuen Flächen gewählt bleiben. Eine neue Tiefe wirkt, sobald Sie das Feld verlassen, als eigener Schritt.

<a id="edit_face-window"></a>
### Flächeneditor

_Patch, Zellanzahlen und Gradierung der gewählten Fläche, im Abschnitt Element_

Der Flächeneditor im Abschnitt Element der [Seitenleiste](#side_panel-window) zeigt die gewählte [Fläche](glossary.md#glossary-face), sobald eine Fläche gewählt ist; [Fläche bearbeiten…](#command-mesh-edit_face) und [Element bearbeiten…](#command-mesh-edit_element) (`F2`) wählen die ausgewählte Fläche und bringen den Abschnitt in Sicht.

Auf dem Rand ist die erste Zeile der [Patch](glossary.md#glossary-patch), zu dem die Fläche gehört; einen anderen zu wählen wirkt wie [Patch](#command-mesh-assign_patch) (`P`) für diese eine Fläche. Eine Fläche zwischen zwei Blöcken liegt im Netz und hat keinen Patch.

Darunter folgen die [Zellanzahlen](glossary.md#glossary-cell_count) und die [Gradierung](glossary.md#glossary-grading) der zwei [Richtungen](glossary.md#glossary-block_direction) ihres Blocks, die in der Fläche liegen, als Zeilen wie im Blockeditor. Sie gehören zum Block: Eine Änderung hier ändert den Block und geht auf die Blöcke über, die Kanten mit ihm teilen, wie im Blockeditor. Eine Fläche, die zu keinem Block gehört, hat nur die Patch-Zeile.

Änderungen warten, in der Ansicht in der Vorschau, bis Anwenden, das alles zu einem einzigen Schritt zum Rückgängigmachen macht; Abbrechen, [Werkzeug verlassen](#command-tool-select) (`Escape`) oder die Wahl eines anderen Elements verwirft sie.

<a id="edit_edge-window"></a>
### Kanteneditor

_Form und Gradierung der gewählten Kante, im Abschnitt Element_

Der Kanteneditor im Abschnitt Element der [Seitenleiste](#side_panel-window) zeigt die gewählte [Kante](glossary.md#glossary-edge), sobald eine Kante gewählt ist: ihre Form und, wenn sie zu einem Block gehört, ihre [Gradierung](glossary.md#glossary-grading). [Kante bearbeiten…](#command-mesh-edit_edge) und [Element bearbeiten…](#command-mesh-edit_element) (`F2`) wählen die ausgewählte Kante und bringen den Abschnitt in Sicht.

**Form:** gerade, Bogen, Spline, Polylinie, B-Spline, oder auf [Geometrie](glossary.md#glossary-geometry) projiziert. Ein Bogen wird durch einen Punkt auf ihm oder durch seinen Winkel und seine Achse angegeben; Sie können auch seinen Radius eingeben oder ihn auf die andere Seite umkehren. Splines, Polylinien und B-Splines werden durch Punkte entlang ihnen angegeben: hinzufügen, entfernen oder gleichmäßig verteilen. Hat die Kante passende Kanten in ihrer Blockrichtung, bietet ein Kontrollkästchen an, ihnen dieselbe Form zu geben.

**Gradierung:** dieselbe Zeile wie eine Richtung im Blockeditor, mit einem Verhältnis oder Segmenten und den Vorlagen, die zu einer Wand hin verfeinern. Der Pfeil auf der Kante zeigt, in welche Richtung die Gradierung läuft, und Umkehren dreht sie um. Die Zellanzahl wird nur gezeigt: Sie gehört zur [Blockrichtung](glossary.md#glossary-block_direction), ändern Sie sie also im Blockeditor.

Änderungen warten bis Anwenden, das mit Abbrechen erscheint, sobald sich etwas geändert hat. Anwenden setzt die Form auf die Kante und die Gradierung in jeden Block, der sie verwendet, umgekehrt, wo ein Block die Kante andersherum durchläuft, als einzelnen Schritt zum Rückgängigmachen. Ein Block, dessen vier Kanten in einer Richtung sich dann unterscheiden, wird mit [edgeGrading](glossary.md#glossary-simple_edge_grading) geschrieben.

Eine Kante, die zu keinem Block gehört, hat eine Form, aber keine Gradierung.

<a id="command-mesh-edit_element"></a>
### Element bearbeiten…

_Das Ausgewählte im Abschnitt Element zeigen: einen Block, sonst eine Fläche, sonst eine Kante_ \
Menü: Netz > Element bearbeiten… · Tasten: `F2`

Wählt das Ausgewählte und bringt den Abschnitt Element der [Seitenleiste](#side_panel-window) in Sicht, mit dem passenden Editor: dem [Blockeditor](#edit_block-window), wenn ein Block ausgewählt ist, sonst dem [Flächeneditor](#edit_face-window) für eine Fläche, sonst dem [Kanteneditor](#edit_edge-window) für eine Kante.

<a id="command-create-edit_block"></a>
### Block bearbeiten…

_Den ausgewählten Block im Abschnitt Element zeigen: Zellanzahlen, Gradierung, Region_ \
Menü: Netz > Block bearbeiten…

Wählt den ausgewählten [Block](glossary.md#glossary-block) und bringt den Abschnitt Element der [Seitenleiste](#side_panel-window) in Sicht (und schaltet die Leiste ein, wenn sie aus ist), mit dem [Blockeditor](#edit_block-window) für seine [Zellanzahlen](glossary.md#glossary-cell_count), [Gradierung](glossary.md#glossary-grading) und [Region](glossary.md#glossary-cell_zone). Es braucht genau einen Block, gewählt oder durch seine ausgewählten Ecken [mitgewählt](glossary.md#glossary-implied_element).

[Element bearbeiten…](#command-mesh-edit_element) (`F2`) tut dasselbe für das, was ausgewählt ist.

**Braucht:** Einen Block. Der Schritt braucht den ganzen Block: Zerteilt ihn ein früherer Schritt, werden seine Zellen und Gradierungen nicht gesetzt.

<a id="command-mesh-edit_face"></a>
### Fläche bearbeiten…

_Die ausgewählte Fläche im Abschnitt Element zeigen: Patch, Zellanzahlen und Gradierung_ \
Menü: Netz > Fläche bearbeiten…

Wählt die ausgewählte [Fläche](glossary.md#glossary-face) und bringt den Abschnitt Element in Sicht, mit dem [Flächeneditor](#edit_face-window): ihrem [Patch](glossary.md#glossary-patch) und den Zellanzahlen und der Gradierung der zwei Blockrichtungen, die in ihr liegen.

**Braucht:** Eine Fläche. Zerteilt sie ein früherer Schritt, bekommen alle Teile das Patch; ihre Zellen und Gradierungen brauchen den ganzen Block.

<a id="command-mesh-edit_edge"></a>
### Kante bearbeiten…

_Die ausgewählte Kante im Abschnitt Element zeigen: ihre Form und Gradierung_ \
Menü: Netz > Kante bearbeiten…

Wählt die ausgewählte [Kante](glossary.md#glossary-edge) und bringt den Abschnitt Element in Sicht, mit dem [Kanteneditor](#edit_edge-window): ihrer Form und ihrer [Gradierung](glossary.md#glossary-grading).

**Braucht:** Eine Kante. Zerteilt sie ein früherer Schritt, bekommen alle Teile eine gerade oder projizierte Form; eine Kurve oder eine Gradierung braucht die ganze Kante.

## Kantenformen

<a id="edge_shape-project_window"></a>
### Kanten projizieren

_Die Geometrie wählen, auf die die gewählten Kanten projiziert werden_

Das Fenster Kanten projizieren wählt die [Geometrie](glossary.md#glossary-geometry), der die gewählten Kanten folgen. Öffnen Sie es mit [Auf Geometrie projizieren…](#command-mesh-edge_project).

**Auf Oberflächen** (`project`) legt jede Kante auf eine Oberfläche. Mit einer zweiten gewählten Oberfläche ("und") folgt die Kante der Linie, wo sich die beiden treffen.

**Auf eine Kurve** (`projectCurve`) tut dasselbe, aber wenn eine Oberfläche ein extrudierter Kreis ist, etwa ein entlang einer Kurve gebogenes Rohr, setzt blockMesh die Punkte der Kante nach ihrer Lage entlang dieser Kurve. Das hält sie gleichmäßig verteilt, wo eine einfache Projektion sie zusammendrängen könnte.

blockMesh projiziert die Kanten, wenn es das Netz baut. In der Ansicht wird eine projizierte Kante entlang der Oberfläche gezeichnet, solange ihre Geometrie angezeigt wird, und sonst gerade und gestrichelt. Das Dictionary braucht dafür Geometrie; ohne sie sagt es das Fenster.

<a id="command-mesh-edge_straight"></a>
### Gerade

_Die gewählten Kanten wieder gerade machen_ \
Menü: Netz > Kantenform > Gerade

Macht die gewählten Kanten wieder zu geraden Linien zwischen ihren zwei Punkten. Gerade ist das, wovon blockMesh ausgeht, also fehlt eine gerade Kante in der Liste `edges`.

**Braucht:** Gewählte Kanten. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-mesh-edge_arc"></a>
### Bogen

_Die gewählten Kanten zu Bögen machen_ \
Menü: Netz > Kantenform > Bogen

Macht jede gewählte [Kante](glossary.md#glossary-edge) zu einem `arc`: einem Teil eines Kreises durch ihre zwei Punkte. Ein neuer Bogen wölbt sich von den Blöcken weg. Setzen Sie seinen Radius, geben Sie ihn durch Winkel und Achse an, oder kehren Sie ihn im [Kanteneditor](#edit_edge-window) auf die andere Seite um. Um ihn in der Ansicht umzuformen, verschieben Sie die Raute darauf mit [Verschieben](#command-transform-move) (`M`): mit eingeschaltetem Werkzeug die Raute ziehen, oder sie wählen und die Verschiebung eingeben. Im Auswahlwerkzeug schiebt ein Ziehen die Raute entlang des Bogens und lässt den Kreis, wie er ist.

**Braucht:** Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen.

<a id="command-mesh-edge_spline"></a>
### Spline

_Die gewählten Kanten zu Splines durch Punkte entlang ihnen machen_ \
Menü: Netz > Kantenform > Spline

Macht jede gewählte Kante zu einem `spline`: einer glatten Kurve, die durch jeden ihrer Punkte geht. Um ihn zu biegen, verschieben Sie die Rauten auf der gewählten Kante mit [Verschieben](#command-transform-move) (`M`); im Auswahlwerkzeug schiebt ein Ziehen eine Raute stattdessen entlang der Kurve. Punkte lassen sich auch im [Kanteneditor](#edit_edge-window) hinzufügen, entfernen und verteilen.

blockMesh schreibt ihn als Catmull-Rom-Spline.

**Braucht:** Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen.

<a id="command-mesh-edge_polyline"></a>
### Polylinie

_Die gewählten Kanten zu Polylinien durch Punkte entlang ihnen machen_ \
Menü: Netz > Kantenform > Polylinie

Macht jede gewählte Kante zu einer `polyLine`: geraden Stücken von Punkt zu Punkt. Die Zellen folgen den Stücken, also hat eine Polylinie Ecken, wo ein Spline glatt wäre. Bearbeiten Sie ihre Punkte wie die eines Splines.

**Braucht:** Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen.

<a id="command-mesh-edge_bspline"></a>
### B-Spline

_Die gewählten Kanten zu B-Splines nahe Punkten entlang ihnen machen_ \
Menü: Netz > Kantenform > B-Spline

Macht jede gewählte Kante zu einem `BSpline`: einer glatten Kurve, die an den Punkten der Kante beginnt und endet, aber nur nahe an den Punkten dazwischen vorbeigeht, die wie Griffe an ihr ziehen. Bei denselben Punkten ist er glatter als ein Spline und weiter von ihnen entfernt. Bearbeiten Sie seine Punkte wie die eines Splines.

**Braucht:** Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus, denn die Kurve galt der ganzen.

<a id="command-mesh-edge_project"></a>
### Auf Geometrie projizieren…

_Die gewählten Kanten auf Geometrie projizieren, in einem Fenster gewählt_ \
Menü: Netz > Kantenform > Auf Geometrie projizieren…

Öffnet das [Fenster Kanten projizieren](#edge_shape-project_window), um die gewählten Kanten der [Geometrie](glossary.md#glossary-geometry) folgen zu lassen: einer Oberfläche, der Linie, wo sich zwei Oberflächen treffen, oder einer Kurve.

**Braucht:** Gewählte Kanten und eine oder zwei Geometrien. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-mesh-edge_copy_shape"></a>
### Auf die passenden Kanten übertragen

_Die Form der gewählten Kante an die passenden Kanten geben_ \
Menü: Netz > Kantenform > Auf die passenden Kanten übertragen

Gibt die Form der gewählten Kante an die passenden Kanten: die anderen Kanten derselben [Blockrichtung](glossary.md#glossary-block_direction), in jedem Block, der die Kante verwendet. Die Form wird über die Blockseiten getragen, die die Kanten teilen, behält ihre Lage zur Linie zwischen den Enden und wird auf die Länge jeder Kante skaliert. Ein durch eine gekrümmte Kante gebogener Block ist dann entlang aller vier gleich gebogen.

**Braucht:** Eine gewählte Kante eines Blocks. Der Schritt braucht die ganze Kante.

## Beziehungen, Sperren und Anker

<a id="relations-window"></a>
### Beziehungen und Sperren

_Die Beziehungen zwischen Punkten und Kanten, und was an Ort und Stelle gesperrt ist_

Das Fenster Beziehungen und Sperren hält die Form des Netzes beim Bearbeiten, wie die Bedingungen einer CAD-Skizze. Öffnen Sie es mit [Beziehungen und Sperren…](#command-mesh-relations).

**Hinzufügen.** Wählen Sie Punkte, Kanten oder Flächen, dann klicken Sie eine Schaltfläche unter "Für die Auswahl hinzufügen". Die Schaltflächen sind danach sortiert, worauf sie wirken (Punkte, Kanten, Bögen, Flächen), und jede ist ausgegraut, bis die Auswahl zu ihr passt; lassen Sie den Zeiger darauf ruhen, um ihren vollen Namen und ihren Bedarf zu sehen. Eine Zeile wie "Symmetrie: XY XZ YZ Kante" ist eine Art von Beziehung, mit einer Schaltfläche für alles, worauf sie sich beziehen kann. Jede Beziehung zeigt das Abzeichen, das sie in der Ansicht an ihre Kanten setzt: vor einer Zeile, deren Schaltflächen ein Abzeichen teilen, in der Schaltfläche, wo jede ihr eigenes hat, und vor jeder Beziehung in der Liste. Das erste gewählte Element ist die [Referenz](glossary.md#glossary-relation), die bleibt; die anderen folgen ihr. Eine feste Länge oder ein fester Radius beginnt beim eigenen Wert der Kante und kann in der Liste geändert werden. Hinzufügen wird abgelehnt, wenn es den schon vorhandenen Beziehungen widerspricht. Das Rechtsklickmenü einer Kante bietet dieselben Schaltflächen.

**Bemaßungen.** Bemaßungen treiben die Geometrie: Der Wert wird gehalten, und ein neuer Wert bewegt das Modell dorthin. "Bemaßung: im Raum" hält zwei Punkte in einem Abstand; "Bemaßung: X, Y, Z" hält den zweiten Punkt so weit entlang der Achse vom ersten (mit Vorzeichen: −20 mm setzt ihn auf die andere Seite). "Winkel" hält zwei Kanten in einem Winkel, in Grad: an der Ecke, die sie teilen, von der Ecke entlang jeder Kante gelesen, sonst zwischen ihren Richtungen. Jede beginnt bei dem, was das Modell misst, und wird in der Liste oder in der Ansicht gesetzt, wo jede mit ihrem Wert gezeichnet ist (eine gestrichelte Linie zwischen den Punkten, ein Bogen an der Ecke): Doppelklicken Sie den Wert, geben Sie den neuen ein und bestätigen Sie ihn; ein Klick anderswo lässt ihn, wie er war. Der erste Punkt oder die erste Kante bleibt, das andere folgt.

**In einer Ebene, oder parallel dazu.** "Parallel zur Ebene" hält die zwei Enden einer Kante auf gleicher Höhe, sodass die Kante parallel zur Ebene liegt; die Punkte eines Bogens oder Splines bleiben frei. "In Ebene" legt bei Bögen und Splines die ganze Kurve flach: ihre Enden und alle ihre Punkte.

**Flächen.** Wählen Sie zwei Flächen mit gemeinsamer Kante; die erste bleibt. "Tangential: Fläche" lässt die zweite glatt aus der ersten weiterlaufen: An jedem Ende der gemeinsamen Kante wird die Seitenkante der zweiten Fläche tangential zu der der ersten gemacht. "Kollinear: Fläche" tut dasselbe für gerade Seitenkanten, die auf der Linie der Seitenkanten der ersten Fläche weiterlaufen. Jede fügt zwei Kantenbeziehungen hinzu, die die Liste zeigt und die Sie einzeln entfernen können. Die zwei Seitenkanten der zweiten Fläche müssen gleichartig sein (beide gerade oder beide gekrümmt); sonst verwenden Sie die Kantenbeziehungen. blockMesh füllt eine Fläche aus ihren Kanten, also sind die Flächen genau an den Ecken der gemeinsamen Kante tangential und dazwischen nahezu.

**Verhältnisse und Flächeninhalte.** "Länge: Verhältnis" hält die Länge der zweiten Kante als Vielfaches der ersten (gerade Kanten und Bögen; Bögen nach ihrer Länge entlang der Kurve), und mit mehr Kanten folgt jede der ersten. "Flächeninhalt: Fest" hält den Flächeninhalt einer Fläche, "Flächeninhalt: Gleich" gibt den anderen Flächen den Flächeninhalt der ersten, und "Flächeninhalt: Verhältnis" hält den Flächeninhalt der zweiten Fläche als Vielfaches der ersten. Wählen Sie nur Flächen; die erste bleibt. Ein Verhältnis beginnt bei dem, was das Modell misst, und wird in der Liste gesetzt. Der Flächeninhalt ist der, den blockMesh vernetzt: die zwischen den Kanten der Fläche aufgespannte Oberfläche, gekrümmte Kanten eingeschlossen. Nur der Flächeninhalt wird gehalten, also dürfen die Seiten folgen; aber eine Fläche wird nie über die Grenzen der Beziehung hinaus umgeformt (anfangs ein Seitenverhältnis von 100:1, eine Ecke von 10°). Der Dialog zu ihrem Schritt im Schrittbaum ändert sie; die Seite Bearbeiten der [Einstellungen](#preferences-window) hat die, mit denen eine neue Beziehung beginnt. Eine Bearbeitung, die mehr bräuchte, wird mit Nennung der Fläche und der Grenze abgelehnt und kann die Flächeninhaltsbeziehung wie jeden anderen Widerspruch aufheben.

**Sperren.** Unter "Die Auswahl sperren" haken Sie die Achsen an, deren Koordinaten die gewählten Elemente behalten, und bei Kanten, Flächen und Blöcken die Achsen, um die sie sich noch drehen dürfen, dann klicken Sie "Wie angehakt sperren" am Ende dieser Zeile. Ein leeres Kästchen ist gesperrt, also drehen sich die Elemente ohne angehaktes "dreht um"-Kästchen gar nicht. [An Ort und Stelle sperren](#command-mesh-lock) sperrt in jede Richtung auf einmal, und [Entsperren](#command-mesh-unlock) nimmt die Sperren weg. Eine [Sperre](glossary.md#glossary-lock) hält auch gegen Ihre eigenen Bearbeitungen und wird nie aufgehoben: Nur Gesperrtes zu verschieben ergibt keinen Schritt.

**Verankern.** Ein [verankerter](glossary.md#glossary-anchor) Punkt ist einer, den keine Beziehung bewegt, Sie aber schon. "Punkte verankern" verankert die gewählten Punkte, und "Anker lösen" gibt sie frei. Punkte, die Sie eingeben oder fangen, werden beim Platzieren verankert, auch mit `Enter` auf einer Koordinate, die ein Punkt schon hat, solange die Seite Bearbeiten der [Einstellungen](#preferences-window) das sagt, was sie anfangs tut.

**Die Liste** zeigt jede Beziehung und Sperre, ob sie erfüllt ist und wie frei ihre Folgenden noch sind ([Freiheitsgrade](glossary.md#glossary-degrees_of_freedom)). Auswählen wählt ihre Elemente, Lösen erfüllt eine nicht erfüllte wieder, Tauschen dreht ihre Rollen um, und Umkehren wählt den anderen Weg einer Tangente oder Paarung. Eine als überbestimmt markierte Beziehung sagt nichts, was die anderen nicht schon sagen.

Jede Bearbeitung hält die Beziehungen erfüllt. Kann sie es nicht, wird sie mit dem Grund abgelehnt, außer die Einstellung "Bearbeitungen, die Beziehungen widersprechen" sagt, die Beziehungen im Weg aufzuheben; jede aufgehobene wird genannt. In der Ansicht zeigt jede Beziehung ein kleines Abzeichen an ihren Kanten, mit rotem Rand, solange sie nicht erfüllt ist. [Beziehungsmarken](#command-display-relation_marks) verbirgt sie.

Beziehungen gehören nicht zu OpenFOAM: Sie werden als Kommentare in das blockMeshDict geschrieben und kommen beim erneuten Öffnen zurück.

**Braucht:** Eine Auswahl, die zur Beziehung passt, wie ihre Schaltfläche sagt, wenn der Zeiger auf ihr ruht, und die sie zusammen mit den vorhandenen Beziehungen und Sperren erfüllen kann. Der Schritt braucht alle seine Elemente ganz: Er wird nicht ausgeführt, wenn eines fehlt oder zuvor zerteilt wurde. Punkte lassen sich einzeln verankern und lösen.

<a id="variables-window"></a>
### Variablen

_Werte und Ausdrücke einmal benennen und für Koordinaten, Zellanzahlen und Bemaßungen verwenden_

Netz > Variablen öffnet diesen Dialog. Eine Variable ist ein Name mit einer Zahl oder einem Ausdruck aus anderen Variablen, etwa `L` mit `0.3` und `H` mit `L/2`. Sie werden oben in das blockMeshDict geschrieben, eine Zahl als `L 0.3;` und ein Ausdruck als `H #calc "$L / 2";`, in der Reihenfolge, in der sie voneinander abhängen.

**Ganze Zahlen und Dezimalzahlen.** Ausdrücke bedeuten hier dasselbe wie in OpenFOAM, das sie als C++ übersetzt: Eine Zahl ohne Dezimalpunkt ist eine ganze Zahl, und die Division zweier ganzer Zahlen schneidet die Nachkommastellen ab. Mit `n` als `3` ist `n/2` gleich 1; mit `3.0` oder als `n/2.0` ist es 1.5. Die Spalte Wert zeigt eine Dezimalzahl mit ihrem Punkt, `3.0`. `%`, der Rest, arbeitet nur mit ganzen Zahlen, und eine Zellanzahl, die dezimal herauskommt, wird gerundet.

Jedes Feld, das eine Zahl enthält, nimmt auch eine Variable oder einen Ausdruck, eingegeben als `L` oder `$L`. Eine Eingabe wird in dieser Reihenfolge gelesen: eine Zahl, eine Variable dieser Tabelle, ein gültiger Ausdruck. Alles andere wird mit einem Fehler abgelehnt, und das Feld kehrt zu seinem bisherigen Wert zurück.

Manche Felder behalten den Ausdruck und folgen der Variablen, wenn sie sich ändert: die Koordinaten eines Punktes im Abschnitt Element (oder in Verschieben als absolute Position eines einzelnen Punktes eingegeben), die Zellanzahlen eines Blocks und der Wert einer [Bemaßung](glossary.md#glossary-relation). Sie zeigen ihn farbig und werden mit ihm in das Dictionary geschrieben, `$L` oder ein Eintrag `#calc`, sodass eine Änderung der Variablen in der Datei das Netz ändert. Der Ausdruck einer Bemaßung treibt die Punkte, die sie bewegt: blockMesh kennt nur Punkte, also schreibt der Export die Koordinaten des bewegten Punktes als Ausdrücke der des Bezugspunktes. Eine einfache Zahl erneut in das Feld einzugeben entfernt den Ausdruck. Jedes andere Feld rechnet den Ausdruck einmal aus: Um `L` zu verschieben verschiebt um den Wert, den `L` jetzt hat.

Ausdrücke sind `#calc`-Ausdrücke: `+ - * /`, Klammern, `pow`, `sqrt`, `sin`, `cos`, `tan`, `degToRad`, `round`, `pi` und mehr. Variablen stehen in den Einheiten des Dictionarys, welche Einheit auch angezeigt wird, und Winkel in Grad; ein neues Dictionary hat, solange es leer ist, die Einheit beim Schreiben aus den [Einstellungen](#preferences-window). Jede Zeile zeigt den Wert der Variablen. Ein Feld der Tabelle zu verlassen wendet es an, mit allem, was die Variable verwendet, als einen Rückgängig-Schritt; ein neuer Name wird in jeden Ausdruck übernommen.

Der Export kann stattdessen nur Zahlen schreiben, ohne die Variablen; siehe den [Exportdialog](#export-window).

<a id="command-mesh-relations"></a>
### Beziehungen und Sperren…

_Das Fenster Beziehungen und Sperren öffnen oder schließen_ \
Menü: Netz > Beziehungen > Beziehungen und Sperren…

Öffnet das [Fenster Beziehungen und Sperren](#relations-window), oder schließt es, wenn es offen ist: [Beziehungen](glossary.md#glossary-relation) zwischen den gewählten Punkten und Kanten hinzufügen, sperren, verankern, und die Liste des Vorhandenen.

<a id="command-mesh-variables"></a>
### Variablen…

_Zahlen und Ausdrücke benennen, die in jedem Zahlenfeld verwendet werden können_ \
Menü: Netz > Variablen…

Öffnet den [Dialog Variablen](#variables-window): Namen mit Zahlen oder Ausdrücken, oben in das blockMeshDict geschrieben und in den Feldern verwendet, die eine Zahl enthalten.

**Braucht:** Namen aus Buchstaben, Ziffern und `_` und Ausdrücke, die sich ausrechnen lassen. Eine Variable, die ein Schritt benutzt, lässt sich nicht entfernen.

<a id="command-mesh-lock"></a>
### An Ort und Stelle sperren

_Die gewählten Elemente an Ort und Stelle sperren_ \
Menü: Netz > Beziehungen > An Ort und Stelle sperren

Sperrt die gewählten Punkte, Kanten, Flächen und Blöcke an Ort und Stelle: Jeder Punkt behält alle drei Koordinaten, und Kanten, Flächen und Blöcke drehen sich nicht. Ein [gesperrtes](glossary.md#glossary-lock) Element bewegt sich nicht, weder durch Ihre eigenen Bearbeitungen noch über eine Beziehung; eine Bearbeitung, die es bewegen würde, bekommt die gesperrten Koordinaten zurückgesetzt. Um nur einige Achsen zu sperren, verwenden Sie die Sperrzeile des [Fensters Beziehungen und Sperren](#relations-window).

**Braucht:** Gewählte Punkte, Kanten, Flächen oder Blöcke. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-mesh-unlock"></a>
### Entsperren

_Die Sperren von den gewählten Elementen nehmen_ \
Menü: Netz > Beziehungen > Entsperren

Nimmt die Sperren von den gewählten Elementen, sodass sie sich wieder bewegen können. Es ist ein einzelner Schritt zum Rückgängigmachen.

**Braucht:** Gewählte Elemente. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-display-relation_marks"></a>
### Beziehungsmarken

_Die Marken der Beziehungen und Sperren zeigen oder verbergen_ \
Menü: Ansicht > Beziehungsmarken

Zeigt oder verbirgt die kleinen Abzeichen, die [Beziehungen](glossary.md#glossary-relation) und [Sperren](glossary.md#glossary-lock) an den Kanten markieren.

## Patches und Regionen

<a id="patch_editor-assign_patch_window"></a>
### Patch zuweisen

_Die gewählten Flächen in einen Patch legen_

Patch zuweisen legt Rand-[Flächen](glossary.md#glossary-face) in [Patches](glossary.md#glossary-patch). Öffnen Sie es mit [Patch](#command-mesh-assign_patch) (`P`): Der Auswahlfilter wechselt auf Flächen, und das Fenster bleibt offen, während Sie Flächen wie üblich wählen, per Klick oder mit einem Rahmen.

Wählen Sie das Ziel: einen vorhandenen Patch, oder "Neuer Patch…", der nach einem Namen, einem [Typ](glossary.md#glossary-patch_type) und Gruppen fragt. [Zuweisen (in einem Zuweisen-Fenster)](#command-assign-assign) (`Enter`) legt alle gewählten Flächen in das Ziel. [Zuweisung aufheben (in einem Zuweisen-Fenster)](#command-assign-unassign) (`U`) nimmt sie aus ihren Patches, sodass sie zum [Standard-Patch](glossary.md#glossary-default_patch) kommen. [Neuer Patch oder neue Region (in einem Zuweisen-Fenster)](#command-assign-new) (`N`) beginnt einen neuen Patch in seinem Namensfeld.

Flächen zwischen zwei Blöcken liegen im Netz und können zu keinem Patch gehören: Das Fenster zählt sie und lässt sie aus. Ein Rechtsklick auf eine Fläche bietet dieselben Aktionen als Menü und legt außerdem die Patches der gewählten Flächen in eine Gruppe.

Jede Zuweisung ist ein einzelner Schritt zum Rückgängigmachen, und die Prüfungen laufen sofort. [Patch](#command-mesh-assign_patch) (`P`) schließt das Fenster wieder.

<a id="patch_editor-assign_region_window"></a>
### Region zuweisen

_Die gewählten Blöcke in eine Region legen_

Region zuweisen legt [Blöcke](glossary.md#glossary-block) in [Regionen](glossary.md#glossary-cell_zone); blockMesh schreibt jede Region als Zellzone. Öffnen Sie es mit [Region](#command-mesh-assign_region) (`Shift+P`): Der Auswahlfilter wechselt auf Blöcke, und das Fenster bleibt offen, während Sie Blöcke wie üblich wählen.

Wählen Sie das Ziel: eine vorhandene Region, oder "Neue Region…" mit einem Namen aus einem Wort. [Zuweisen (in einem Zuweisen-Fenster)](#command-assign-assign) (`Enter`) legt alle gewählten Blöcke hinein, und [Zuweisung aufheben (in einem Zuweisen-Fenster)](#command-assign-unassign) (`U`) nimmt sie heraus, sodass sie zu keiner Region gehören. [Neuer Patch oder neue Region (in einem Zuweisen-Fenster)](#command-assign-new) (`N`) beginnt eine neue Region in ihrem Namensfeld.

Die Regionszeile des Blockeditors tut dasselbe für einen Block. Jede Zuweisung ist ein einzelner Schritt zum Rückgängigmachen. [Region](#command-mesh-assign_region) (`Shift+P`) schließt das Fenster wieder.

<a id="patch_editor-window"></a>
### Patch-Editor

_Name, Typ und Gruppen eines Patches_

Der Patch-Editor ändert einen [Patch](glossary.md#glossary-patch): seinen Namen, seinen [Typ](glossary.md#glossary-patch_type) und die Gruppen, zu denen er gehört. Öffnen Sie ihn aus der Legende: Rechtsklick auf eine Patch-Zeile und Bearbeiten… wählen. Für den [Standard-Patch](glossary.md#glossary-default_patch) setzt er den Namen und Typ, den Flächen ohne Patch bekommen. Dasselbe Menü löscht einen Patch; seine Flächen kommen dann zum Standard-Patch.

Ein Name muss ein einzelnes Wort sein, und kein anderer Patch darf ihn haben.

[Gekoppelte und gemappte Typen](glossary.md#glossary-coupled_patch) brauchen mehr als das Typwort. `cyclic` und `cyclicSlip` nennen ihren Nachbar-Patch und die Transformation zwischen den zwei Seiten: automatisch, keine, rotational oder translational. "Aus der Geometrie ermitteln" füllt die Drehung oder Verschiebung aus, die OpenFOAM 14 aus den Flächen finden würde. "Beide Seiten koppeln" gibt dem Nachbarn im selben Schritt den passenden Typ, der diesen Patch nennt, mit der umgekehrten Transformation. Die mapped-Typen nennen die Region und den Patch, aus denen ihre Werte kommen; `mappedInternal` tastet die Zellen in einem Abstand entlang der Normalen oder in einem Versatz ab, und `mappedExtrudedWall` sagt, welche Seite die extrudierte Region ist.

Längen werden in der Anzeigeeinheit eingegeben. Anwenden macht alles zu einem einzelnen Schritt zum Rückgängigmachen.

**Braucht:** Das Patch und, wenn Sie den Namen ändern, einen freien; ein gekoppelter Typ braucht auch das Partnerpatch. Der Schritt braucht das Patch.

<a id="patch_editor-new_group_window"></a>
### Neue Gruppe

_Eine neue Gruppe für die Patches benennen, für die es geöffnet wurde_

Patches können zu Gruppen gehören (`inGroups`), sodass ein Case Randbedingungen für die ganze Gruppe auf einmal setzen kann statt Patch für Patch. Dieses Fenster benennt eine neue Gruppe für die Patches, für die es geöffnet wurde: aus einer Patch-Zeile der Legende, oder aus dem Rechtsklickmenü auf Flächen im Fenster Patch zuweisen, wo es die Patches der gewählten Flächen nimmt.

Ein Gruppenname ist ein Wort: Geben Sie mehr ein, wird das erste Wort genommen. Zuweisen macht es zu einem einzelnen Schritt zum Rückgängigmachen.

<a id="couples-window"></a>
### Nicht-konforme Kopplungen

_Patches verbinden, deren Flächen nicht übereinstimmen, nachdem blockMesh gelaufen ist_

Nicht-konforme Kopplungen verbinden zwei [Patches](glossary.md#glossary-patch), deren Flächen nicht übereinstimmen müssen, etwa das gleitende Interface um ein rotierendes Teil. OpenFOAM 14 tut dies nicht in blockMesh. blockMesh baut die zwei Seiten als einfache `patch` oder `wall`, und das Hilfsprogramm createNonConformalCouples koppelt sie danach, aus `createNonConformalCouplesDict`. Der Export schreibt dieses Dictionary neben das blockMeshDict. Öffnen Sie das Fenster mit [Nicht-konforme Kopplungen…](#command-mesh-non_conformal_couples).

Das Fenster führt die Kopplungen auf und bearbeitet jeweils eine: ihren Namen, den Owner- und den Nachbar-Patch und die Transformation, die den Nachbarn auf den Owner trägt, die keine, rotational oder translational sein oder aus der Geometrie ermittelt werden kann. Jedes Hinzufügen, Anwenden oder Entfernen ist ein einzelner Schritt zum Rückgängigmachen. Kopplungen, die das Fenster nicht bearbeiten kann, etwa solche zwischen Netzregionen oder mit Patch-Feldern, bleiben wie geschrieben und werden gezählt.

Für eine Kopplung namens `<name>` fügt das Hilfsprogramm die Patches `<name>_on_<owner>` und `<name>_on_<neighbour>` hinzu. Die Felder des Case bekommen ihre Bedingungen aus `#includeEtc "caseDicts/setConstraintTypes"`. [Trennen (Interface)…](#command-mesh-split) kann ein solches Patch-Paar mit seiner Kopplung in einem Zug erzeugen.

<a id="command-mesh-assign_patch"></a>
### Patch

_Das Fenster Patch zuweisen für die ausgewählten Flächen öffnen oder schließen_ \
Menü: Netz > Zuweisen > Patch · Tasten: `P`

Öffnet das [Fenster Patch zuweisen](#patch_editor-assign_patch_window), oder schließt es, wenn es offen ist. Solange es offen ist, steht der Auswahlfilter auf Flächen, und die gewählten Flächen lassen sich in einen [Patch](glossary.md#glossary-patch) legen oder aus ihrem herausnehmen.

**Braucht:** Gewählte äußere oder lose Flächen; Flächen zwischen zwei Blöcken werden ausgelassen. Ein neues Patch braucht einen freien Namen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. Er braucht das Patch, wenn ein früherer Schritt es erzeugt.

<a id="command-mesh-assign_region"></a>
### Region

_Das Fenster Region zuweisen für die ausgewählten Blöcke öffnen oder schließen_ \
Menü: Netz > Zuweisen > Region · Tasten: `Shift+P`

Öffnet das [Fenster Region zuweisen](#patch_editor-assign_region_window), oder schließt es, wenn es offen ist. Solange es offen ist, steht der Auswahlfilter auf Blöcke, und die gewählten Blöcke lassen sich in eine [Region](glossary.md#glossary-cell_zone) legen oder aus ihrer herausnehmen.

**Braucht:** Gewählte Blöcke und den Namen der Region. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-mesh-non_conformal_couples"></a>
### Nicht-konforme Kopplungen…

_Das Fenster Nicht-konforme Kopplungen öffnen_ \
Menü: Netz > Nicht-konforme Kopplungen…

Öffnet das [Fenster Nicht-konforme Kopplungen](#couples-window), um Patches, deren Flächen nicht übereinstimmen müssen, über createNonConformalCouples zu verbinden, nachdem blockMesh gelaufen ist.

**Braucht:** Zwei verschiedene Patches und einen freien Namen. Der Schritt braucht beide Patches.

<a id="command-assign-assign"></a>
### Zuweisen (in einem Zuweisen-Fenster)

_Die gewählten Flächen oder Blöcke in den gewählten Patch oder die gewählte Region legen_ \
Menü: Netz > Zuweisen (in einem Zuweisen-Fenster) (nur Tasten) · Tasten: `Enter`

Im [Fenster Patch zuweisen](#patch_editor-assign_patch_window) legt es jede gewählte Randfläche in den gewählten Patch, oder in den dort beschriebenen neuen. Im [Fenster Region zuweisen](#patch_editor-assign_region_window) legt es jeden gewählten Block in die gewählte Region. In beiden Fällen ist es ein einziger Schritt zum Rückgängigmachen.

<a id="command-assign-unassign"></a>
### Zuweisung aufheben (in einem Zuweisen-Fenster)

_Die gewählten Flächen aus ihren Patches oder die gewählten Blöcke aus ihrer Region nehmen_ \
Menü: Netz > Zuweisung aufheben (in einem Zuweisen-Fenster) (nur Tasten) · Tasten: `U`

Im [Fenster Patch zuweisen](#patch_editor-assign_patch_window) nimmt es die gewählten Flächen aus ihren Patches; sie kommen zum [Standard-Patch](glossary.md#glossary-default_patch). Im [Fenster Region zuweisen](#patch_editor-assign_region_window) nimmt es die gewählten Blöcke aus ihren Regionen, sodass ihre Zellen zu keiner Zellzone gehören.

<a id="command-assign-new"></a>
### Neuer Patch oder neue Region (in einem Zuweisen-Fenster)

_Einen neuen Patch oder eine neue Region beginnen, im Namensfeld_ \
Menü: Netz > Neuer Patch oder neue Region (in einem Zuweisen-Fenster) (nur Tasten) · Tasten: `N`

In einem Zuweisen-Fenster wählt es einen neuen Patch oder eine neue Region als Ziel und setzt den Cursor in das Namensfeld, bereit zum Eingeben.

## Netzwerkzeuge

<a id="replicate-window"></a>
### Muster

_Das Ausgewählte spiegeln, oder entlang einer Richtung oder um eine Achse kopieren_

Muster kopiert, was ausgewählt ist: jeden ausgewählten Punkt und jede Linie, Fläche und jeden Block, dessen Punkte alle ausgewählt sind. Öffnen Sie es mit [Spiegeln](#command-mesh-mirror), [Linear](#command-mesh-linear_pattern) oder [Polar](#command-mesh-polar_pattern); das Fenster kann zwischen den dreien wechseln.

**Spiegeln** spiegelt die Auswahl an einer Ebene, festgelegt durch einen Punkt und eine Normale. "Das Original entfernen" verlegt die Auswahl auf die Spiegelseite, statt sie zu kopieren. **Linear** erzeugt Kopien entlang einer Richtung, einen gegebenen Abstand auseinander oder "eine Instanz auseinander", sodass jede Kopie beginnt, wo die vorige endet. **Polar** erzeugt Kopien um eine Achse, die den Kreis mit eingeschalteter Voller Umdrehung gleichmäßig teilen, oder, ausgeschaltet, im Winkel zwischen Kopien (oder, damit verbunden, im Winkel zwischen Original und letzter Kopie); die Achse kann auch von einer gewählten Kante kommen, der Linie einer geraden Kante oder der Achse eines Bogens, oder von "wählen" neben X, Y, Z und eingegeben: Der nächste Klick in der Ansicht auf eine Kante oder eine Referenzachse übernimmt deren Achse. Ebenen und Achsen gehen durch einen Punkt, den Sie eingeben, vom Bezugspunkt nehmen oder am runden Griff in der Ansicht ziehen; der eckige Griff dreht die Richtung.

Die Kopien behalten die Formen ihrer Kanten, die Zellanzahlen, die Gradierung und die [Region](glossary.md#glossary-cell_zone) ihrer Blöcke und die Patches ihrer Flächen. Gespiegelte Blöcke bekommen ihre Ecken neu geordnet, damit sie nicht umgestülpt sind. Punkte einer Kopie, die auf vorhandenen Punkten landen, werden mit ihnen zusammengeführt, sodass sich berührende Kopien ein zusammenhängendes Netz bilden, und eine Fläche, die zwischen zwei Blöcke gerät, verlässt ihren Patch.

Eine Fläche, die zwei Blöcke teilen, braucht auf beiden Seiten dieselben Zellanzahlen. Würde eine Kopie einen schon vorhandenen Block an einer Fläche mit abweichenden Anzahlen treffen, ändert Anwenden noch nichts: Das Fenster führt diese Flächen auf (die Anzahlen der Kopie und des vorhandenen Blocks, entlang der zwei Richtungen der Fläche) und bietet drei Wege an. **Die Kopien anpassen** gibt den Kopien die vorhandenen Anzahlen; **Die vorhandenen Blöcke anpassen** gibt den vorhandenen Blöcken die Anzahlen der Kopien. In beiden Fällen folgt jeder Block, der diese Richtung teilt, sodass das Netz stimmig bleibt. **Nicht verbinden: dünne Wand** behält auf diesen Flächen die eigenen Punkte der Kopien, sodass jede Seite eine eigene Fläche hat: eine Wand im Gebiet, der Sie dann einen Wand-Patch geben. Abbrechen kehrt zu den Einstellungen zurück.

Solange das Fenster offen ist, zeigt die Ansicht die Kopien als blasse Linien. Anwenden macht sie zu einem einzelnen Schritt zum Rückgängigmachen und wählt sie aus.

<a id="merge_points-window"></a>
### Punkte zusammenführen

_Die ausgewählten Punkte zu einem vereinen, oder jedes Paar, das näher als eine Toleranz liegt_

Punkte zusammenführen vereint die ausgewählten [Punkte](glossary.md#glossary-point). Öffnen Sie es mit [Punkte zusammenführen…](#command-mesh-merge_points).

Führen Sie alle zu einem zusammen: zu einem von ihnen, der bleibt, wo er ist; zu einem neuen Punkt in ihrer Mitte; oder zu einem Punkt an einer eingegebenen Position. Oder führen Sie nur die Paare unter den ausgewählten Punkten zusammen, die näher als eine Toleranz liegen; wo zwei zusammengeführt werden, bleibt der mit der kleineren Nummer.

Die Linien, Flächen und Blöcke der zusammengeführten Punkte gehen an den bleibenden Punkt über, und solche, die dann eine schon vorhandene doppeln, werden entfernt. Ein Zusammenführen, das einen Block weiter als zu einem Keil zusammenfallen ließe, wird abgelehnt. Anwenden macht daraus einen einzigen Schritt zum Rückgängigmachen.

Punkte, die genau auf einen anderen fallen, wie beim Fangen, werden von selbst zusammengeführt, solange "Zusammenfallende Punkte zusammenführen" in den Einstellungen an ist.

<a id="subdivide-window"></a>
### Werkzeug Unterteilen

_Einen Ring von Blöcken in zwei schneiden, in einem Verhältnis entlang ihrer Kanten_

Unterteilen schneidet [Blöcke](glossary.md#glossary-block) in zwei. Schalten Sie das Werkzeug mit [Unterteilen](#command-mesh-subdivide) (`Ctrl+R`) ein und zeigen Sie dann auf eine Kante eines Blocks: Ein Ring zeigt, wo der Schnitt verlaufen würde. Klicken Sie, um dort zu schneiden, oder drücken Sie auf die Kante und ziehen Sie entlang, um den Ring vor dem Loslassen zu verschieben.

Ein Schnitt hält nicht an einem Block an. Er läuft als Ring durch jeden Block, der eine geschnittene Kante teilt, über alle vier Kanten dieser [Richtung](glossary.md#glossary-block_direction), bis er den Rand erreicht oder sich schließt. blockMesh braucht das: Ein Block, der ohne seinen Nachbarn geschnitten wird, ließe dem Nachbarn eine Fläche, wo er jetzt zwei hat. Ein Ring, der eine Kante zweimal an verschiedenen Stellen schneiden würde oder einen Block in zwei Richtungen, wird abgelehnt.

Jeder geschnittene Block behält seine Zellen: Sie werden an der Zellgrenze geteilt, die dem Schnitt am nächsten liegt, und die [Gradierung](glossary.md#glossary-grading) wird so geteilt, dass die Zellen am Schnitt ihre Größe behalten. Gekrümmte Kanten werden entlang ihrer Kurve geschnitten und behalten ihre Form, und die gekreuzten Flächen übernehmen den Patch der Fläche, aus der sie kommen.

Das Fenster kann mehr als einen Schnitt setzen, gleichmäßig verteilt, und eine gewählte Kante bei einem eingegebenen Anteil ihrer Länge schneiden. Jeder Schnitt ist ein einzelner Schritt zum Rückgängigmachen und wählt die neuen Punkte, sodass ein Transformationswerkzeug den Ring sofort verschieben kann. [Blöcke verbinden](#command-mesh-join_blocks) (`Ctrl+J`) macht einen Schnitt rückgängig.

<a id="split-window"></a>
### Trennen

_Das Netz entlang einer Ebene in ein Paar zusammenfallender Patches trennen_

Trennen schneidet das Netz entlang einer Ebene in zwei Seiten, die sich berühren, aber keine Punkte teilen. Die Flächen dazwischen werden ein Paar aufeinanderliegender [Patches](glossary.md#glossary-patch), `<name>_a` auf der nahen Seite und `<name>_b` auf der Seite, in die die Normale zeigt: ein Interface für einen Lüfter, eine Schikane oder ein gleitendes Teil. Öffnen Sie es mit [Trennen (Interface)…](#command-mesh-split).

Legen Sie die Ebene durch den Punkt, durch den sie geht, und ihre Normale fest: Geben Sie sie ein, nehmen Sie den Bezugspunkt, oder ziehen Sie die Griffe in der Ansicht, den runden, um die Ebene zu verschieben, und den eckigen, um sie zu drehen. Solange das Fenster offen ist, zeigt die Ansicht die Ebene und wo sie schneiden würde. Wählen Sie, wie das Paar gekoppelt wird: zwei einfache Patches, ein `cyclic`-Paar, `mappedWall`s, die Werte austauschen, einfache Wände, oder eine [nicht-konforme Kopplung](#couples-window).

Jeder Block, den die Ebene kreuzt, wird geschnitten, wie [Unterteilen](#command-mesh-subdivide) (`Ctrl+R`) ihn schneidet. Die Ebene muss die vier Kanten einer [Richtung](glossary.md#glossary-block_direction) jedes solchen Blocks kreuzen, damit beide Teile Hexaeder bleiben; ein anders gekreuzter Block wird in der Warnfarbe gezeigt, und Anwenden lehnt ab und wählt ihn.

Anwenden macht es zu einem einzelnen Schritt zum Rückgängigmachen. Trennen ist nicht verfügbar, solange "Zusammenfallende Punkte zusammenführen" in den Einstellungen an ist, denn die nächste Verschiebung würde das Interface wieder verschweißen.

<a id="templates-window"></a>
### Vorlagen

_Ein fertiges Netz hinzufügen, bemessen nach den eingegebenen Zahlen_

Das Fenster Vorlagen fügt ein [fertiges Netz](glossary.md#glossary-template) hinzu. Die Vorlagen sind in vier Gruppen sortiert: Bausteine (vom Quader und den O-Grids bis zum Rohrkrümmer, Ringspalt, zur Kugel und zum Torus), Benchmark-Fälle mit veröffentlichten Vergleichsdaten (von der deckelgetriebenen Kavität und der rückspringenden Stufe bis zum NACA 0012, dem wandmontierten Würfel, der FDA-Düse und je einem Schaufelkanal von NASA Rotor 37 und Rotor 67), Anwendungen (Venturi-Rohr, Messblende, Düse, Labyrinthdichtung, Kanal mit Rippen, Windkanal) und blockMesh-Techniken (der achsensymmetrische Keil, Mehrfach-Gradierung, die gekrümmten Kantentypen, zyklische Patches). Vorlagen, die noch kommen, stehen ausgegraut unter „Geplant“ in ihrer Gruppe.

Ruht der Zeiger auf einem Namen, dreht sich das Netz der Vorlage in einer Vorschau, mit Zellteilung, gezeichnet aus genau dem Dictionary, das die Vorlage schreibt. Wählen Sie eine, geben Sie ihre Maße und Zellanzahlen ein, und lesen Sie, was sie ist. Ein Benchmark-Fall behält die Proportionen seiner Veröffentlichung, die unter der Beschreibung genannt ist; nur seine Bezugslänge (die Stufenhöhe, die Profiltiefe, …) legen Sie fest, und die Zellanzahl ist die Zahl der Zellen über diese Länge.

Einfügen setzt sie in das geöffnete Netz, am Bezugspunkt oder an einem eingegebenen Punkt, als einzelnen Schritt zum Rückgängigmachen, mit ihren Blöcken ausgewählt. Vom Startbildschirm aus beginnt eine Vorlage stattdessen ein neues Dictionary, geschrieben, wo Sie wählen, und öffnet sich sofort. In beiden Fällen ist das Ergebnis ein gewöhnliches Netz aus Blöcken mit Patches, das wie jedes andere bearbeitet wird.

<a id="templates-reorder_window"></a>
### Punkte neu ordnen

_Die Reihenfolge der Ecken des ausgewählten Blocks wählen_

Punkte neu ordnen nimmt die acht Ecken eines [Blocks](glossary.md#glossary-block) in anderer Reihenfolge. Nichts bewegt sich: Nur welche Ecke Punkt 0 ist, und damit in welche Richtung die [Richtungen](glossary.md#glossary-block_direction) x1, x2 und x3 laufen. Die Zellanzahlen und die Gradierung gehen mit ihren Richtungen. Öffnen Sie es für einen ausgewählten Block mit [Punkte neu ordnen (erweitert)…](#command-mesh-reorder_vertices_advanced).

Wählen Sie die Achse, entlang der x1 läuft, und die, entlang der x2 läuft; x3 folgt. Ein umgestülpter Block (seine Ecken in linkshändiger Reihenfolge) wird markiert, und "Richtig herum drehen" behebt das, ohne sonst etwas zu ändern. Anwenden macht es zu einem einzelnen Schritt zum Rückgängigmachen; das Fenster bleibt beim Block.

[Punkte neu ordnen](#command-mesh-reorder_vertices) erledigt den häufigen Fall für jeden ausgewählten Block auf einmal.

<a id="command-mesh-mirror"></a>
### Spiegeln

_Die gewählten Blöcke an einer Ebene spiegeln_ \
Menü: Netz > Muster > Spiegeln

Öffnet das [Fenster Muster](#replicate-window), um die Auswahl an einer Ebene zu spiegeln, als Kopie oder an Stelle des Originals.

**Braucht:** Eine Auswahl und eine Ebene. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenz, von der die Ebene stammt.

<a id="command-mesh-linear_pattern"></a>
### Linear

_Die gewählten Blöcke entlang einer Richtung kopieren_ \
Menü: Netz > Muster > Linear

Öffnet das [Fenster Muster](#replicate-window), um die Auswahl entlang einer Richtung zu kopieren, in einem Abstand oder eine Instanz auseinander.

**Braucht:** Eine Auswahl und eine Richtung. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist.

<a id="command-mesh-polar_pattern"></a>
### Polar

_Die gewählten Blöcke um eine Achse kopieren_ \
Menü: Netz > Muster > Polar

Öffnet das [Fenster Muster](#replicate-window), um die Auswahl um eine Achse zu kopieren, in einem Winkel auseinander oder ganz herum.

**Braucht:** Eine Auswahl und eine Achse. Keine Kopie darf genau auf einem vorhandenen Block liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die Kante oder Referenzachse, um die er läuft.

<a id="command-mesh-merge_points"></a>
### Punkte zusammenführen…

_Das Fenster Punkte zusammenführen öffnen, um nahe beieinander liegende Punkte zu vereinen_ \
Menü: Netz > Punkte zusammenführen…

Öffnet das [Fenster Punkte zusammenführen](#merge_points-window), um die ausgewählten Punkte zu einem zu vereinen, oder nur die, die näher als eine Toleranz liegen.

**Braucht:** Zwei oder mehr Punkte, nahe genug beieinander, wenn Sie nach Abstand zusammenführen. Kein Block darf weiter als zu einem Keil zusammenfallen. Der Schritt geht weiter, solange zwei der Punkte übrig sind.

<a id="command-mesh-subdivide"></a>
### Unterteilen

_Das Werkzeug Unterteilen ein- oder ausschalten: einen Ring von Blöcken in zwei schneiden_ \
Menü: Netz > Form > Unterteilen · Tasten: `Ctrl+R`

Schaltet das [Werkzeug Unterteilen](#subdivide-window) ein oder aus. Solange es an ist, zeigt das Zeigen auf eine Blockkante den Ring, den ein Schnitt erzeugen würde; ein Klick oder ein Ziehen schneidet die Blöcke dort in zwei.

**Braucht:** Eine Kante eines Blocks. Ihr Ring muss durch jeden Block weiterlaufen, den er trifft, und darf keinen zweimal schneiden. Der Schritt braucht die ganze Kante.

<a id="command-mesh-join_blocks"></a>
### Blöcke verbinden

_Die zwei gewählten Blöcke zu einem verbinden_ \
Menü: Netz > Blöcke verbinden · Tasten: `Ctrl+J`

Verbindet die zwei gewählten [Blöcke](glossary.md#glossary-block) zu einem, wenn sie eine Fläche teilen, deren Punkte zu nichts anderem gehören: Die Zellen addieren sich, die Gradierung der verbundenen Kanten wird zu zwei [Segmenten](glossary.md#glossary-grading_segment), und die Seitenflächen verbinden sich. Es macht einen mit [Unterteilen](#command-mesh-subdivide) (`Ctrl+R`) ausgeführten Schnitt rückgängig.

**Braucht:** Zwei Blöcke mit einer gemeinsamen Fläche mit vier Ecken, in derselben Region, mit Seitenflächen in denselben Patches, die einen richtigen Block ergeben. Der Schritt braucht beide Blöcke.

<a id="command-mesh-split"></a>
### Trennen (Interface)…

_Das Netz entlang einer Ebene in ein Paar zusammenfallender Patches trennen_ \
Menü: Netz > Trennen (Interface)…

Öffnet das [Fenster Trennen](#split-window), um das Netz entlang einer Ebene in zwei Seiten mit einem Patch-Paar dazwischen zu schneiden.

**Braucht:** Eine Ebene, die jeden Block, den sie trifft, in vier Kanten einer Richtung schneidet, mit Blöcken auf beiden Seiten, und zwei freie Patchnamen. Der Schritt schneidet, was die Ebene dann trifft.

<a id="command-mesh-templates"></a>
### Vorlagen…

_Das Fenster Vorlagen öffnen, um ein fertiges Netz hinzuzufügen_ \
Menü: Netz > Vorlagen…

Öffnet das [Fenster Vorlagen](#templates-window), um ein [fertiges Netz](glossary.md#glossary-template) aus ein paar Maßen hinzuzufügen.

**Braucht:** Einen Ort, an dem kein Block der Vorlage genau auf einem vorhandenen liegt.

<a id="command-mesh-reorder_vertices"></a>
### Punkte neu ordnen

_Die Ecken der ausgewählten Blöcke neu ordnen: richtig herum, Richtungen nahe +X, +Y, +Z_ \
Menü: Netz > Punkte neu ordnen

Ordnet die Ecken jedes ausgewählten [Blocks](glossary.md#glossary-block) neu, gewählt oder mit allen Ecken ausgewählt: Umgestülpte Blöcke werden richtig herum gedreht, und die [Richtungen](glossary.md#glossary-block_direction) x1, x2 und x3 laufen so nah an +X, +Y und +Z, wie jeder Block es zulässt. Nichts bewegt sich, und Zellanzahlen und Gradierung gehen mit ihren Richtungen. Es ist ein einzelner Schritt zum Rückgängigmachen.

**Braucht:** Gewählte Blöcke. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

<a id="command-mesh-reorder_vertices_advanced"></a>
### Punkte neu ordnen (erweitert)…

_Das Fenster Punkte neu ordnen für den ausgewählten Block öffnen, um die Reihenfolge zu wählen_ \
Menü: Netz > Punkte neu ordnen (erweitert)…

Öffnet das [Fenster Punkte neu ordnen](#templates-reorder_window) für den einen ausgewählten Block, um zu wählen, entlang welcher Achsen x1 und x2 laufen.

**Braucht:** Einen Block und zwei verschiedene Achsen für x1 und x2.

## Geometrie

<a id="geometry-window"></a>
### Geometrie

_Die Geometrieoberflächen des Dictionarys, jede gezeigt oder verborgen_

Das Geometriefenster führt die Oberflächen der [Geometrie](glossary.md#glossary-geometry)-Einträge des Dictionarys auf: Formen wie Quader, Kugel, Zylinder oder Ebene, und Oberflächendateien. Jede Zeile sagt, woraus sie gelesen wurde, und hat einen eigenen Schalter, um sie in der Ansicht zu zeigen; [Geometrieoberflächen](#command-display-geometry) (`Alt+G`) zeigt oder verbirgt alle. Öffnen Sie das Fenster mit [Geometrie…](#command-display-geometry_window).

Eine Oberflächendatei wird dort gesucht, wo OpenFOAM 14 sie sucht: in `constant/geometry`, wenn dieser Ordner existiert, sonst in `constant/triSurface`. STL-Dateien, als Text oder binär, und OBJ-Dateien werden gelesen. Eine Datei, die nicht gefunden oder gelesen werden kann, wird mit dem Grund aufgeführt. Das Lesen geschieht im Hintergrund, sodass eine große Datei das Fenster nie aufhält, und es ändert das Dictionary nie.

"Datei importieren" fügt eine STEP-, STL- oder OBJ-Datei als neuen Eintrag `triSurface` hinzu: siehe [Geometrie importieren](#geometry-import_window).

Oberflächen werden durchscheinend gezeichnet. Auf sie projizierte Punkte, Kanten und Flächen werden dort gezeigt, wo blockMesh sie hinlegen wird, und das Verschiebewerkzeug fängt auf ihre Ecken, Kanten und Flächen, solange Ctrl gehalten wird.

<a id="geometry-import_window"></a>
### Geometrie importieren

_Liest eine STEP-, STL- oder OBJ-Datei und fügt sie der Geometrie des Dictionarys hinzu_

Kanten lassen sich auf [Geometrie](glossary.md#glossary-geometry) projizieren, und Punkte fangen darauf. *Datei > Geometrie importieren* liest eine Datei dafür; bis Sie auf Importieren klicken, zeigt die Ansicht ihre scharfen Kanten dort, wo sie sein wird.

**STL- und OBJ-Dateien** werden genommen, wie sie sind. Sie sagen nicht, in welcher Einheit sie gezeichnet wurden; wählen Sie sie also und vergleichen Sie die Größe mit der des echten Teils. Ist es eine andere als die des Dictionarys, bekommt der Eintrag ein `scale`; die Datei bleibt, wie sie ist.

**STEP-Dateien** enthalten exakte Formen, die blockMesh nicht lesen kann: Es projiziert auf Dreiecke. Sie werden deshalb in eine OBJ-Datei umgewandelt, die in den Case kommt; die STEP-Datei selbst kommt nicht hinein. "Größte Abweichung" sagt, wie weit die Dreiecke von den ursprünglichen Flächen entfernt sein dürfen. Für eine andere Feinheit importieren Sie die Datei noch einmal. Die Einheit ist die der Datei. Alle Körper einer Baugruppe sind an ihrem Platz, jeder eine Gruppe der OBJ-Datei, zusammen eine Geometrie. Lose Kurven, Zeichnungen und Farben werden nicht gelesen.

Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie findet. Überschrieben wird dort nie etwas.

**Braucht:** Die Datei der Oberfläche, ihre Einheit und einen freien Namen.

<a id="command-display-geometry"></a>
### Geometrieoberflächen

_Die Geometrieoberflächen zeigen oder verbergen_ \
Menü: Ansicht > Geometrieoberflächen · Tasten: `Alt+G`

Zeigt oder verbirgt die [Geometrie](glossary.md#glossary-geometry)-Oberflächen des Dictionarys. Welche Oberflächen gezeigt werden, wird im [Geometriefenster](#geometry-window) gewählt.

<a id="command-display-geometry_window"></a>
### Geometrie…

_Das Geometriefenster öffnen oder schließen: die Oberflächen, jede gezeigt oder verborgen_ \
Menü: Ansicht > Geometrie…

Öffnet oder schließt das [Geometriefenster](#geometry-window), das die Oberflächen der [Geometrie](glossary.md#glossary-geometry) des Dictionarys aufführt und jede zeigt oder verbirgt.

## Prüfungen und Meldungen

<a id="reports-window"></a>
### Meldungsleiste

_Was die Prüfungen fanden: Fehler, Warnungen und Hinweise_

Das Modell wird beim Bearbeiten geprüft, und die Meldungsleiste führt auf, was die Prüfungen fanden. [Fehler](glossary.md#glossary-report) sind das, woran blockMesh abbrechen würde, Warnungen das, was es annimmt, was aber wahrscheinlich ein schlechtes oder ungewolltes Netz ergäbe, und Hinweise sind nur Information. Die Zahlen in der Statusleiste öffnen die Leiste.

Die Prüfungen umfassen kaputte oder umgestülpte Blöcke, Zellanzahlen und Gradierungen, über die sich benachbarte Blöcke uneinig sind, Zellen, die zu schnell wachsen oder von einem Block zum nächsten in der Größe springen, Patch-Probleme, gekoppelte Patches, die nicht passen, und Kantenformen, die blockMesh nicht verwenden kann.

Klicken Sie auf eine Meldung, um ihr Element auszuwählen und in Sicht zu bringen. Die Schaltflächen oben zeigen oder verbergen jede Art von Meldung.

Meldungen verschwinden von selbst, sobald ihr Problem gelöst ist: Die Prüfungen laufen nach jeder Bearbeitung erneut, eine Meldung über ein Element verschwindet, wenn das Element weg ist, und ein fehlgeschlagenes Speichern wird vergessen, sobald das nächste gelingt. Das × vor einer Meldung (oder Gruppe) verwirft sie: Sie verlässt die Liste und die Zahlen in diesem Projekt und bleibt verworfen, wenn sie erneut gefunden wird, auch nach dem erneuten Öffnen des Projekts. Sobald das Problem gelöst ist, wird ihr Verwerfen vergessen, sodass sie wieder gezeigt wird, wenn sie zurückkommt. Verworfene anzeigen am Ende der Liste holt die verworfenen Meldungen zurück. Kurze Hinweise über das gerade Getane, etwa "Geöffnet …", erscheinen über der Ansicht; klicken Sie auf einen, um ihn zu schließen.

<a id="mesh_quality-window"></a>
### Netzqualität

_Was checkMesh zu diesem Netz sagen würde und wo die schlechtesten Zellen sind_

Netz > Netzqualität öffnet diesen Dialog. Er rechnet die Zellen so aus, wie blockMesh sie erzeugen würde, ohne OpenFOAM zu starten, und zeigt die Werte, die checkMesh für sie melden würde. Solange er offen ist, folgen die Werte jeder Änderung einen Moment später; blasse Werte sind die von vor der letzten Änderung.

Die [Nicht-Orthogonalität](glossary.md#glossary-non_orthogonality) sollte unter 70° bleiben, die [Schiefe](glossary.md#glossary-skewness) unter 4 und das [Seitenverhältnis](glossary.md#glossary-aspect_ratio) unter 1000, und jede Zelle braucht ein Volumen über null. Flächen zwischen 70° und 90° sind eine Warnung: checkMesh zählt sie, aber das Netz besteht. Das Seitenverhältnis fehlt, solange Zellen umgestülpt sind, denn für sie sagt es nichts aus. Die Zeile unter den Werten sagt, wie viele Prüfungen nicht bestanden sind.

Darunter stehen die zehn schlechtesten Zellen jenseits einer Grenze, einige je Wert, mit ihrem [Block](glossary.md#glossary-block) und ihrem Platz darin, gezählt ab 1 entlang der [Richtungen](glossary.md#glossary-block_direction) x1, x2 und x3. Ein Klick wählt den Block aus und bringt ihn ins Bild. Die Ansicht umrandet die Zellen: magenta für die Nicht-Orthogonalität, hellblau für die Schiefe, gelb für das Seitenverhältnis und rot für das Volumen; eine Zelle, die zu klein zum Sehen ist, hat einen Ring um sich. Umrandet werden je Wert bis zu 100 Zellen.

Ein Netz mit mehr als 5 Millionen Zellen wird nur auf Wunsch ausgerechnet. Die Prüfungen von checkMesh zur Topologie und zu Patches der Typen wedge und empty werden hier nicht gemacht, und Patches, die `mergePatchPairs` verbindet, sind so berücksichtigt, wie sie davor sind.

<a id="command-window-reports"></a>
### Meldungsleiste

_Die Meldungsleiste zeigen oder verbergen_ \
Menü: Ansicht > Meldungsleiste · Tasten: `F9`

Zeigt oder verbirgt die [Meldungsleiste](#reports-window).

<a id="command-mesh-quality"></a>
### Netzqualität…

_Den Dialog Netzqualität öffnen oder schließen: was checkMesh zu diesem Netz sagen würde_ \
Menü: Netz > Netzqualität…

Öffnet den [Dialog Netzqualität](#mesh_quality-window) oder schließt ihn, wenn er offen ist: Nicht-Orthogonalität, Schiefe, Seitenverhältnis und Volumen der Zellen, die blockMesh erzeugen würde, und wo die schlechtesten davon sind.

**Braucht:** Blöcke, deren Zellen zusammenpassen. Ein Netz mit mehr als 5 Millionen Zellen wird nur auf Wunsch ausgerechnet.

## Die Seitenleiste

<a id="side_panel-window"></a>
### Seitenleiste

_Die Legende, die Werkzeuge, der offene Dialog, Beziehungen und Sperren, das gewählte Element und das Inventar, neben der Ansicht_

Die Seitenleiste enthält, von oben: die [Legende](#legend-window) der Regionen und Patches; den Abschnitt Werkzeug, mit den Werkzeugen in Familien, je eine Zeile (Auswählen: Rahmen, Klick; Transformationsmodus: Geometrie, Bezugspunkt, ob eine Transformation die gewählten Punkte bewegt oder nur den Bezugspunkt, um den sie dreht und skaliert; Transformieren: Verschieben, Drehen, Skalieren; Form: Unterteilen, Extrudieren, Rotieren, die Blöcke bauen oder teilen und keinen Bezugspunkt brauchen; Muster: Spiegeln, Linear, Polar; Zuweisen: Patch, Region), den Auswahlmodus (Auto, Punkte, Linien, Flächen, Blöcke) und die Optionen des benutzten Werkzeugs (den [Werkzeugdialog](#tool_dialog-window), Unterteilen, die Zuweisen-Dialoge); den offenen Dialog (Extrudieren, Rotieren, Referenzgeometrie, Muster, Punkte zusammenführen, Trennen, Nicht-konforme Kopplungen, Kanten projizieren, Patch bearbeiten, Geometrie, Vorlagen, Punkte neu ordnen, Neue Patch-Gruppe) und [Beziehungen und Sperren](#relations-window); den Abschnitt Element; und das [Inventar](#inventory-window) des ganzen Modells, zugeklappt, bis Sie es öffnen. Verlauf und Einstellungen bleiben eigene Fenster. Sie scrollt als eine Spalte, sodass ein langer Dialog den Rest nach unten schiebt, statt das Modell zu verdecken. Ziehen Sie ihren Rand, um sie breiter oder schmaler zu machen.

Der Abschnitt Element zeigt das eine gewählte Element (Punkt, Kante, Fläche oder Block). Seine Maße nehmen eingegebene Werte sofort an, jeder ein Rückgängig-Schritt: die Position eines Punktes; die Region eines Blocks, die Position seines Punktes 0 und seine Längen entlang x1, x2 und x3 (eine eingegebene Länge verschiebt die fernen Ecken entlang der Kanten des Blocks); mit Tab in ein Feld zu gehen wählt seinen Wert aus. Auch ein einzeln gewählter Kontrollpunkt einer gekrümmten Kante zeigt seine Position, hier und in den Optionen des Werkzeugs Verschieben. Die Enden, der Mittelpunkt und die Länge einer Kante und die Mitte einer Fläche werden gezeigt. Darunter sitzt der Editor des Elements: der [Blockeditor](#edit_block-window), [Flächeneditor](#edit_face-window) oder [Kanteneditor](#edit_edge-window), für Zellen, Gradierung, den Patch einer Fläche und die Form einer Kante. Was Sie dort ändern, wartet, in der Ansicht in der Vorschau, bis Anwenden; Abbrechen, [Werkzeug verlassen](#command-tool-select) (`Escape`) oder die Wahl eines anderen Elements verwirft es. Darunter führt Besteht aus auf, woraus das Element gebaut ist (die Flächen, Kanten und Punkte eines Blocks), Teil von, wozu es gehört (die Kanten, Flächen, Blöcke, Patches und Regionen eines Punktes), und Neben die Blöcke, die eine Fläche mit einem Block teilen. Listen mit drei oder weniger Einträgen sind offen; die anderen öffnen sich auf Klick. Den Zeiger auf einem Eintrag ruhen zu lassen hebt ihn in der Ansicht hervor, ein Klick wählt ihn, und Shift mit Klick fügt ihn den gewählten Elementen hinzu. Mit mehreren gewählten Elementen bittet der Abschnitt, eines zu wählen. Öffnet sich ein Dialog, scrollt die Leiste ihn in Sicht.

Es wird jeweils ein Dialog gezeigt: Einen anderen zu öffnen schließt den bisherigen und verwirft seine Änderungen wie Abbrechen. Nur der Dialog Variablen bleibt neben den anderen offen, bis er geschlossen wird. Jeder Dialog hat denselben Rahmen: seinen Titel mit einem × zum Schließen, über einer Linie. Das × der Optionen eines Werkzeugs (Verschieben, Drehen, Skalieren, Unterteilen, Zuweisen) verlässt das Werkzeug, wie ein Klick auf seine leuchtende Schaltfläche; das × der anderen Dialoge schließt sie wie Abbrechen. Dialoge sitzen über dem Abschnitt Element.

Die Leiste sitzt auf der Seite der Ansicht gegenüber ihren Bedienelementen (Ansichtswürfel, Achsen und Werkzeuge): rechts, außer [Bedienelemente rechts](#command-window-controls_on_right) legt die Bedienelemente dorthin. [Seitenleiste](#command-window-side_panel) verbirgt sie; die Dialoge schweben dann als Fenster, und die Legende und der Werkzeugdialog liegen über der Ansicht.

<a id="inventory-window"></a>
### Inventar

_Jedes Element des Modells, nach Typ oder als Baum, und was in keinem Block ist_

Der Abschnitt Inventar unten in der Seitenleiste führt das ganze Modell auf, damit kein Element verloren geht. Er beginnt zugeklappt; klicken Sie auf seine Überschrift, um ihn zu öffnen. Seine erste Zeile zählt die Punkte, Kanten, Flächen und Blöcke; sind einige davon in keinem Block, sagt eine zweite Zeile, wie viele. blockMesh vernetzt nur Blöcke, also ist ein Punkt, eine Kante oder Fläche ohne Block entweder der Anfang von etwas noch nicht Fertigem (eine noch nicht extrudierte Fläche) oder übrig geblieben.

Nach Typ führt die Punkte, Kanten, Flächen, Blöcke, Patches und Regionen auf, jede in einer aufklappbaren Liste. Elemente ohne Block sind markiert, und die Überschrift ihrer Liste zählt sie.

Nach Hierarchie zeigt das Modell als Baum: Jede Region enthält ihre Blöcke, ein Block seine Flächen, eine Fläche ihre Kanten und eine Kante ihre zwei Punkte. Patches enthalten ihre Flächen ebenso. In keinem Block enthält die Punkte, Kanten und Flächen ohne Block.

Den Zeiger auf einem Eintrag ruhen zu lassen hebt ihn in der Ansicht hervor, ein Klick wählt ihn (der Abschnitt Element darüber zeigt ihn dann), und Shift mit Klick fügt ihn den gewählten Elementen hinzu oder nimmt ihn heraus. Gewählte Elemente sind in den Listen hervorgehoben. Der Abschnitt scrollt selbst, wenn die Listen lang sind.

<a id="command-window-side_panel"></a>
### Seitenleiste

_Die Seitenleiste zeigen oder verbergen_ \
Menü: Ansicht > Seitenleiste

Zeigt oder verbirgt die [Seitenleiste](#side_panel-window) neben der Ansicht, die den offenen Dialog und Beziehungen und Sperren enthält. Verborgen schweben diese als Fenster.

## Einstellungen

<a id="preferences-window"></a>
### Einstellungen

_Wie gui4blockMesh aussieht und arbeitet: Darstellung, Einheiten, Navigation, Tasten, Sprache_

Das Einstellungsfenster legt fest, wie gui4blockMesh aussieht und arbeitet. Jede Änderung gilt sofort. Öffnen Sie es mit [Einstellungen…](#command-edit-preferences) (`Ctrl+Comma`).

**Allgemein:** die Anzeigeeinheit, in der Sie sehen und eingeben, die Einheit, in der das Dictionary geschrieben wird, die signifikanten Stellen geschriebener Koordinaten, der OpenFOAM-Dialekt, die Sprache und wie viele Rückgängig-Schritte aufbewahrt werden. **Darstellung:** das Farbschema (dunkel, hell, oder wie das System eingestellt ist; dunkel und hell auch mit hohem Kontrast), die Größe der Gizmos, welche Seite der Ansicht die Bedienelemente trägt, und Ansichtswürfel und 3D-Gizmo. **Navigation:** die Mausbelegung, wie das Kreisen dreht, die Hochachse und animierte Ansichtswechsel. **Bearbeiten:** Flächen und Blöcke automatisch schließen, zusammenfallende Punkte zusammenführen, platzierte Punkte verankern, prüfen beim Ziehen, die Zellen eines neuen Blocks und was geschieht, wenn eine Bearbeitung [Beziehungen](glossary.md#glossary-relation) widerspricht. **Tasten:** die Tastenbelegung und die Tasten jedes Befehls.

Ihre Einstellungen gelten für jedes Projekt. Auf den Seiten Allgemein und Bearbeiten lässt sich ein Wert auch nur für das geöffnete Projekt setzen; er wird in gui4blockMeshs eigenen Aufzeichnungen zum Projekt unter `~/.gui4blockMesh` gehalten, nicht im Dictionary. Eine Marke neben jeder Zeile sagt, wessen Wert gilt. "Als Standard übernehmen" macht die Projektwerte einer Seite zu Ihren eigenen, und "Standardwerte verwenden" lässt das Projekt wieder Ihren folgen. Darstellung, Navigation und Tasten sind immer Ihre eigenen.

Solange es nicht exportierte Änderungen gibt, werden sie im auf der Seite Allgemein eingestellten Abstand automatisch gesichert, und noch einmal beim Schließen; siehe den [Wiederherstellungsdialog](#recovery-window).

<a id="command-edit-preferences"></a>
### Einstellungen…

_Die Einstellungen öffnen oder schließen: Darstellung, Einheiten, Tasten und Sprache_ \
Menü: Bearbeiten > Einstellungen… · Tasten: `Ctrl+Comma`

Öffnet oder schließt das [Einstellungsfenster](#preferences-window).

## Hilfe

<a id="command-help-show"></a>
### Hilfe zu dem, was unter dem Zeiger ist

_Die Dokumentation dessen zeigen, was unter dem Zeiger ist_ \
Menü: Hilfe > Hilfe zu dem, was unter dem Zeiger ist (nur Tasten) · Tasten: `F1`

Öffnet das Hilfefenster zu dem, was unter dem Zeiger ist: ein Feld, eine Schaltfläche, ein Menüeintrag, ein Fenster oder die Ansicht. Wo nichts mit Hilfe ist, öffnet es den Inhalt.

<a id="command-help-contents"></a>
### Hilfe-Inhalt

_Den Inhalt der Hilfe zeigen: das Glossar und jeden Befehl_ \
Menü: Hilfe > Hilfe-Inhalt

Öffnet das Hilfefenster mit seinem Inhalt: dem Glossar, den Erklärungen der Meldungen nach Familien und jedem Befehl, Menü für Menü.
