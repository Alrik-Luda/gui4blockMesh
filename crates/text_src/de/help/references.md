# Referenzgeometrie

Tipps und Dokumentation des Dialogs Referenzgeometrie.

## window
title: Referenzgeometrie
tip: Aus dem Gewählten eine Referenzebene oder -achse machen; sie helfen, das Netz zu platzieren und zu halten

Netz > Referenzgeometrie öffnet diesen Dialog. Eine Referenzebene oder -achse wird nicht
vernetzt: Sie ist eine Hilfe zum Zeichnen darauf, zum Fangen und zum Festhalten von Punkten.
Wählen Sie zuerst, woraus sie entsteht (Punkte, Kanten, Flächen, andere Referenzebenen und
-achsen), dann Ebene oder Achse. Der Dialog führt die Wege auf, die die Auswahl zulässt, den
wahrscheinlichsten zuerst, wie SolidWorks sie anbietet:

- Ebenen: versetzt zu einer Ebene oder ebenen Fläche um einen Abstand; parallel dazu durch
  einen Punkt; in einem Winkel um eine Linie (eine Kante oder Achse), aus einer Ebene
  gedreht; durch drei Punkte; durch eine Linie und einen Punkt; die Mittelebene zwischen
  zwei Ebenen (halbwegs zwischen parallelen, sonst ihren Winkel halbierend); senkrecht zu
  einer Linie in einem Punkt; oder eine Weltebene (YZ, ZX, XY) durch den ersten gewählten
  Punkt oder den Ursprung.
- Achsen: entlang einer geraden Kante oder Achse; durch zwei Punkte; wo sich zwei Ebenen
  schneiden; senkrecht zu einer Ebene durch einen Punkt; die Achse des Kreises eines Bogens;
  oder eine Weltachse durch den ersten gewählten Punkt oder den Ursprung.

Umkehren dreht die Normale der Ebene oder die Achse um. Die Ansicht zeigt die Ebene oder
Achse vor Erstellen, das sie als einen Rückgängig-Schritt unter ihrem Namen hinzufügt und
wählt. Ebenen werden als durchscheinende Quadrate gezeichnet und Achsen als
Strichpunktlinien, passend zum Modell bemessen und benannt; klicken Sie auf den Rahmen oder
die Linie, um sie zu wählen (das Netz unter dem Zeiger geht vor). Verschieben und Drehen
nehmen gewählte Referenzen mit dem Rest der Auswahl mit; Skalieren lässt sie. Löschen
entfernt sie. Sie werden im blockMeshDict als Kommentare behalten, die blockMesh übergeht,
und im Inventar aufgeführt.

## kind
title: Ebene oder Achse
tip: Eine Ebene oder eine Achse machen

## method
tip: Wie die Auswahl sie ergibt; die zulässigen Wege, der wahrscheinlichste zuerst

## flip
tip: Die Normale der Ebene oder die Achse umdrehen

## name
tip: Ihr Name, eindeutig unter den Referenzen
