# Glossar

_Erzeugt für gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

Die Begriffe, die das Programm und seine Hilfe verwenden, alphabetisch.

<a id="glossary-anchor"></a>
## Anker

_Ein Punkt, den Beziehungen nie bewegen; nur Sie tun das_

Beziehungen bewegen Folgende, um sich erfüllt zu halten, aber nie einen verankerten Punkt. Punkte, die Sie eingeben oder auf etwas fangen, werden von selbst verankert, damit eine Beziehung sie nicht von dort wegzieht, wo Sie sie hingesetzt haben; die Seite Bearbeiten der [Einstellungen](reference.md#preferences-window) kann das ausschalten.

Anders als eine [Sperre](#glossary-lock) hält ein Anker Ihre eigenen Bearbeitungen nicht auf.

<a id="glossary-relation"></a>
## Beziehung

_Eine Regel zwischen Punkten und Kanten, die jede Bearbeitung erfüllt hält, wie in einer CAD-Skizze_

Eine Beziehung bindet Punkte und Kanten aneinander: parallel, senkrecht, gleiche Länge, tangential, konzentrisch und andere. Das erste gewählte Element ist die Referenz, die bleibt; die anderen folgen ihr. Jede Bearbeitung hält alle Beziehungen erfüllt, oder wird mit dem Grund abgelehnt.

Beziehungen gehören nicht zu OpenFOAM. gui4blockMesh schreibt sie als Kommentare in das blockMeshDict, sodass sie beim erneuten Öffnen der Datei zurückkommen.

<a id="glossary-block"></a>
## Block

_Ein Hexaeder aus acht Punkten, das blockMesh mit Zellen füllt_

Ein Block wird als `hex` geschrieben, gefolgt von seinen acht Punkten, einem optionalen [Regionsnamen](#glossary-cell_zone), den [Zellanzahlen](#glossary-cell_count) in seinen drei Richtungen und seiner [Gradierung](#glossary-grading).

Die Reihenfolge der Punkte legt die Richtungen des Blocks fest. Die Punkte 0 bis 3 sind die untere Fläche und 4 bis 7 die obere, beide im selben Umlaufsinn. Die erste Richtung läuft von Punkt 0 nach 1, die zweite von 0 nach 3, die dritte von 0 nach 4. Die drei Richtungen müssen ein rechtshändiges System bilden. Ein Block, dessen Flächen nach innen zeigen, ist umgestülpt, und blockMesh bricht daran ab.

Blöcke, die sich berühren, müssen ihre Punkte teilen. Übereinanderliegende Flächen mit verschiedenen Punkten sind nicht verbunden: Sie bleiben zwei Flächen des Randes.

<a id="glossary-blockmeshdict"></a>
## blockMeshDict

_Das Dictionary, das blockMesh liest, um das Netz zu bauen_

Das blockMeshDict beschreibt das Netz als wenige große Blöcke. blockMesh füllt jeden Block mit Zellen und schreibt das Netz nach `constant/polyMesh`. Es liegt in `system/blockMeshDict`, oder in `system/<region>/blockMeshDict` für eine [Netzregion](#glossary-mesh_region) eines Mehrregionen-Case.

gui4blockMesh liest das Dictionary, lässt Sie es durch Zeigen und Klicken ändern und schreibt es zurück. Kommentare, die mit `// gui4blockMesh` beginnen, halten fest, wofür OpenFOAM kein Schlüsselwort hat, etwa [Beziehungen](#glossary-relation). blockMesh übergeht sie.

<a id="glossary-block_direction"></a>
## Blockrichtung

_Eine der drei Richtungen eines Blocks, festgelegt durch die Reihenfolge seiner Punkte_

Jeder Block hat drei eigene Richtungen: von seinem Punkt 0 zu Punkt 1, von 0 zu 3 und von 0 zu 4. Sie müssen nicht mit x, y und z übereinstimmen, und benachbarte Blöcke können sie anders nummerieren.

[Zellanzahlen](#glossary-cell_count) und [Gradierung](#glossary-grading) gehören zu einer Richtung. Benachbarte Blöcke müssen entlang jeder gemeinsamen Kante übereinstimmen, also läuft eine Änderung durch alle Blöcke weiter, die entlang dieser Richtung verbunden sind.

<a id="glossary-expansion_ratio"></a>
## Expansionsverhältnis

_Die Größe der letzten Zelle entlang einer Kante über der Größe der ersten_

Ein Expansionsverhältnis von 1 ergibt gleich große Zellen. Ein Verhältnis von 5 macht die letzte Zelle fünfmal so lang wie die erste, und ein Verhältnis von 0.2 das Gegenteil. Die Zellen dazwischen wachsen von einer zur nächsten um denselben Faktor.

"Erste" und "letzte" folgen der [Blockrichtung](#glossary-block_direction) der Kante: von Punkt 0 zu Punkt 1, 3 oder 4.

Im Dictionary muss das Verhältnis eine positive Zahl sein. In gui4blockMesh können Sie für den Kehrwert eine negative Zahl eingeben: -5 wird als 0.2 geschrieben.

<a id="glossary-face"></a>
## Fläche

_Vier Punkte eines Blocks; auf dem Rand gehört sie zu einem Patch_

Eine Fläche ist eine Seite eines Blocks. Flächen zwischen zwei Blöcken liegen im Netz. Flächen mit einem Block nur auf einer Seite bilden den Rand, und jede von ihnen gehört zu einem [Patch](#glossary-patch). Flächen, die kein Patch nennt, kommen zum [Standard-Patch](#glossary-default_patch).

Eine Fläche kann auch auf [Geometrie](#glossary-geometry) projiziert werden, sodass ihre inneren Punkte auf einer gekrümmten Oberfläche liegen.

<a id="glossary-degrees_of_freedom"></a>
## Freiheitsgrade

_Wie weit sich Punkte noch bewegen können, ohne eine Beziehung oder Sperre zu brechen_

Jeder Punkt kann sich in drei Richtungen bewegen. Jede [Beziehung](#glossary-relation) und [Sperre](#glossary-lock) nimmt einige davon weg. Was übrig bleibt, wird als Freiheitsgrade gezeigt.

Ein Teil ist voll bestimmt, wenn eine Kette von Beziehungen von ihm zu einer Sperre oder einem [verankerten](#glossary-anchor) Punkt zurückführt.

<a id="glossary-coupled_patch"></a>
## Gekoppelter Patch

_Ein Patch, der Werte von einem anderen Patch nimmt: cyclic, mapped, oder eine nicht-konforme Kopplung_

Gekoppelte Patches verbinden zwei Teile des Randes. `cyclic`-Patches paaren ihre Flächen eins zu eins, mit einer Transformation wie einer Drehung oder Verschiebung zwischen ihnen. Mapped-Patches (`mapped`, `mappedWall`, `mappedInternal`, `mappedExtrudedWall`) nehmen Werte von einem anderen Patch oder einer anderen Region, auch über eine Netzregionsgrenze hinweg.

Wo die Flächen der zwei Seiten nicht übereinstimmen, verbindet OpenFOAM 14 sie nach blockMesh mit createNonConformalCouples. gui4blockMesh schreibt dessen Dictionary neben das blockMeshDict.

<a id="glossary-geometry"></a>
## Geometrie

_Oberflächen, auf die Punkte, Kanten und Flächen projiziert werden können_

Der Eintrag `geometry` nennt Oberflächen: einfache Formen wie Quader, Kugel, Zylinder oder Ebene, oder Oberflächendateien wie STL und OBJ. Ein als projiziert markierter [Punkt](#glossary-point), eine [Kante](#glossary-edge) oder [Fläche](#glossary-face) wird auf sie verschoben, wenn blockMesh das Netz baut. Eine Kante kann auch der Linie folgen, wo sich zwei Oberflächen treffen.

Nur die projizierten Elemente folgen der Oberfläche. Alles andere bleibt, wo die Punkte es hinlegen.

<a id="glossary-grading"></a>
## Gradierung

_Wie die Zellen entlang einer Kante verteilt sind: gleichmäßig, oder zu einem Ende hin wachsend_

Ohne Gradierung sind alle Zellen entlang einer Kante gleich groß. Gradierung lässt sie von einem Ende zum anderen wachsen oder schrumpfen, sodass Zellen klein sein können, wo sich die Strömung schnell ändert, etwa nahe einer Wand, und anderswo größer.

Die Gradierung jeder Kante ist ein [Expansionsverhältnis](#glossary-expansion_ratio), oder eine Liste von [Segmenten](#glossary-grading_segment), die jedes ihr eigenes haben. Ein Block schreibt seine Gradierung als [simpleGrading oder edgeGrading](#glossary-simple_edge_grading).

<a id="glossary-grading_segment"></a>
## Gradierungssegment

_Ein Teil einer Kante mit eigenem Anteil an der Länge, an den Zellen und eigenem Verhältnis_

Ein Segment wird als drei Zahlen geschrieben: sein Anteil an der Länge, sein Anteil an den Zellen und sein [Expansionsverhältnis](#glossary-expansion_ratio). Segmente lassen eine Kante etwa an beiden Enden kleine Zellen und einen gleichmäßigen Kern haben.

blockMesh skaliert die Längenanteile und die Zellanteile so, dass jede auf 1 summiert. Die Zahl der Zellen eines Segments ist sein Zellanteil, gerundet. Das Segment mit dem größten Anteil bekommt, was von der Rundung übrig bleibt.

Hat die Kante weniger Zellen als Segmente, übergeht blockMesh die Segmente und verteilt die Zellen gleichmäßig.

<a id="glossary-edge"></a>
## Kante

_Die Linie zwischen zwei Punkten eines Blocks: gerade, außer sie hat eine Form_

Jeder Block hat zwölf Kanten, vier in jeder seiner [Richtungen](#glossary-block_direction). Eine Kante ist gerade, außer die Liste `edges` gibt ihr eine Form zwischen denselben zwei Punkten: `arc`, `spline`, `polyLine`, `BSpline`, oder `project` auf [Geometrie](#glossary-geometry).

Ein Bogen wird durch einen Punkt angegeben, durch den er geht, oder durch seinen Winkel und die Achse seines Kreises. Steht diese Achse nicht senkrecht auf der Linie zwischen den Endpunkten, wird der Bogen Teil einer Schraubenlinie.

Die Form gilt überall, wo die zwei Punkte verbunden sind, in jedem Block, der die Kante teilt.

<a id="glossary-report"></a>
## Meldung

_Ein Befund der Prüfungen: ein Fehler, eine Warnung oder ein Hinweis_

Das Modell wird beim Bearbeiten geprüft. Ein Fehler ist etwas, woran blockMesh abbrechen würde. Eine Warnung ist etwas, das blockMesh annimmt, das aber meist ein schlechtes oder ungewolltes Netz ergibt, etwa zu schnell wachsende Zellen. Ein Hinweis ist nur Information.

Klicken Sie auf eine Meldung, um ihr Element auszuwählen und in Sicht zu bringen.

<a id="glossary-implied_element"></a>
## Mitgewähltes Element

_Eine Kante, Fläche oder ein Block, dessen Punkte alle ausgewählt sind; gestrichelt oder schraffiert gezeichnet_

Alle Punkte einer Fläche auszuwählen wählt auch die Fläche aus, als mitgewähltes Element. Dasselbe gilt für Kanten und Blöcke. Mitgewählte Kanten werden gestrichelt gezeichnet und mitgewählte Flächen kreuzschraffiert. Werkzeuge, die mit allem Ausgewählten arbeiten, schließen mitgewählte Elemente ein. Werkzeuge, die mit einer Art arbeiten, etwa einen Patch zuweisen oder extrudieren, verwenden nur, was Sie selbst gewählt haben.

Mitgewählte Elemente lassen sich zu richtig gewählten machen.

<a id="glossary-mesh_region"></a>
## Netzregion

_Ein eigenes Netz eines Mehrregionen-Case, mit eigenem blockMeshDict_

Mehrregionen-Cases, etwa ein Fluid und ein Festkörper, die Wärme austauschen, haben ein Netz je Region. Das blockMeshDict jeder Region liegt in `system/<region>/`, und blockMesh baut es mit `-region <region>`.

gui4blockMesh öffnet ein blockMeshDict auf einmal. Eine [Region](#glossary-cell_zone) in gui4blockMesh, der Name für Blöcke, ist eine Zellzone innerhalb eines Netzes.

<a id="glossary-non_orthogonality"></a>
## Nicht-Orthogonalität

_Der Winkel zwischen einer Fläche und der Linie zwischen den Mitten ihrer zwei Zellen; am besten nahe 0°_

Wo sich zwei Zellen treffen, sollte die Linie zwischen ihren Mitten die gemeinsame Fläche im rechten Winkel kreuzen. Die Nicht-Orthogonalität sagt, wie weit die Linie davon abweicht. Bei 0° sind die Gradienten des Solvers über die Fläche am genauesten; über 70° brauchen die meisten Fälle zusätzliche Korrektoren oder werden instabil, und über 90° besteht das Netz checkMesh nicht.

Sie kommt von gescherten Blöcken, von gekrümmten Kanten, die nur eine Seite eines Blocks biegen, und von Nachbarn sehr verschiedener Form. Verschieben Sie die Ecken so, dass sich die Kanten des Blocks eher im rechten Winkel treffen.

<a id="glossary-patch"></a>
## Patch

_Eine benannte Gruppe von Randflächen mit einem Typ_

Ein Patch fasst [Randflächen](#glossary-face) unter einem Namen zusammen, sodass die Randbedingungen eines Case darauf verweisen können. Jeder Patch hat einen [Typ](#glossary-patch_type) und kann zu Gruppen gehören (`inGroups`).

Patches werden in der Liste `boundary` geschrieben, jeder mit seinem Typ und seinen Flächen. Die ältere Liste `patches` wird noch gelesen, aber OpenFOAM 14 nennt sie veraltet.

<a id="glossary-patch_type"></a>
## Patch-Typ

_Welche Art von Rand ein Patch ist: patch, wall, empty, symmetryPlane, cyclic, …_

Der Typ sagt OpenFOAM, was ein Patch ist, über seine Randbedingungen hinaus:

`patch` ist ein einfacher Rand wie ein Einlass oder Auslass. `wall` ist eine feste Wand, nach der Wandfunktionen und Wandabstände suchen. `empty` markiert die Flächen, in deren Richtung ein 2D-Fall nicht löst. `symmetryPlane` und `symmetry` sind Spiegelebenen, die erste eben. `wedge` ist eine Seite einer dünnen Scheibe eines achsensymmetrischen Falls.

`cyclic` und `cyclicSlip` verbinden zwei Patches zu einem periodischen Rand. [Gemappte](#glossary-coupled_patch) Typen nehmen Werte von einem anderen Patch oder einer anderen Region.

<a id="glossary-point"></a>
## Punkt

_Eine Ecke eines oder mehrerer Blöcke; im Dictionary vertex genannt_

Ein Punkt ist ein Eintrag der Liste `vertices`. Blöcke, Flächen und Kanten nennen ihre Punkte nach ihrer Nummer in dieser Liste, gezählt ab 0.

Ein Punkt kann auch auf [Geometrie](#glossary-geometry) projiziert werden: blockMesh verschiebt ihn dann auf die Oberfläche, bevor es die Blöcke baut.

<a id="glossary-cell_zone"></a>
## Region (Zellzone)

_Region: eine benannte Gruppe von Blöcken, deren Zellen eine Zellzone bilden_

In gui4blockMesh ist eine Region ein Name, der Blöcken gegeben wird. blockMesh legt ihre Zellen in eine Zellzone dieses Namens, die Löser und Hilfsprogramme verwenden können, etwa für eine poröse Zone oder ein rotierendes Teil.

Sie ist keine [Netzregion](#glossary-mesh_region): Alle Blöcke bilden weiterhin ein einziges Netz. Ein Block hat höchstens eine Region; Blöcke ohne gehören zu keiner Zellzone.

<a id="glossary-skewness"></a>
## Schiefe

_Wie weit die Linie zwischen zwei Zellen die Mitte ihrer Fläche verfehlt; am besten nahe 0_

Der Solver nimmt den Wert auf einer Fläche von der Linie zwischen den Mitten ihrer zwei Zellen. Die Schiefe sagt, wie weit diese Linie an der Mitte der Fläche vorbeigeht, gemessen an der Größe der Fläche dort. Ein Netz mit einer Schiefe über 4 besteht checkMesh nicht.

Sie kommt von Zellen, deren Größe oder Richtung sich von einer zur nächsten sprunghaft ändert, etwa an einem scharfen Knick mit wenigen Zellen.

<a id="glossary-aspect_ratio"></a>
## Seitenverhältnis

_Wie viel länger eine Zelle ist, als sie dünn ist_

Ein Würfel hat das Seitenverhältnis 1. Lange, dünne Zellen sind in Ordnung, wo die Strömung an ihnen entlangläuft, etwa in einer Grenzschicht, bremsen den Solver aber anderswo. Ein Netz mit einem Seitenverhältnis über 1000 besteht checkMesh nicht. In einem zweidimensionalen Fall zählen nur die zwei gelösten Richtungen.

Es ändert sich mit den [Zellanzahlen](#glossary-cell_count) und der [Gradierung](#glossary-grading) des Blocks.

<a id="glossary-simple_edge_grading"></a>
## simpleGrading und edgeGrading

_Die zwei Arten, wie ein Block seine Gradierung schreibt: eine je Richtung, oder eine je Kante_

`simpleGrading` gibt drei Gradierungen an, eine für jede [Richtung](#glossary-block_direction), und jede Kante in dieser Richtung bekommt sie. `edgeGrading` gibt zwölf an, eine je Kante: zuerst die vier Kanten der ersten Richtung (Punkte 0–1, 3–2, 7–6, 4–5), dann die der zweiten (0–3, 1–2, 5–6, 4–7), dann die der dritten (0–4, 1–5, 2–6, 3–7).

Ein Dictionary behält die Form, in der es gelesen wurde. Sobald Sie die Gradierung eines Blocks ändern, schreibt gui4blockMesh `simpleGrading`, wenn die vier Kanten jeder Richtung übereinstimmen, und `edgeGrading`, wenn nicht.

<a id="glossary-scale"></a>
## Skalierung

_Der Faktor, mit dem jeder Punkt multipliziert wird: convertToMeters, scale oder units_

Das Dictionary kann seine Punkte in jeder Einheit angeben und einen Faktor nennen, der sie in Meter umrechnet: `convertToMeters` oder `scale` (dasselbe), oder `units`. Nur eines der drei darf angegeben sein.

gui4blockMesh hält alle Längen in Metern und zeigt sie in der Anzeigeeinheit der Einstellungen. Beim Export schreibt es das Schlüsselwort, das das Dictionary hatte, außer Sie wählen im Exportdialog ein anderes.

<a id="glossary-lock"></a>
## Sperre

_Hält ein Element an Ort und Stelle, in alle Richtungen oder entlang gewählter Achsen_

Ein gesperrter Punkt, eine gesperrte Kante oder Fläche bewegt sich nicht, weder durch Ihre eigenen Bearbeitungen noch über eine [Beziehung](#glossary-relation). Eine Sperre kann alle Richtungen halten oder nur einige Achsen.

<a id="glossary-default_patch"></a>
## Standard-Patch

_Wohin blockMesh die Randflächen legt, die kein Patch nennt_

Randflächen, die kein [Patch](#glossary-patch) aufführt, kommen in einen weiteren Patch, den Standard-Patch. Sofern der Eintrag `defaultPatch` nichts anderes sagt, heißt er `defaultFaces` und hat den Typ `empty`.

OpenFOAM 14 warnt, wenn Flächen dort landen und das Dictionary dem Standard-Patch keinen Typ gibt. Eine spätere Version wird daran abbrechen. Geben Sie jeder Fläche einen Patch, oder setzen Sie den Typ: `patch` für ein Hintergrundnetz für snappyHexMesh, `empty` für Vorder- und Rückseite eines 2D-Netzes.

<a id="glossary-stack"></a>
## Stapel

_Elemente, die genau übereinander liegen, mit einem kleinen Ring markiert_

Wo mehrere Punkte, Kanten oder Flächen an derselben Stelle liegen, kann ein Klick nicht unterscheiden, welches gemeint ist. Ein kleiner Ring markiert die Stelle. Lassen Sie den Zeiger darauf ruhen, um eines zu wählen.

Stapel sind an einem Interface normal, wo zwei Blöcke eigene Flächen übereinander haben. Anderswo zeigen sie oft Punkte, die zusammengeführt werden sollten.

<a id="glossary-template"></a>
## Vorlage

_Ein fertiges Netz wie ein Kanal oder ein O-Grid, mit Ihren Maßen gefüllt_

Eine Vorlage baut aus ein paar eingegebenen Maßen einen vollständigen Satz von Blöcken mit Patches: einen Quader, einen Kanal, O-Grids oder einen achsensymmetrischen Keil. Das Ergebnis ist ein gewöhnliches Netz, das Sie dann wie jedes andere bearbeiten können.

<a id="glossary-cell_count"></a>
## Zellanzahl

_Wie viele Zellen ein Block in einer Richtung hat_

Jeder Block hat drei Zellanzahlen, eine je [Richtung](#glossary-block_direction). Alle Blöcke, die eine Kante teilen, müssen entlang ihr dieselbe Anzahl haben, sonst träfen sich die Zellen nicht.

Wie die Zellen entlang der Kante verteilt sind, legt ihre [Gradierung](#glossary-grading) fest.
