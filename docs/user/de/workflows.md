# Arbeitsabläufe

_Last changed: 2026-12-26_

Vorschläge für den Weg durch häufige Aufgaben. Neu im Programm? Beginnen Sie mit dem
[ersten Tutorial](tutorials/1-backward-step.md) oder suchen Sie sich ein anderes der
[Tutorials](tutorials/README.md) aus. Die Tasten sind die der Standard-Tastenbelegung; jeder
Befehl steht auch in den Menüs. [Werkzeuge](tools.md) beschreibt jedes Werkzeug ausführlich. Die
Bilder nimmt das Programm selbst auf, an den Dictionarys seiner Tests.

## Ein einfaches Netz erstellen

Ein Kanal von Grund auf: zwei Blöcke, ein Ende schmaler, die Zellen zu den Wänden hin verfeinert,
drei Patches, für blockMesh exportiert.

1. **Ein neues Dictionary.** `Ctrl+N` (Datei > Neues blockMeshDict…) fragt, wohin es geschrieben
   werden soll, etwa als `system/blockMeshDict` eines neuen Case-Ordners.

   ![Der Dateidialog für ein neues Dictionary](../images/de/workflow/basic-01-new.png)

2. **Es öffnet sich leer.** Die Meldungen erinnern daran, dass blockMesh mindestens einen Block
   braucht.

   ![Ein leeres Dictionary mit seiner einen Meldung](../images/de/workflow/basic-02-empty.png)

3. **Der erste Block.** Schauen Sie von vorn darauf (`Alt+1`), zeigen Sie dorthin, wo der Block sein
   soll, und drücken Sie `Alt+B`, ohne dass etwas gewählt ist. Der Quader erscheint unter dem Zeiger,
   und rechts öffnet sich sein Schritt mit den Ecken und Zellanzahlen. Jeder Schritt ab jetzt steht
   links in der Liste.

   ![Ein neuer Quader und sein Schritt](../images/de/workflow/basic-03-box.png)

4. **Extrudieren.** Drücken Sie `3` für den Flächenfilter, klicken Sie auf die Fläche, aus der es
   weitergehen soll, und drücken Sie `E`. Ein neuer Block wächst aus ihr heraus; geben Sie seine Länge
   rechts im Schritt als Tiefe ein.

   ![Der zweite Block, aus dem ersten extrudiert](../images/de/workflow/basic-04-extrude.png)

5. **In Form bringen.** Wählen Sie die vier Punkte am Auslass (`1` für den Punktfilter, `Shift` +
   Klick, oder die Rahmenauswahl mit `B`), drücken Sie `S` zum Skalieren, `Tab` für den Dialog des
   Werkzeugs, und geben Sie `0.6` für y ein. Das Ende wird auf 60 % schmaler. Verschieben (`M`) und
   Drehen (`R`) gehen genauso; `X`, `Y` und `Z` legen auf eine Achse fest, und `Ctrl` beim Ziehen
   fängt auf Punkten, dem Raster oder Geometrie.

   ![Das Auslassende, in y skaliert](../images/de/workflow/basic-05-taper.png)

6. **Einen Block schneiden.** Unterteilen (`Ctrl+R`): Zeigen Sie auf eine Kante des Blocks, und ein
   Ring zeigt, wo der Schnitt durch ihn und seine Nachbarn geht. Klicken Sie, um dort zu schneiden,
   oder ziehen Sie mit gedrückter Taste die Kante entlang.

   ![Der Ring von Unterteilen am ersten Block](../images/de/workflow/basic-06-subdivide.png)

   Mit den Zellunterteilungen (`F4`) sehen Sie die Zellen, wie blockMesh sie machen wird.

   ![Der Schnitt, mit den Zellunterteilungen](../images/de/workflow/basic-07-cut.png)

7. **Zu den Wänden hin verfeinern.** Wählen Sie einen Block und drücken Sie `F2`. Wählen Sie für die
   Richtung quer zum Kanal "Segmente", geben Sie die Größe der ersten Zelle ein und klicken Sie
   "beide": Die Zellen wachsen von beiden Wänden zur Mitte hin. Die Änderung geht auf jeden Block
   über, der eine Kante teilt, sodass die Nachbarn weiter zusammenpassen.

   ![Segmente mit Gradierung zu beiden Wänden](../images/de/workflow/basic-08-grade.png)

8. **Patches.** Wählen Sie die Einlassfläche und drücken Sie `P`. Wählen Sie "Neuer Patch…", geben Sie
   seinen Namen und Typ ein, und Zuweisen (`Enter`). Machen Sie dasselbe für den Auslass, und für die
   Seitenflächen mit einem Patch vom Typ `wall`.

   ![Die Einlassfläche und das Fenster Patch zuweisen](../images/de/workflow/basic-09-assign.png)

   Flächen, die Sie auslassen, kommen in den Standard-Patch; die Legende führt ihn mit seiner Anzahl
   auf, sodass nichts aus Versehen fehlt.

   ![Einlass, Auslass und Wände in der Legende](../images/de/workflow/basic-10-patches.png)

9. **Prüfen.** Öffnen Sie die Meldungsleiste (`F9`). Hier springt die Zellgröße von den kurzen Blöcken
   zum langen; die Warnung nennt die Blöcke und den Punkt und sagt, was hilft.

   ![Eine Warnung vor einem Sprung in der Zellgröße](../images/de/workflow/basic-11-check.png)

   Wählen Sie den langen Block, drücken Sie `F2` und geben Sie ihm den Kanal entlang mehr Zellen (40
   statt 10), damit sie zu denen der kurzen Blöcke passen.

   ![Mehr Zellen den Kanal entlang in Block bearbeiten](../images/de/workflow/basic-12-fix.png)

10. **Exportieren** (`Ctrl+E`). Der Dialog zeigt die Zusammenfassung der Prüfung, bevor er schreibt;
    eine vorhandene Datei bleibt als `blockMeshDict.gui4blockMesh.bak` erhalten. Führen Sie dann
    `blockMesh` im Case aus.

    ![Der Exportdialog, ohne Meldungen](../images/de/workflow/basic-13-export.png)

Um später etwas zu ändern, klicken Sie links auf den Schritt und geben einen anderen Wert ein: Die
Schritte danach werden neu ausgeführt. Mit einem Rechtsklick unterdrücken Sie einen Schritt.

## Ein vorhandenes Dictionary prüfen und reparieren

1. Öffnen Sie den Case-Ordner (`Ctrl+Shift+O`) oder das Dictionary (`Ctrl+O`). Hat ein Case mehrere
   Dictionarys (Regionen), fragt das Programm, welches.

   ![Die Auswahl unter den Dictionarys eines Cases](../images/de/workflow/check-01-choose-dictionary.png)

2. Öffnen Sie die Meldungsleiste (`F9`). Bei einem Fehler würde blockMesh abbrechen; beheben Sie
   Fehler zuerst.

   ![Ein Fehler in der Meldungsleiste](../images/de/workflow/check-02-reports.png)

3. Klicken Sie auf eine Meldung, um ihr Element auszuwählen und in die Ansicht zu holen.

   ![Der Block der Meldung, gewählt und in der Ansicht](../images/de/workflow/check-03-report-selected.png)

4. Beheben Sie das Problem im passenden Editor: Wählen Sie das Element und drücken Sie `F2` (Block,
   Fläche oder Kante bearbeiten) für Zellanzahlen, Gradierung und Patches. Hier geben zwei Blöcke
   ihrer gemeinsamen Kante 14 und 10 Zellen; mit 14 Zellen für den gewählten Block in dieser Richtung
   sind sie sich einig, und Anwenden gibt die Anzahl an die Blöcke in dieser Richtung weiter.

   ![Die Zellanzahl, in Block bearbeiten angeglichen](../images/de/workflow/check-04-fix-cells.png)

5. Schalten Sie die Zellunterteilungen ein (`F4`), um die Zellen zu sehen, und gehen Sie den Warnungen
   vor Zellen nach, die zu schnell wachsen oder zwischen Blöcken in der Größe springen. Die
   Meldungsleiste ist jetzt leer.

   ![Die Zellunterteilungen, und nichts mehr zu melden](../images/de/workflow/check-05-divisions.png)

6. Exportieren Sie (`Ctrl+E`). Die vorige Datei bleibt als `blockMeshDict.gui4blockMesh.bak` erhalten.

   ![Der Exportdialog, ohne Meldungen](../images/de/workflow/check-06-export.png)

## Mit einer Vorlage anfangen

1. Wählen Sie auf dem Startbildschirm "Neu aus einer Vorlage…", oder, wenn ein Dictionary geöffnet
   ist, Netz > Vorlagen….
2. Wählen Sie eine Vorlage (Quader, Kanal, O-Grid, rotationssymmetrischer Keil), geben Sie ihre Maße
   ein und bestimmen Sie, wohin sie kommt.

   ![Das Fenster Vorlagen](../images/de/workflow/template-01-window.png)

   Die Vorlage bringt ihre Patches mit.

   ![Ein Quader aus den Vorlagen](../images/de/workflow/template-02-inserted.png)

3. Passen Sie Zellanzahlen und Gradierung mit `F2` an einem Block an; eine Änderung geht auf jeden
   Block über, der eine Kante mit ihm teilt, sodass Nachbarn immer zusammenpassen.

   ![Mehr Zellen den Quader entlang in Block bearbeiten](../images/de/workflow/template-03-edit-block.png)

4. Benennen Sie die Patches um oder ändern Sie ihren Typ in der Legende (Rechtsklick auf einen Patch).

   ![Das Menü des Patches walls in der Legende](../images/de/workflow/template-04-patch-menu.png)

5. Exportieren Sie.

## Gekrümmte und projizierte Kanten

1. Wählen Sie eine Kante (`2` für den Linienfilter) und dann Netz > Kantenform > Bogen oder Spline,
   oder klicken Sie mit der rechten Taste auf die Kante.

   ![Das Menü einer Kante](../images/de/workflow/edges-01-menu.png)

2. Eine gekrümmte Kante zeigt an ihren Punkten Rauten. Wählen Sie eine und verschieben Sie sie mit `M`
   (oder geben Sie ihren Ort in Kante bearbeiten ein, `F2`); eine Raute zu ziehen schiebt sie die Kante
   entlang.

   ![Ein Spline, geformt mit seinem mittleren Punkt](../images/de/workflow/edges-02-spline.png)

3. "Auch die passenden Kanten" in Kante bearbeiten gibt den anderen Kanten dieser Blockrichtung
   dieselbe Form (konzentrische Bögen bleiben konzentrisch).

   ![Ein Bogen in Kante bearbeiten, für die passenden Kanten](../images/de/workflow/edges-03-arc-to-matching.png)

   ![Der Bogen an allen vier Kanten der Richtung](../images/de/workflow/edges-04-arcs-matched.png)

4. Kanten lassen sich auch auf Geometrie projizieren. Fügen Sie Geometrie hinzu (Ansicht > Geometrie…
   führt sie auf und nimmt eine STL- oder OBJ-Datei hinzu) und projizieren Sie Kanten darauf mit Netz >
   Kantenform > Auf Geometrie projizieren…. Projizierte Kanten, und projizierte Punkte und Flächen, die
   schon im Dictionary stehen, werden dort gezeichnet, wo blockMesh sie hinlegen wird. In diesem
   Beispiel ist eine Kugel, gezeigt im Röntgenmodus:

   ![Das Fenster Geometrie](../images/de/workflow/edges-05-geometry.png)

   ![Eine Kante nahe der Kugel, im Fenster Kanten projizieren](../images/de/workflow/edges-06-project.png)

   ![Eine Kante, auf die Kugel projiziert](../images/de/workflow/edges-07-projected.png)

## Periodische und gekoppelte Patches

1. Wählen Sie die Flächen der einen Seite und weisen Sie sie einem Patch zu, dann die der anderen
   Seite.

   ![Die Flächen einer Seite, gewählt für ihren Patch](../images/de/workflow/periodic-01-assign.png)

2. Klicken Sie mit der rechten Taste auf den Patch in der Legende, dann Patch bearbeiten…, und stellen
   Sie den Typ auf `cyclic`.

   ![Das Menü des Patches in der Legende](../images/de/workflow/periodic-02-patch-menu.png)

3. Wählen Sie den Nachbarpatch und klicken Sie "Aus der Geometrie ermitteln", um die Transformation
   auszufüllen; lassen Sie "Beide Seiten koppeln" angehakt, damit der Nachbar passend eingestellt wird.

   ![Ein cyclic-Patch im Patch-Editor](../images/de/workflow/periodic-03-cyclic.png)

4. Die Prüfung meldet es, wenn die zwei Seiten nicht so zusammenpassen, wie OpenFOAM 14 es verlangt.
   Hier schlägt sie fehl, weil ein Punkt der einen Seite verschoben wurde: Die Drehung um die Achse
   bringt die eine Seite nicht mehr auf die andere.

   ![Zwei cyclic-Seiten, die nicht mehr zusammenpassen](../images/de/workflow/periodic-04-mismatch.png)

Für Patches, deren Flächen nicht eins zu eins zusammenpassen, nehmen Sie eine nicht-konforme Kopplung
(Netz > Nicht-konforme Kopplungen…). Mehr steht in [Coupled patches](../../coupled-patches.md)
(Notizen für Entwickler, auf Englisch).

![Das Fenster Nicht-konforme Kopplungen](../images/de/workflow/periodic-05-couples.png)

## Genaue Geometrie mit Beziehungen

1. Öffnen Sie Netz > Beziehungen > Beziehungen und Sperren….
2. Wählen Sie Kanten oder Punkte; das Fenster bietet die Beziehungen an, die zu ihnen passen: entlang
   einer Achse, parallel, senkrecht, gleiche Länge, feste Länge, konzentrisch, tangential, Mittelpunkt,
   symmetrisch und mehr.

   ![Das Fenster Beziehungen und Sperren mit zwei parallelen Kanten](../images/de/workflow/relations-01-window.png)

3. Das zuerst gewählte Element bleibt, wo es ist; die anderen folgen. Tauschen dreht das um.
4. Sperren Sie Elemente an ihrem Ort, oder verankern Sie Punkte: Punkte, die Sie eingeben oder auf
   etwas fangen, werden von selbst verankert, sodass Beziehungen sie nie bewegen.
5. Von da an hält jede Bearbeitung die Beziehungen und Sperren ein, oder sie wird mit einer Erklärung
   abgelehnt.

   ![Ein gesperrter Punkt lässt sich nicht verschieben, mit dem Grund dafür](../images/de/workflow/relations-02-refused.png)

   Unter Einstellungen > Bearbeiten können Sie stattdessen erlauben, dass eine Bearbeitung die
   Beziehungen aufhebt, denen sie widerspricht, immer oder solange `Alt` gehalten wird.

   ![Die Seite Bearbeiten der Einstellungen](../images/de/workflow/relations-03-preferences.png)
