# Erstellen-Befehle

## join_automatically
tip: Flächen und Blöcke von selbst schließen: Eine Kante, die eine Schleife schließt, ergibt eine Fläche, eine Fläche, die eine Hülle schließt, einen Block

Schaltet das Schließen ein oder aus. Solange es an ist, ergibt eine Kante, die eine Schleife
aus drei oder vier Kanten schließt, deren [[help::glossary::FACE|Fläche]], und eine Fläche,
die eine Hülle schließt, den [[help::glossary::BLOCK|Block]] darin, als Teil desselben
Schritts. Es ist standardmäßig aus.

## vertex
tip: Einen Punkt am Platzierungspunkt erstellen
needs: Ein offenes Dictionary; gewählt sein muss nichts.

Erstellt einen [[help::glossary::POINT|Punkt]] am Platzierungspunkt: der Mitte der Auswahl,
sonst unter dem Zeiger auf der Ebene, die der Ansicht zugewandt ist, sonst dem Punkt, auf den
die Kamera sieht. Der neue Punkt wird ausgewählt, sodass ein Transformationswerkzeug ihn
sofort verschieben kann.

## edge
tip: Eine Kante erstellen: aus zwei neuen Punkten, von einem Punkt aus, oder zwischen zweien
needs: Bis zu zwei gewählte Punkte, die noch keine Kante verbindet; ein fehlendes Ende ist
  ein neuer Punkt. Der Schritt braucht alle seine gewählten Punkte.

Erstellt eine [[help::glossary::EDGE|Kante]]. Zwischen zwei ausgewählten Punkten verbindet sie
diese; von einem ausgewählten Punkt läuft sie zu einem neuen Punkt unter dem Zeiger; ohne
Auswahl erzeugt sie zwei neue Punkte um den Platzierungspunkt, entlang der Achse, die der
Waagerechten des Bildschirms am nächsten liegt. Neue Kanten haben eine bequeme Länge auf dem
Bildschirm, gerundet auf 1, 2 oder 5 mal eine Zehnerpotenz. Die neue Kante wird ausgewählt.

## face
tip: Eine Fläche erstellen: aus nichts, aus drei oder vier Punkten, oder aus Kanten
needs: Drei oder vier Ecken, die nicht auf einer Linie liegen, aus gewählten Punkten oder
  Kanten, und noch keine Fläche dort. Der Schritt braucht alles, was für ihn gewählt war.

Erstellt eine [[help::glossary::FACE|Fläche]] mit drei oder vier Ecken. Gewählte Punkte werden
um ihre Mitte geordnet. Gewählte Kanten werden als Schleife gelesen: Eine geschlossene
Schleife aus drei oder vier ist diese Fläche, eine offene Kette aus zwei oder drei wird durch
eine weitere Kante geschlossen, zwei getrennte Kanten werden zu einem Viereck verbunden, und
eine einzelne Kante wird eine Seite eines neuen Quadrats, auf der Seite des Zeigers. Ohne
Auswahl entsteht ein Quadrat in der Achsenebene, die dem Bildschirm am nächsten liegt.

## block
tip: Einen Block erstellen: aus nichts, aus acht Punkten, aus zwei Flächen oder aus einer geschlossenen Hülle
needs: Acht Punkte, zwei Flächen oder eine geschlossene Hülle aus Flächen, die einen
  richtigen Block oder Keil ergeben, und noch keinen Block dort. Der Schritt braucht alles,
  was für ihn gewählt war.

Erstellt einen [[help::glossary::BLOCK|Block]]: aus acht ausgewählten Punkten; aus zwei
gewählten Flächen den Block zwischen ihnen; aus einer geschlossenen Hülle gewählter Flächen
den Block, den sie begrenzen; oder, ohne Auswahl, einen Quader am Platzierungspunkt. Zwei
Flächen mit gemeinsamer Kante, oder zwei Dreiecke, ergeben einen Keil: einen Block mit einer
zusammengefallenen Kante. Die Ecken werden rechtshändig geordnet.

Der neue Block übernimmt die Zellanzahlen und die Gradierung der Blöcke, mit denen er Kanten
teilt, und sonst 10 gleichmäßige Zellen. Er wird ausgewählt, und der
[[help::edit_block::WINDOW|Blockeditor]] öffnet sich für ihn.

## extrude
tip: Aus jeder gewählten Fläche einen Block wachsen lassen, entlang ihrer Normalen
needs: Gewählte Flächen mit drei oder vier Ecken, die nicht zwischen zwei Blöcken liegen.
  Der Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von
  zuvor Zerteiltem.

Lässt aus jeder gewählten [[help::glossary::FACE|Fläche]] einen neuen
[[help::glossary::BLOCK|Block]] wachsen, entlang ihrer Normalen: weg von ihrem Block, oder zu
Ihnen hin bei einer Fläche ohne Block. Flächen mit gemeinsamer Kante ergeben Blöcke mit
gemeinsamer Seite. Die gewählte Fläche wird eine innere Fläche, und die neue äußere Fläche
übernimmt ihren [[help::glossary::PATCH|Patch]]. Flächen zwischen zwei Blöcken werden mit
einem Hinweis ausgelassen.

Die neuen Blöcke übernehmen die Zellanzahlen der Blöcke darunter, und 10 Zellen quer dazu.
Ihre äußeren Flächen werden ausgewählt, sodass ein Transformationswerkzeug sie sofort
verschieben kann, und der [[help::extrude::WINDOW|Dialog Extrudieren]] öffnet sich mit ihrer
Tiefe und ihren Zellen entlang dieser.

## revolve
tip: Um eine Achse die gewählten Punkte zu Bögen, Kanten zu Flächen und Flächen zu Ringen von Blöcken überstreichen; eine Kante auf der Achse ergibt Keile
needs: Gewählte Punkte, Kanten oder äußere oder lose Flächen, die gedreht etwas ergeben:
  Eine Fläche darf nicht quer über der Achse liegen, eine Kante oder ein Punkt nicht auf
  ihr. Jedes Segment dreht um weniger als 180°. Der Schritt geht mit dem weiter, was von der
  Auswahl übrig ist, braucht aber die Kante oder Referenzachse, um die er dreht.

Öffnet den [[help::revolve::WINDOW|Dialog Rotieren]] für die gewählten Punkte, Kanten und
[[help::glossary::FACE|Flächen]]: Um eine Achse überstreichen Punkte Bögen, Kanten Flächen und
Flächen Ringe von [[help::glossary::BLOCK|Blöcken]], in gleiche Segmente entlang der Drehung
geteilt. Wählen Sie eine Kante darunter, um um sie zu drehen.

## edit_block
tip: Den ausgewählten Block im Abschnitt Element zeigen: Zellanzahlen, Gradierung, Region
needs: Einen Block. Der Schritt braucht den ganzen Block: Zerteilt ihn ein früherer Schritt,
  werden seine Zellen und Gradierungen nicht gesetzt.

Wählt den ausgewählten [[help::glossary::BLOCK|Block]] und bringt den Abschnitt Element der
[[help::side_panel::WINDOW|Seitenleiste]] in Sicht (und schaltet die Leiste ein, wenn sie aus
ist), mit dem [[help::edit_block::WINDOW|Blockeditor]] für seine
[[help::glossary::CELL_COUNT|Zellanzahlen]], [[help::glossary::GRADING|Gradierung]] und
[[help::glossary::CELL_ZONE|Region]]. Es braucht genau einen Block, gewählt oder durch seine
ausgewählten Ecken [[help::glossary::IMPLIED_ELEMENT|mitgewählt]].

[[help::command::mesh::EDIT_ELEMENT]] tut dasselbe für das, was ausgewählt ist.
