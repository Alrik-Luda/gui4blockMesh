# text_src

_Last changed: 2026-12-24_

> 2026-12-24: `needs:`, what a tool needs.
> 2026-12-16: German (`de/`): every text but the crash report.
> 2026-12-01: command and window entries, links to commands, the help helper in the code.
> 2026-12-01: how to write help texts; the glossary.
> 2026-12-01: help entries with values (`HelpMessage`), `all_keys`, the use checks.
> 2026-12-01: texts as values (`with_text`), `english()`, `#calc` lines are text; the report texts.

Every text the gui4blockMesh interface shows, by id. Edit the texts in the language
folders; the build turns the English entries into id constants such as
`report::create::BLOCK_EXISTS` and stops on any malformed entry.

```text
en/   (de/ alike)
    help/     tip, hint and full documentation of every interaction
    labels/   menus, buttons, headings and other fixed text
    report/   reports and notices
    status/   status bar, progress, step names, window summaries
```

Each `.md` file is a family; a subfolder adds a level. An entry:

```markdown
## block_exists
This block exists already.

## remove_recent
tip: Remove it from the recent list
hint: Longer usage advice, shown when the pointer rests.
needs: What a tool needs to do anything, now and as a step.

The full documentation, the body of a help entry.

## faces_assigned
count: n_faces
one: {n_faces} face assigned to {patch_name}.
other: {n_faces} faces assigned to {patch_name}.
```

- Text before the first `## name` describes the file. A line of `#` marks and a space is
  a heading; `#calc …` at the start of a line is text.
- Fields (`tip`, `hint`, `needs`, `count`, `one`, `other`) sit directly under the heading; an
  indented line continues a field.
- Lines of a paragraph are joined by a space, paragraphs by a line break.
- `{name}` is filled in with a value; `{{` and `}}` write a brace.
- Help entries need a `tip:`. Other entries have a body, or `count:`, `one:` and `other:`.
- Another language (`de/…`) may only translate English entries, with the same values. It
  translates a file whole or leaves it out: a file it has shows no English, a file it lacks
  shows in English. German has every file but `report/crash.md`, which is always English.

Help texts with values are resolved with `HelpMessage`:

```rust
let tip_text = HelpMessage::new(help::view_gizmos::LOOK_FROM)
    .with("sign", "+")
    .with("axis", "X")
    .tip();
```

Refer to a text by its whole id, `help::edit_block::RATIO`, so that
`tests/text_in_code.rs` finds the use. It fails for a text nothing refers to and for a hover
text typed into the code.

A value can be another text, resolved together with the message in the same language:
counted phrases live in `report/count.md` and are given this way.

```rust
let message = Message::new(report::regions::PUT_INTO)
    .with_text("blocks", Message::new(report::count::BLOCKS).with("n", n_blocks))
    .with("region", region_name);
```

Logs, crash reports and terminal output are never translated: use `message.english()`.

Lists are joined by texts too, so their punctuation and "and" can be translated:

```rust
let parts = text_src::joined(counted_parts, report::common::LIST_COMMA);
let names = text_src::joined_names(&patch_names, report::common::LIST_AND);
```

## Writing help texts

Every help entry can have three levels. Write each one for the reader at that moment.

| Level | Shown | Length | Says |
|---|---|---|---|
| `tip:` | at once, on hover | one line, at most about 100 characters | what it is |
| `hint:` | added below the tip once the pointer rests | one to three sentences | how to use it, what to watch for |
| body | in the Help window | as long as needed | how it works, how it ends up in the blockMeshDict, examples |

- **The tip** names the thing, not the widget: "Expansion ratio: the last cell over the
  first", not "This field sets…". A phrase has no full stop; whole sentences end with one.
- **A hint** is written only when it adds something to the tip. It never repeats the tip.
  Good hints give a typical value, a limit, or what happens to the neighbours.
- **`needs:`** says what a tool has to be given, then what its step in the step tree cannot do
  without. The Help window shows it below the body, `tools.md` as a table.
- **A body** is required for every window and command, and for each glossary entry. It
  starts with what the thing is for, then how it works, then what blockMesh does with it,
  then examples with numbers. A body never repeats the glossary; it links to it.

### Wording

- Speak to the reader as "you", in the present tense and active voice. Short sentences
  with one idea each.
- Use the glossary's words (`help/glossary.md`): "point" (the dictionary's vertex),
  "region" (a cell zone), "block direction", "cell count", "grading", "expansion ratio",
  "segment". When the dictionary uses another word, say so once, in the glossary.
- No "simply", "just" or "easily"; nothing about what a later version will do; no "click
  here".
- A tip or hint describes what the element does now. If it changes state, as Flip and Swap
  do, the tip says what it is now and what the click does.

### What is never translated

OpenFOAM keywords, types and file names are written in backticks and never translated:
`simpleGrading`, `wall`, `system/blockMeshDict`, `// gui4blockMesh`. Program names
(blockMesh, snappyHexMesh, createNonConformalCouples, OpenFOAM) are written plain, also
untranslated.

### Keys, menus and windows

Never type a key into a hint or body: the user may use another keymap or rebind keys, and
the build stops on `Ctrl+`, `F1` and the like. Name a command with a link to its command
entry without words, `[[help::command::view::FRONT]]`: it is shown as the menu label and
the key in the keymap in use, "Front (Alt+1)". Name a window by its title as the user sees
it ("the Edit block window").

Keys held during a drag (Ctrl to snap, Shift to add to the selection, Alt to break relations
when the preferences say so) are not commands and can't be rebound, so they are named in
words: "hold Ctrl". The build only stops on `Ctrl+` and the like, which name commands.

### Facts about OpenFOAM

Each statement about what blockMesh or OpenFOAM does is checked against the OpenFOAM 14
(Foundation) source before it is written, and each statement about the program against
its code. Where the ESI
version behaves differently and users are likely to bring its dictionaries, add one
sentence that says so.

### Formatting a body

- Lines of a paragraph are joined, paragraphs are separated by a blank line.
- A list item is a paragraph of its own that starts with `- `. Put a blank line between
  items.
- `code` and **bold** may be used. Headings may not: the build stops on a line of `#`
  marks and a space inside an entry.
- Numbers use a decimal point. Lengths in an example carry their unit ("0.5 mm").

### Links

Link to another help entry with its whole id and the words to show:
`[[help::glossary::EXPANSION_RATIO|expansion ratio]]`. Link a term at its first use in an
entry, not every time. Only a link to a command may leave the words out (see above). The
build stops on a link to an entry that does not exist, or to one that takes values (a link
cannot give them).

### Which entries there are

- **Fields and buttons:** one entry per widget, in the family of its window.
- **Windows and areas:** one `window` entry per window, panel or overlay, in its family
  (`help::edit_block::WINDOW`); a family with two windows names the second one
  `<name>_window`. It opens when the help key is pressed over the window but not over a
  field with its own entry.
- **Commands:** one entry per action in `help/command/<menu>.md`, named after the action id
  (`view.front` is `help::command::view::FRONT`). A test checks that every action has one
  and every entry names an action.
- **Glossary:** `help/glossary.md`; each entry needs a `title:` (the term) and a body.

`title:` is only for help entries. The Help window uses it as the heading and in the list
of the contents; without one, a command is headed by its menu label and anything else by
its tip.

### Showing help in the code

Every hover text goes through `crate::ui::help::HelpHover`: `.help(id)` in place of
`.on_hover_text(…)`, `.help_message(&message)` for a text with values, and
`.disabled_help(id)` for the reason a widget is disabled. They show the tip, add the hint
once the pointer rests, say which key opens more, and note the entry for the help key. A
window notes its own entry with `crate::ui::help::window_area(ui, id)` in its contents; a
panel with `panel_area`. `tests/text_in_code.rs` fails on any other hover text.

How far the texts are written is in `docs/help-coverage.md`, generated by
`tests/help_coverage.rs`.
