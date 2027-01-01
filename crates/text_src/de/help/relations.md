# Beziehungen

Tipps, Hinweise und Dokumentation der Beziehungen.

## anchor_points
tip: Keine Beziehung bewegt einen verankerten Punkt; nur Sie tun das.
hint: Punkte, die Sie eingeben oder auf etwas fangen, werden von selbst verankert. Anker lösen gibt die gewählten Punkte wieder frei.

## freedom
title: Freiheitsgrade
tip: Freie Richtungen, in die sich die verbundenen Punkte und Bogenpunkte noch bewegen können, ohne eine Beziehung oder Sperre zu brechen. Voll bestimmt führt eine Kette von Beziehungen bis zu einer Sperre oder einem verankerten Punkt zurück.

## over_defined
tip: Sie sagt nichts, was die Beziehungen und Sperren darüber nicht schon sagen; entfernen Sie sie oder eine von diesen.

## followers_free
title: Wie frei die Folgenden sind
tip: Wie frei ihre Folgenden noch sind

## swap
tip: Die Rollen umdrehen: Das erste folgende Element bleibt, die Referenz folgt
hint: War die Beziehung nicht erfüllt, bewegen sich die neuen Folgenden, um sie zu erfüllen; können sie es nicht, ändert sich nichts.

## flip_tangent_smooth
tip: Jetzt glatt: Die Kurve läuft durch den Punkt weiter. Umkehren: Sie kehrt dort um (eine Spitze)

## flip_tangent_cusp
tip: Jetzt eine Spitze: Beide Kanten verlassen den Punkt in dieselbe Richtung. Umkehren: glatt hindurch

## flip_start_to_start
tip: Jetzt paart sich Anfang mit Anfang. Umkehren: Anfang paart sich mit Ende

## flip_start_to_end
tip: Jetzt paart sich Anfang mit Ende. Umkehren: Anfang paart sich mit Anfang

## mark_anchored
tip: Verankert: Keine Beziehung bewegt diesen Punkt

## dimension_value
tip: Doppelklick, um einen neuen Wert einzugeben: Das Modell bewegt sich dorthin

## mark_relation
tip: {relation}

## mark_relation_stays
tip: {relation}: es bleibt

## mark_relation_follows
tip: {relation}: es folgt

## mark_relation_follows_freedom
tip: {relation}: es folgt, {freedom}

## mark_lock
tip: Gesperrt {element}: {axes}

## mark_lock_in_place
tip: Gesperrt {element}: an Ort und Stelle

## window
title: Beziehungen und Sperren
tip: Die Beziehungen zwischen Punkten und Kanten, und was an Ort und Stelle gesperrt ist
needs: Eine Auswahl, die zur Beziehung passt, wie ihre Schaltfläche sagt, wenn der Zeiger
  auf ihr ruht, und die sie zusammen mit den vorhandenen Beziehungen und Sperren erfüllen
  kann. Der Schritt braucht alle seine Elemente ganz: Er wird nicht ausgeführt, wenn eines
  fehlt oder zuvor zerteilt wurde. Punkte lassen sich einzeln verankern und lösen.

Das Fenster Beziehungen und Sperren hält die Form des Netzes beim Bearbeiten, wie die
Bedingungen einer CAD-Skizze. Öffnen Sie es mit [[help::command::mesh::RELATIONS]].

**Hinzufügen.** Wählen Sie Punkte, Kanten oder Flächen, dann klicken Sie eine Schaltfläche
unter "Für die Auswahl hinzufügen". Die Schaltflächen sind danach sortiert, worauf sie wirken
(Punkte, Kanten, Bögen, Flächen), und jede ist ausgegraut, bis die Auswahl zu ihr passt;
lassen Sie den Zeiger darauf ruhen, um ihren vollen Namen und ihren Bedarf zu sehen. Eine
Zeile wie "Symmetrie: XY XZ YZ Kante" ist eine Art von Beziehung, mit einer Schaltfläche für
alles, worauf sie sich beziehen kann. Jede Beziehung zeigt das Abzeichen, das sie in der
Ansicht an ihre Kanten setzt: vor einer Zeile, deren Schaltflächen ein Abzeichen teilen, in
der Schaltfläche, wo jede ihr eigenes hat, und vor jeder Beziehung in der Liste. Das erste
gewählte Element ist die [[help::glossary::RELATION|Referenz]], die bleibt; die anderen
folgen ihr. Eine feste Länge oder ein fester Radius beginnt beim eigenen Wert der Kante und
kann in der Liste geändert werden. Hinzufügen wird abgelehnt, wenn es den schon vorhandenen
Beziehungen widerspricht. Das Rechtsklickmenü einer Kante bietet dieselben Schaltflächen.

**Bemaßungen.** Bemaßungen treiben die Geometrie: Der Wert wird gehalten, und ein neuer Wert
bewegt das Modell dorthin. "Bemaßung: im Raum" hält zwei Punkte in einem Abstand; "Bemaßung:
X, Y, Z" hält den zweiten Punkt so weit entlang der Achse vom ersten (mit Vorzeichen: −20 mm
setzt ihn auf die andere Seite). "Winkel" hält zwei Kanten in einem Winkel, in Grad: an der
Ecke, die sie teilen, von der Ecke entlang jeder Kante gelesen, sonst zwischen ihren
Richtungen. Jede beginnt bei dem, was das Modell misst, und wird in der Liste oder in der
Ansicht gesetzt, wo jede mit ihrem Wert gezeichnet ist (eine gestrichelte Linie zwischen den
Punkten, ein Bogen an der Ecke): Doppelklicken Sie den Wert, geben Sie den neuen ein und
bestätigen Sie ihn; ein Klick anderswo lässt ihn, wie er war. Der erste Punkt oder die erste
Kante bleibt, das andere folgt.

**In einer Ebene, oder parallel dazu.** "Parallel zur Ebene" hält die zwei Enden einer Kante
auf gleicher Höhe, sodass die Kante parallel zur Ebene liegt; die Punkte eines Bogens oder
Splines bleiben frei. "In Ebene" legt bei Bögen und Splines die ganze Kurve flach: ihre
Enden und alle ihre Punkte.

**Flächen.** Wählen Sie zwei Flächen mit gemeinsamer Kante; die erste bleibt. "Tangential:
Fläche" lässt die zweite glatt aus der ersten weiterlaufen: An jedem Ende der gemeinsamen
Kante wird die Seitenkante der zweiten Fläche tangential zu der der ersten gemacht.
"Kollinear: Fläche" tut dasselbe für gerade Seitenkanten, die auf der Linie der Seitenkanten
der ersten Fläche weiterlaufen. Jede fügt zwei Kantenbeziehungen hinzu, die die Liste zeigt
und die Sie einzeln entfernen können. Die zwei Seitenkanten der zweiten Fläche müssen
gleichartig sein (beide gerade oder beide gekrümmt); sonst verwenden Sie die
Kantenbeziehungen. blockMesh füllt eine Fläche aus ihren Kanten, also sind die Flächen genau
an den Ecken der gemeinsamen Kante tangential und dazwischen nahezu.

**Verhältnisse und Flächeninhalte.** "Länge: Verhältnis" hält die Länge der zweiten Kante als
Vielfaches der ersten (gerade Kanten und Bögen; Bögen nach ihrer Länge entlang der Kurve),
und mit mehr Kanten folgt jede der ersten. "Flächeninhalt: Fest" hält den Flächeninhalt einer
Fläche, "Flächeninhalt: Gleich" gibt den anderen Flächen den Flächeninhalt der ersten, und
"Flächeninhalt: Verhältnis" hält den Flächeninhalt der zweiten Fläche als Vielfaches der
ersten. Wählen Sie nur Flächen; die erste bleibt. Ein Verhältnis beginnt bei dem, was das
Modell misst, und wird in der Liste gesetzt. Der Flächeninhalt ist der, den blockMesh
vernetzt: die zwischen den Kanten der Fläche aufgespannte Oberfläche, gekrümmte Kanten
eingeschlossen. Nur der Flächeninhalt wird gehalten, also dürfen die Seiten folgen; aber eine
Fläche wird nie über die Grenzen der Beziehung hinaus umgeformt (anfangs ein Seitenverhältnis
von 100:1, eine Ecke von 10°). Der Dialog zu ihrem Schritt im Schrittbaum ändert sie; die Seite
Bearbeiten der [[help::preferences::WINDOW|Einstellungen]] hat die, mit denen eine neue Beziehung
beginnt. Eine Bearbeitung, die mehr bräuchte, wird mit Nennung der
Fläche und der Grenze abgelehnt und kann die Flächeninhaltsbeziehung wie jeden anderen
Widerspruch aufheben.

**Sperren.** Unter "Die Auswahl sperren" haken Sie die Achsen an, deren Koordinaten die
gewählten Elemente behalten, und bei Kanten, Flächen und Blöcken die Achsen, um die sie sich
noch drehen dürfen, dann klicken Sie "Wie angehakt sperren" am Ende dieser Zeile. Ein leeres
Kästchen ist gesperrt, also drehen sich die Elemente ohne angehaktes "dreht um"-Kästchen gar
nicht. [[help::command::mesh::LOCK]] sperrt in jede Richtung auf einmal, und
[[help::command::mesh::UNLOCK]] nimmt die Sperren weg. Eine [[help::glossary::LOCK|Sperre]]
hält auch gegen Ihre eigenen Bearbeitungen und wird nie aufgehoben: Nur Gesperrtes zu
verschieben ergibt keinen Schritt.

**Verankern.** Ein [[help::glossary::ANCHOR|verankerter]] Punkt ist einer, den keine
Beziehung bewegt, Sie aber schon. "Punkte verankern" verankert die gewählten Punkte, und
"Anker lösen" gibt sie frei. Punkte, die Sie eingeben oder fangen, werden beim Platzieren
verankert, auch mit `Enter` auf einer Koordinate, die ein Punkt schon hat, solange die Seite Bearbeiten der [[help::preferences::WINDOW|Einstellungen]] das
sagt, was sie anfangs tut.

**Die Liste** zeigt jede Beziehung und Sperre, ob sie erfüllt ist und wie frei ihre Folgenden
noch sind ([[help::glossary::DEGREES_OF_FREEDOM|Freiheitsgrade]]). Auswählen wählt ihre
Elemente, Lösen erfüllt eine nicht erfüllte wieder, Tauschen dreht ihre Rollen um, und
Umkehren wählt den anderen Weg einer Tangente oder Paarung. Eine als überbestimmt markierte
Beziehung sagt nichts, was die anderen nicht schon sagen.

Jede Bearbeitung hält die Beziehungen erfüllt. Kann sie es nicht, wird sie mit dem Grund
abgelehnt, außer die Einstellung "Bearbeitungen, die Beziehungen widersprechen" sagt, die
Beziehungen im Weg aufzuheben; jede aufgehobene wird genannt. In der Ansicht zeigt jede
Beziehung ein kleines Abzeichen an ihren Kanten, mit rotem Rand, solange sie nicht erfüllt
ist. [[help::command::display::RELATION_MARKS]] verbirgt sie.

Beziehungen gehören nicht zu OpenFOAM: Sie werden als Kommentare in das blockMeshDict
geschrieben und kommen beim erneuten Öffnen zurück.

## named_kind_takes
tip: {name}. Braucht {picks}.

## face_tangent
tip: Flächentangential: Die zweite Fläche läuft glatt aus der ersten weiter, die bleibt. An jedem Ende der gemeinsamen Kante wird die Seitenkante der zweiten Fläche tangential zu der der ersten gemacht. Braucht zwei Flächen mit gemeinsamer Kante; die Seitenkanten der zweiten Fläche müssen beide gekrümmt sein, oder die der ersten gekrümmt, wo die der zweiten gerade sind.

## face_collinear
tip: Flächenkollinear: Die zweite Fläche läuft eben aus der ersten weiter, die bleibt. An jedem Ende der gemeinsamen Kante läuft die gerade Seitenkante der zweiten Fläche auf der Linie der der ersten weiter. Braucht zwei Flächen mit gemeinsamer Kante, mit geraden Seitenkanten auf beiden.
