# Erklärungen der Kommentarmeldungen

## skipped
tip: Ein gui4blockMesh-Kommentar konnte nicht gelesen werden und wurde übersprungen

gui4blockMesh legt seine eigenen Daten, etwa [[help::glossary::RELATION|Beziehungen]] und
Sperren, in Kommentaren ab, die mit `// gui4blockMesh` beginnen. Dieser nennt etwas, das es
nicht mehr gibt, oder wurde von Hand geändert. Nur diese Beziehung oder Sperre geht verloren;
das Netz ist nicht betroffen.
