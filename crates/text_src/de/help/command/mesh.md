# Netzbefehle

## edit_element
tip: Das Ausgewählte im Abschnitt Element zeigen: einen Block, sonst eine Fläche, sonst eine Kante

Wählt das Ausgewählte und bringt den Abschnitt Element der
[[help::side_panel::WINDOW|Seitenleiste]] in Sicht, mit dem passenden Editor: dem
[[help::edit_block::WINDOW|Blockeditor]], wenn ein Block ausgewählt ist, sonst dem
[[help::edit_face::WINDOW|Flächeneditor]] für eine Fläche, sonst dem
[[help::edit_edge::WINDOW|Kanteneditor]] für eine Kante.

## edit_face
tip: Die ausgewählte Fläche im Abschnitt Element zeigen: Patch, Zellanzahlen und Gradierung
needs: Eine Fläche. Zerteilt sie ein früherer Schritt, bekommen alle Teile das Patch; ihre
  Zellen und Gradierungen brauchen den ganzen Block.

Wählt die ausgewählte [[help::glossary::FACE|Fläche]] und bringt den Abschnitt Element in
Sicht, mit dem [[help::edit_face::WINDOW|Flächeneditor]]: ihrem
[[help::glossary::PATCH|Patch]] und den Zellanzahlen und der Gradierung der zwei
Blockrichtungen, die in ihr liegen.

## edit_edge
tip: Die ausgewählte Kante im Abschnitt Element zeigen: ihre Form und Gradierung
needs: Eine Kante. Zerteilt sie ein früherer Schritt, bekommen alle Teile eine gerade oder
  projizierte Form; eine Kurve oder eine Gradierung braucht die ganze Kante.

Wählt die ausgewählte [[help::glossary::EDGE|Kante]] und bringt den Abschnitt Element in
Sicht, mit dem [[help::edit_edge::WINDOW|Kanteneditor]]: ihrer Form und ihrer
[[help::glossary::GRADING|Gradierung]].

## edge_straight
tip: Die gewählten Kanten wieder gerade machen
needs: Gewählte Kanten. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und
  mit allen Teilen von zuvor Zerteiltem.

Macht die gewählten Kanten wieder zu geraden Linien zwischen ihren zwei Punkten. Gerade ist
das, wovon blockMesh ausgeht, also fehlt eine gerade Kante in der Liste `edges`.

## edge_arc
tip: Die gewählten Kanten zu Bögen machen
needs: Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus,
  denn die Kurve galt der ganzen.

Macht jede gewählte [[help::glossary::EDGE|Kante]] zu einem `arc`: einem Teil eines Kreises
durch ihre zwei Punkte. Ein neuer Bogen wölbt sich von den Blöcken weg. Setzen Sie seinen
Radius, geben Sie ihn durch Winkel und Achse an, oder kehren Sie ihn im
[[help::edit_edge::WINDOW|Kanteneditor]] auf die andere Seite um. Um ihn in der Ansicht
umzuformen, verschieben Sie die Raute darauf mit [[help::command::transform::MOVE]]: mit
eingeschaltetem Werkzeug die Raute ziehen, oder sie wählen und die Verschiebung eingeben. Im
Auswahlwerkzeug schiebt ein Ziehen die Raute entlang des Bogens und lässt den Kreis, wie er
ist.

## edge_spline
tip: Die gewählten Kanten zu Splines durch Punkte entlang ihnen machen
needs: Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus,
  denn die Kurve galt der ganzen.

Macht jede gewählte Kante zu einem `spline`: einer glatten Kurve, die durch jeden ihrer
Punkte geht. Um ihn zu biegen, verschieben Sie die Rauten auf der gewählten Kante mit
[[help::command::transform::MOVE]]; im Auswahlwerkzeug schiebt ein Ziehen eine Raute
stattdessen entlang der Kurve. Punkte lassen sich auch im
[[help::edit_edge::WINDOW|Kanteneditor]] hinzufügen, entfernen und verteilen.

blockMesh schreibt ihn als Catmull-Rom-Spline.

## edge_polyline
tip: Die gewählten Kanten zu Polylinien durch Punkte entlang ihnen machen
needs: Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus,
  denn die Kurve galt der ganzen.

Macht jede gewählte Kante zu einer `polyLine`: geraden Stücken von Punkt zu Punkt. Die
Zellen folgen den Stücken, also hat eine Polylinie Ecken, wo ein Spline glatt wäre.
Bearbeiten Sie ihre Punkte wie die eines Splines.

## edge_bspline
tip: Die gewählten Kanten zu B-Splines nahe Punkten entlang ihnen machen
needs: Mindestens eine gewählte Kante. Der Schritt lässt eine zuvor zerteilte Kante aus,
  denn die Kurve galt der ganzen.

Macht jede gewählte Kante zu einem `BSpline`: einer glatten Kurve, die an den Punkten der
Kante beginnt und endet, aber nur nahe an den Punkten dazwischen vorbeigeht, die wie Griffe
an ihr ziehen. Bei denselben Punkten ist er glatter als ein Spline und weiter von ihnen
entfernt. Bearbeiten Sie seine Punkte wie die eines Splines.

## edge_project
tip: Die gewählten Kanten auf Geometrie projizieren, in einem Fenster gewählt
needs: Gewählte Kanten und eine oder zwei Geometrien. Der Schritt geht mit dem weiter, was
  von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

Öffnet das [[help::edge_shape::PROJECT_WINDOW|Fenster Kanten projizieren]], um die gewählten
Kanten der [[help::glossary::GEOMETRY|Geometrie]] folgen zu lassen: einer Oberfläche, der
Linie, wo sich zwei Oberflächen treffen, oder einer Kurve.

## edge_copy_shape
tip: Die Form der gewählten Kante an die passenden Kanten geben
needs: Eine gewählte Kante eines Blocks. Der Schritt braucht die ganze Kante.

Gibt die Form der gewählten Kante an die passenden Kanten: die anderen Kanten derselben
[[help::glossary::BLOCK_DIRECTION|Blockrichtung]], in jedem Block, der die Kante verwendet.
Die Form wird über die Blockseiten getragen, die die Kanten teilen, behält ihre Lage zur Linie
zwischen den Enden und wird auf die Länge jeder Kante skaliert. Ein durch eine gekrümmte
Kante gebogener Block ist dann entlang aller vier gleich gebogen.

## relations
tip: Das Fenster Beziehungen und Sperren öffnen oder schließen

Öffnet das [[help::relations::WINDOW|Fenster Beziehungen und Sperren]], oder schließt es,
wenn es offen ist: [[help::glossary::RELATION|Beziehungen]] zwischen den gewählten Punkten
und Kanten hinzufügen, sperren, verankern, und die Liste des Vorhandenen.

## lock
tip: Die gewählten Elemente an Ort und Stelle sperren
needs: Gewählte Punkte, Kanten, Flächen oder Blöcke. Der Schritt geht mit dem weiter, was
  von der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

Sperrt die gewählten Punkte, Kanten, Flächen und Blöcke an Ort und Stelle: Jeder Punkt behält
alle drei Koordinaten, und Kanten, Flächen und Blöcke drehen sich nicht. Ein
[[help::glossary::LOCK|gesperrtes]] Element bewegt sich nicht, weder durch Ihre eigenen
Bearbeitungen noch über eine Beziehung; eine Bearbeitung, die es bewegen würde, bekommt die
gesperrten Koordinaten zurückgesetzt. Um nur einige Achsen zu sperren, verwenden Sie die
Sperrzeile des [[help::relations::WINDOW|Fensters Beziehungen und Sperren]].

## unlock
tip: Die Sperren von den gewählten Elementen nehmen
needs: Gewählte Elemente. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist,
  und mit allen Teilen von zuvor Zerteiltem.

Nimmt die Sperren von den gewählten Elementen, sodass sie sich wieder bewegen können. Es ist
ein einzelner Schritt zum Rückgängigmachen.

## assign_patch
tip: Das Fenster Patch zuweisen für die ausgewählten Flächen öffnen oder schließen
needs: Gewählte äußere oder lose Flächen; Flächen zwischen zwei Blöcken werden ausgelassen.
  Ein neues Patch braucht einen freien Namen. Der Schritt geht mit dem weiter, was von der
  Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem. Er braucht das Patch, wenn
  ein früherer Schritt es erzeugt.

Öffnet das [[help::patch_editor::ASSIGN_PATCH_WINDOW|Fenster Patch zuweisen]], oder schließt
es, wenn es offen ist. Solange es offen ist, steht der Auswahlfilter auf Flächen, und die
gewählten Flächen lassen sich in einen [[help::glossary::PATCH|Patch]] legen oder aus ihrem
herausnehmen.

## assign_region
tip: Das Fenster Region zuweisen für die ausgewählten Blöcke öffnen oder schließen
needs: Gewählte Blöcke und den Namen der Region. Der Schritt geht mit dem weiter, was von
  der Auswahl übrig ist, und mit allen Teilen von zuvor Zerteiltem.

Öffnet das [[help::patch_editor::ASSIGN_REGION_WINDOW|Fenster Region zuweisen]], oder
schließt es, wenn es offen ist. Solange es offen ist, steht der Auswahlfilter auf Blöcke, und
die gewählten Blöcke lassen sich in eine [[help::glossary::CELL_ZONE|Region]] legen oder aus
ihrer herausnehmen.

## non_conformal_couples
tip: Das Fenster Nicht-konforme Kopplungen öffnen
needs: Zwei verschiedene Patches und einen freien Namen. Der Schritt braucht beide Patches.

Öffnet das [[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]], um Patches, deren
Flächen nicht übereinstimmen müssen, über createNonConformalCouples zu verbinden, nachdem
blockMesh gelaufen ist.

## mirror
tip: Die gewählten Blöcke an einer Ebene spiegeln
needs: Eine Auswahl und eine Ebene. Keine Kopie darf genau auf einem vorhandenen Block
  liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die
  Kante oder Referenz, von der die Ebene stammt.

Öffnet das [[help::replicate::WINDOW|Fenster Muster]], um die Auswahl an einer Ebene zu
spiegeln, als Kopie oder an Stelle des Originals.

## linear_pattern
tip: Die gewählten Blöcke entlang einer Richtung kopieren
needs: Eine Auswahl und eine Richtung. Keine Kopie darf genau auf einem vorhandenen Block
  liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist.

Öffnet das [[help::replicate::WINDOW|Fenster Muster]], um die Auswahl entlang einer Richtung
zu kopieren, in einem Abstand oder eine Instanz auseinander.

## polar_pattern
tip: Die gewählten Blöcke um eine Achse kopieren
needs: Eine Auswahl und eine Achse. Keine Kopie darf genau auf einem vorhandenen Block
  liegen. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, braucht aber die
  Kante oder Referenzachse, um die er läuft.

Öffnet das [[help::replicate::WINDOW|Fenster Muster]], um die Auswahl um eine Achse zu
kopieren, in einem Winkel auseinander oder ganz herum.

## merge_points
tip: Das Fenster Punkte zusammenführen öffnen, um nahe beieinander liegende Punkte zu vereinen
needs: Zwei oder mehr Punkte, nahe genug beieinander, wenn Sie nach Abstand zusammenführen.
  Kein Block darf weiter als zu einem Keil zusammenfallen. Der Schritt geht weiter, solange
  zwei der Punkte übrig sind.

Öffnet das [[help::merge_points::WINDOW|Fenster Punkte zusammenführen]], um die ausgewählten
Punkte zu einem zu vereinen, oder nur die, die näher als eine Toleranz liegen.

## subdivide
tip: Das Werkzeug Unterteilen ein- oder ausschalten: einen Ring von Blöcken in zwei schneiden
needs: Eine Kante eines Blocks. Ihr Ring muss durch jeden Block weiterlaufen, den er trifft,
  und darf keinen zweimal schneiden. Der Schritt braucht die ganze Kante.

Schaltet das [[help::subdivide::WINDOW|Werkzeug Unterteilen]] ein oder aus. Solange es an ist,
zeigt das Zeigen auf eine Blockkante den Ring, den ein Schnitt erzeugen würde; ein Klick oder
ein Ziehen schneidet die Blöcke dort in zwei.

## join_blocks
tip: Die zwei gewählten Blöcke zu einem verbinden
needs: Zwei Blöcke mit einer gemeinsamen Fläche mit vier Ecken, in derselben Region, mit
  Seitenflächen in denselben Patches, die einen richtigen Block ergeben. Der Schritt braucht
  beide Blöcke.

Verbindet die zwei gewählten [[help::glossary::BLOCK|Blöcke]] zu einem, wenn sie eine Fläche
teilen, deren Punkte zu nichts anderem gehören: Die Zellen addieren sich, die Gradierung der
verbundenen Kanten wird zu zwei [[help::glossary::GRADING_SEGMENT|Segmenten]], und die
Seitenflächen verbinden sich. Es macht einen mit [[help::command::mesh::SUBDIVIDE]]
ausgeführten Schnitt rückgängig.

## split
tip: Das Netz entlang einer Ebene in ein Paar zusammenfallender Patches trennen
needs: Eine Ebene, die jeden Block, den sie trifft, in vier Kanten einer Richtung schneidet,
  mit Blöcken auf beiden Seiten, und zwei freie Patchnamen. Der Schritt schneidet, was die
  Ebene dann trifft.

Öffnet das [[help::split::WINDOW|Fenster Trennen]], um das Netz entlang einer Ebene in zwei
Seiten mit einem Patch-Paar dazwischen zu schneiden.

## templates
tip: Das Fenster Vorlagen öffnen, um ein fertiges Netz hinzuzufügen
needs: Einen Ort, an dem kein Block der Vorlage genau auf einem vorhandenen liegt.

Öffnet das [[help::templates::WINDOW|Fenster Vorlagen]], um ein
[[help::glossary::TEMPLATE|fertiges Netz]] aus ein paar Maßen hinzuzufügen.

## reorder_vertices
tip: Die Ecken der ausgewählten Blöcke neu ordnen: richtig herum, Richtungen nahe +X, +Y, +Z
needs: Gewählte Blöcke. Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und
  mit allen Teilen von zuvor Zerteiltem.

Ordnet die Ecken jedes ausgewählten [[help::glossary::BLOCK|Blocks]] neu, gewählt oder mit
allen Ecken ausgewählt: Umgestülpte Blöcke werden richtig herum gedreht, und die
[[help::glossary::BLOCK_DIRECTION|Richtungen]] x1, x2 und x3 laufen so nah an +X, +Y und +Z,
wie jeder Block es zulässt. Nichts bewegt sich, und Zellanzahlen und Gradierung gehen mit
ihren Richtungen. Es ist ein einzelner Schritt zum Rückgängigmachen.

## reorder_vertices_advanced
tip: Das Fenster Punkte neu ordnen für den ausgewählten Block öffnen, um die Reihenfolge zu wählen
needs: Einen Block und zwei verschiedene Achsen für x1 und x2.

Öffnet das [[help::templates::REORDER_WINDOW|Fenster Punkte neu ordnen]] für den einen
ausgewählten Block, um zu wählen, entlang welcher Achsen x1 und x2 laufen.

## reference_geometry
tip: Aus dem Gewählten eine Referenzebene oder -achse machen: versetzt, im Winkel, durch Punkte und mehr
needs: Gewählte Punkte, Kanten, Flächen oder Referenzen, die auf dem gewählten Weg eine
  Ebene oder Achse ergeben, und einen freien Namen. Der Schritt braucht sie alle, und die
  Ebene oder Achse folgt ihnen.

Öffnet den [[help::references::WINDOW|Dialog Referenzgeometrie]]: eine Ebene oder Achse aus
den gewählten Punkten, Kanten, Flächen und Referenzgeometrien, so wie SolidWorks sie macht.

## snap_to_plane
tip: Die gewählten Punkte gerade auf die gewählte Referenzebene oder die Arbeitsebene verschieben
needs: Gewählte Punkte und eine gewählte Referenzebene oder eine Arbeitsebene. Der Schritt
  geht mit den übrigen Punkten weiter, braucht aber die Referenzebene.

Verschiebt jeden gewählten Punkt (auch die Ecken gewählter Kanten, Flächen und Blöcke)
gerade auf die gewählte [[help::references::WINDOW|Referenzebene]], oder, ohne Wahl, auf die
Arbeitsebene: jeden an seine nächste Stelle darauf, die Kurven daran folgen, als ein
Rückgängig-Schritt. Punkte, die schon auf der Ebene liegen, bleiben.
[[help::command::mesh::LOCK_TO_PLANE]] hält sie außerdem dort.

## lock_to_plane
tip: Die gewählten Punkte auf die Referenzebene fangen und darauf halten, auch wenn sie sich bewegt
needs: Gewählte Punkte und eine Referenzebene. Der Schritt geht mit den übrigen Punkten
  weiter, braucht aber die Ebene.

Tut, was [[help::command::mesh::SNAP_TO_PLANE]] tut, und fügt die Beziehung Auf einer Ebene
hinzu: Die [[help::relations::WINDOW|Beziehungen]] halten die Punkte bei späteren
Bearbeitungen auf dieser Referenzebene, und die Ebene zu verschieben oder zu drehen nimmt sie
mit. Es braucht eine Referenzebene (gewählt, oder die Arbeitsebene); die Weltebenen sind keine
Referenz. Die Beziehung steht mit den anderen in der Liste und wird entfernt, wenn die Ebene
gelöscht wird.

## variables
tip: Zahlen und Ausdrücke benennen, die in jedem Zahlenfeld verwendet werden können
needs: Namen aus Buchstaben, Ziffern und `_` und Ausdrücke, die sich ausrechnen lassen. Eine
  Variable, die ein Schritt benutzt, lässt sich nicht entfernen.

Öffnet den [[help::variables::WINDOW|Dialog Variablen]]: Namen mit Zahlen oder Ausdrücken,
oben in das blockMeshDict geschrieben und in den Feldern verwendet, die eine Zahl enthalten.

## quality
tip: Den Dialog Netzqualität öffnen oder schließen: was checkMesh zu diesem Netz sagen würde
needs: Blöcke, deren Zellen zusammenpassen. Ein Netz mit mehr als 5 Millionen Zellen wird nur
  auf Wunsch ausgerechnet.

Öffnet den [[help::mesh_quality::WINDOW|Dialog Netzqualität]] oder schließt ihn, wenn er offen
ist: Nicht-Orthogonalität, Schiefe, Seitenverhältnis und Volumen der Zellen, die blockMesh
erzeugen würde, und wo die schlechtesten davon sind.
