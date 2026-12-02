# Comment report explanations

## skipped
tip: A gui4blockMesh comment could not be read and was skipped

gui4blockMesh keeps its own data, such as [[help::glossary::RELATION|relations]] and locks,
in comments starting with `// gui4blockMesh`. This one names something that no longer
exists, or was changed by hand. Only that relation or lock is lost; the mesh is not
affected.
