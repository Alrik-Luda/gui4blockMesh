# Export

The summaries and changing texts of the export window.

## replaces_file
The file exists and is replaced. Its current version is kept as {backup}.

## also_writes
Also writes {name} beside it.

## also_writes_replaced
Also writes {name} beside it (it exists: replaced, its current version kept as a backup).

## check
Check before export: {reports}.

## parametric
The original uses parametric expressions ($variables, #calc, #include, ...). They are
written as plain numbers, without the variables.

## parametric_backup
The original uses parametric expressions ($variables, #calc, #include, ...). They are
written as plain numbers, without the variables. The original, with its variables, stays in
the backup.

## keep_loose
Keep {what} as comments

## keep_loose_both
Keep {edges} and {faces} as comments

## relations_kept
{relations} and {locks} are kept as comments: blockMesh ignores them, gui4blockMesh reads
them back. Those on edges that are not written go with them.

## comments_dropped
The original has {comments}. Comments are not kept yet, so the exported file has none.

## comments_dropped_backup
The original has {comments}. Comments are not kept yet, so the exported file has none. They
stay in the backup.

## evaluate_expressions
Write numbers only, without the {variables}

## steps_kept
count: n
one: {n} step is kept as comments: blockMesh ignores them, gui4blockMesh reads them back.
other: {n} steps are kept as comments: blockMesh ignores them, gui4blockMesh reads them back.
