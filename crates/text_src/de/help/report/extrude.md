# Erklärungen der Extrusionsmeldungen

## nothing_to_extrude
tip: Es gibt nichts zu extrudieren

Extrudieren lässt Blöcke aus Randflächen oder losen Flächen wachsen. Eine Fläche, die zwei
Blöcke teilen, liegt im Inneren des Netzes und hat kein Außen, in das sie wachsen kann.
Wählen Sie äußere Flächen, mit dem Flächenfilter ([[help::command::selection::FILTER_FACES]]).

## no_proper_block
tip: Diese Flächen zu extrudieren ergibt keinen richtigen Block

Der neue Block wäre flach, verdreht oder umgestülpt, wie es bei stark gebogenen Flächen
vorkommt. Extrudieren Sie weniger oder flachere Flächen.
