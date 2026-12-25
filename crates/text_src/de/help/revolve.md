# Dialog Rotieren

Tipps und Dokumentation des Dialogs Rotieren.

## window
title: Rotieren
tip: Die gewählten Punkte, Kanten und Flächen um eine Achse überstreichen, in gleichen Segmenten

Netz > Form > Rotieren ([[help::command::create::REVOLVE]]) öffnet den Dialog Rotieren für die
gewählten Punkte, Kanten und Flächen. Eine Fläche überstreicht einen Ring von Blöcken, eine
Kante ein Band von Flächen, ein Punkt eine Kette von Bögen, einer je Segment, alle um
denselben Winkel gedreht. Blöcke werden nicht rotiert: Wählen Sie ihre Flächen. Eine Kante,
die eine Seite einer gewählten Fläche ist, oder ein Punkt, der eine Ecke einer gewählten
Kante oder Fläche ist, wird mit ihr überstrichen.

Die Achszeilen sind die des Polarmodus von Muster: X, Y, Z, eine eingegebene Richtung, oder
"wählen" und dann in der Ansicht auf eine gerade Kante, einen Bogen (die Achse seines
Kreises) oder eine Referenzachse klicken. Die Achse läuft durch einen eingegebenen Punkt, den
Bezugspunkt, oder einen Punkt, den Sie in der Ansicht an ihrem runden Griff ziehen (ihre
eckige Spitze dreht sie). Wählen Sie eine Kante unter den anderen Elementen, läuft die Achse
entlang dieser Kante, und sie wird nicht überstrichen.

Mit eingeschalteter Voller Umdrehung geht das Überstreichen ganz herum und schließt sich an
den gewählten Elementen. Aus erscheinen zwei verbundene Felder: der Winkel zwischen Segmenten
und der Winkel zwischen Original und letztem Segment (der erste mal die Segmente; ändern Sie
einen, folgt der andere), positiv rechtshändig um die Achse drehend. Kein Segment darf sich
um 179° oder mehr drehen, also braucht eine volle Umdrehung mindestens drei Segmente. Jeder
Block bekommt die Zellen je Segment entlang der Drehung und quer dazu die Zellen der Blöcke,
mit denen er Kanten teilt.

Eine Ecke auf der Achse bleibt, wo sie ist: Eine Flächenkante auf der Achse ergibt Keilblöcke
(die gedrehten Blöcke treffen sich in dieser Kante, wie bei einem achsensymmetrischen Fall),
ein Kantenende auf der Achse ergibt Dreiecke, und ein Punkt auf der Achse überstreicht
nichts. Die Kanten, die die Ecken überstreichen, sind Bögen, und eine gekrümmte gewählte
Kante oder Flächenseite wird auf jedes Segment gedreht. Der Patch der gewählten Fläche geht
an die Endfläche einer Teildrehung. Die Ansicht zeigt bis Anwenden, wo alles enden würde;
Anwenden überstreicht als ein Rückgängig-Schritt und wählt die Enden einer Teildrehung, oder
alles, was eine volle Umdrehung erzeugt hat.

## segments
tip: Wie viele Blöcke entlang der Drehung; jeder dreht sich um denselben Winkel

## cells_per_segment
tip: Zellen jedes neuen Blocks entlang der Drehung
