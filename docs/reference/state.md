# State APIs

Maintained reference for the public `*State` structs and their most useful
companions. The [Widget Guide](widgets.md) gives the quick catalog; this document separates
public fields from accessor and mutation methods. docs.rs and `src/widgets/`
remain authoritative for the complete generated API surface.

Every item below is declared `pub` in `src/widgets/*.rs`. Private helpers
and `pub(crate)` methods are intentionally omitted because they are not
part of the stable surface.

## Conventions

- Each type has H2 header with source file reference.
- "Fields" lists only public fields. Internal `pub(crate)` or private
  fields (cursors, dirty flags, caches) are omitted.
- "Constructors" covers `new`, `with_*`, `from_*`, `default`.
- "Methods" covers all other public methods on the type.
- `Self` in signatures means the enclosing type.

## Hook state vs. widget state

The `*State` structs below are widget state you own and pass by `&mut`.
Hook state is different: `ui.use_state(|| init)` (positional, same call order
every frame) and `ui.use_state_keyed(id, || init)` /
`ui.use_state_keyed_default::<T>(id)` (keyed by a `&'static str` or `String`
id, safe inside `if` / `match` / loops) return a `State<T>` handle, also
exported as `StateHandle<T>`. Read it with `.get(ui)` and write it with
`.get_mut(ui)`. `use_state_named` / `use_state_named_default` are deprecated
aliases: named and keyed ids now share one slot map, so the same id reaches the
same value through either call. Keyed slots stay until released: release
stale ones with `remove_state_keyed(id)` or `retain_state_keyed(..)` (see
[Releasing keyed and per-screen state](../guide/02-state.md#releasing-keyed-and-per-screen-state)).

## TextInputState

Source: `src/widgets/text_input.rs`.

Single-line text input state. Pass `&mut TextInputState` to
`Context::text_input` each frame.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `value` | `String` | Current input text. |
| `cursor` | `usize` | Cursor position as a char index into `value`. |
| `placeholder` | `String` | Placeholder shown when `value` is empty. |
| `max_length` | `Option<usize>` | Reject input past this char count. |
| `validation_error` | `Option<String>` | Latest single-shot validation error. |
| `masked` | `bool` | Render `•` instead of characters (passwords). |
| `suggestions` | `Vec<String>` | Autocomplete candidates. |
| `suggestion_index` | `usize` | Highlighted suggestion row. |
| `show_suggestions` | `bool` | Whether suggestions popup is visible. |
| `inline` | `bool` | Render as one borderless row instead of a bordered box (0.27.1). |

### Constructors

- `TextInputState::new() -> Self`
- `TextInputState::with_placeholder(p: impl Into<String>) -> Self`
- `TextInputState::password() -> Self` (same as `new().masked(true)`)
- `TextInputState::default() -> Self` (same as `new`)

### Methods

| Signature | Description |
|-----------|-------------|
| `max_length(self, len: usize) -> Self` | Builder: cap character count. |
| `masked(self, on: bool) -> Self` | Builder: render `•` glyphs instead of the value. |
| `inline(self, on: bool) -> Self` | Builder: draw the input as one borderless row, no padding, for `> query` prompts; same editing and key ownership (0.27.1). See [widgets](widgets.md#inline-text-input). |
| `clear(&mut self)` | Empty the value, reset cursor, validation errors and suggestions. |
| `set_value(&mut self, value: impl Into<String>)` | Replace the value (clamped to `max_length`), cursor to the end. |
| `validate_now(&mut self, validator: impl Fn(&str) -> Result<(), String>)` | Run one validator now and store its error into `validation_error`. `validate` is the deprecated name. |
| `add_validator(&mut self, f: impl Fn(&str) -> Result<(), String> + 'static)` | Register a boxed validator. |
| `run_validators(&mut self)` | Run all validators; populates `errors()` and `validation_error`. |
| `errors(&self) -> &[String]` | All current validator errors. |
| `set_suggestions(&mut self, suggestions: Vec<String>)` | Replace suggestions and reset popup state. |
| `matched_suggestions(&self) -> Vec<&str>` | Suggestions whose prefix matches `value` (case-insensitive). |
| `focus_key(&self) -> u64` | Stable focus identity used by `text_input` (fresh on `Clone`). |

One recommended validation path each: standalone inputs use `add_validator`
+ `run_validators`; forms use `FormField::validate` (attached, run by
`form_field`). `validate_now` is for one-shot checks.

> **`Clone` note**: `TextInputState::clone()` produces a copy *without* registered
> validators. Validators are stored as `Box<dyn Fn>`, which is not `Clone`, so
> the cloned state starts with an empty validator list. This is intentional —
> re-register validators on the clone if you need them. Inherent fields
> (`value`, `cursor`, `placeholder`, `max_length`, `validation_error`,
> `masked`, `suggestions`, `suggestion_index`, `show_suggestions`, `inline`)
> are copied as expected.

### Minimal example

<!-- slt-check: {"name": "text_input_validators", "features": [], "context": "ui"} -->
```rust
let mut input = TextInputState::with_placeholder("email");
input.add_validator(|v| {
    if v.contains('@') { Ok(()) } else { Err("needs @".into()) }
});
ui.text_input(&mut input);
input.run_validators();
for err in input.errors() { ui.text(err).fg(Color::Red); }
```

## TextareaState

Source: `src/widgets/text_input.rs`.

Multi-line text area state. Pass with a row count to `Context::textarea`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `lines` | `Vec<String>` | One entry per logical line. |
| `cursor_row` | `usize` | Logical row of the cursor. |
| `cursor_col` | `usize` | Character column within the row. |
| `max_length` | `Option<usize>` | Max total character count. |
| `wrap_width` | `Option<u32>` | Soft-wrap column; `None` disables wrap. |
| `scroll_offset` | `usize` | First visible visual line (managed by `textarea()`). |

### Constructors

- `TextareaState::new() -> Self`
- `TextareaState::default() -> Self` (single blank line)

### Methods

| Signature | Description |
|-----------|-------------|
| `value(&self) -> String` | Join `lines` with `\n`. |
| `set_value(&mut self, text: impl Into<String>)` | Replace content, reset cursor and scroll. |
| `max_length(self, len: usize) -> Self` | Builder: cap total char count. |
| `word_wrap(self, width: u32) -> Self` | Builder: enable soft word-wrap. |

### Minimal example

<!-- slt-check: {"name": "textarea_state", "features": [], "context": "ui", "setup": "fn save(_: &str) {}"} -->
```rust
let mut area = TextareaState::new().word_wrap(60).max_length(2000);
ui.textarea(&mut area, 8);
if ui.button("Save").clicked { save(&area.value()); }
```

## CodeEditorState

Source: `src/widgets/text_input/code_editor.rs`.

State for `Context::code_editor`: a `TextareaState` (text, cursor,
selection, undo / redo) plus a highlight language, indentation settings and a
per-chunk highlight cache. Highlighting needs the `syntax-*` feature for the
language; without it the editor renders plain text and edits identically.

### Fields

All fields are private; use the accessors below. The wrapped
`TextareaState` is reachable through `textarea()` / `textarea_mut()`.

### Constructors

- `CodeEditorState::new(source: impl Into<String>) -> Self` (cursor at the start)
- `CodeEditorState::default() -> Self` (empty document)

### Methods

| Signature | Description |
|-----------|-------------|
| `lang(self, lang: impl Into<String>) -> Self` | Builder: highlight language (`"rust"`, `"py"`, `"json"`, ... as for `code_block`). |
| `set_lang(&mut self, lang: Option<String>)` / `language(&self) -> Option<&str>` | Change / read the language (`None` = plain text). |
| `tab_width(self, width: usize) -> Self` / `indent_width(&self) -> usize` | Spaces per indent level and tab-stop spacing for `\t` (default 4). |
| `hard_tabs(self, on: bool) -> Self` | Builder: Tab inserts `\t` instead of spaces. |
| `tab_indents(self, on: bool) -> Self` / `tabs_indent(&self) -> bool` | Builder: Tab / Shift+Tab indent while focused (default `true`); `false` keeps them for focus traversal. |
| `auto_indent(self, on: bool) -> Self` | Builder: Enter copies the line's indentation (default `true`). |
| `value(&self) -> String` / `set_value(&mut self, s)` | Read / replace the document (`set_value` resets cursor and history). |
| `lines(&self) -> &[String]` / `line_count(&self) -> usize` | Document lines. |
| `cursor(&self) -> (usize, usize)` / `set_cursor(&mut self, row, col)` | Cursor `(row, column)` in grapheme clusters. |
| `textarea(&self) -> &TextareaState` / `textarea_mut(&mut self)` | The editing core (selection, history, `scroll_offset`). |

### Highlighting cost

The document is highlighted in chunks that end before an unindented line that
follows a blank line (top-level items), capped at 128 lines. Only chunks that
intersect the viewport are highlighted, and each is cached by its exact text,
so a keystroke re-highlights one chunk. A block comment or string that
contains a blank line followed by an unindented line is highlighted as if a
new chunk started there.

Measured with `cargo bench --bench code_editor --features syntax-rust`
(2,000-line Rust file, 120x40 `TestBackend`, release build, Apple Silicon,
machine under load): a frame carrying one keystroke in the middle of the file
took 0.31 ms median and 0.37 ms p99, including input handling, highlighting,
layout and rendering. Re-highlighting the whole document took 9.8 ms per
call. Numbers vary with hardware; rerun the bench on yours.

### Minimal example

<!-- slt-check: {"name": "code_editor_state", "features": [], "context": "ui", "setup": "let source = String::from(\"fn main() {}\"); fn save(_: &str) {}"} -->
```rust
let mut editor = CodeEditorState::new(source).lang("rust").tab_width(4);
let r = ui.code_editor(&mut editor).line_numbers(true).h(20).show();
if r.changed { save(&editor.value()); }
```

## FormField

Source: `src/widgets/text_input.rs`.

One labeled input inside a `FormState`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `label` | `String` | Label shown above the input. |
| `input` | `TextInputState` | Backing input state. |
| `error` | `Option<String>` | Error rendered below the input. |

### Constructors

- `FormField::new(label: impl Into<String>) -> Self`
- `FormField::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `placeholder(self, p: impl Into<String>) -> Self` | Builder: set the nested input's placeholder. |
| `masked(self, on: bool) -> Self` / `password(self) -> Self` | Builder: mask the nested input. |
| `key(self, key: impl Into<String>) -> Self` | Builder: lookup key for `FormState::get` (defaults to the label). |
| `validate(self, f) -> Self` | Builder: attach a validator (run by `form_field` per `trigger`). |

### Minimal example

<!-- slt-check: {"name": "form_field_builders", "features": [], "context": "ui"} -->
```rust
let email = FormField::new("Email").key("email").placeholder("you@example.com");
let password = FormField::new("Password").masked(true);
let mut form = FormState::new().field(email).field(password);
ui.form_field(&mut form.fields[0]);
```

## FormState

Source: `src/widgets/text_input.rs`.

Multi-field form.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `fields` | `Vec<FormField>` | Ordered field list. |
| `submitted` | `bool` | Whether the form has been submitted successfully. |

### Constructors

- `FormState::new() -> Self`
- `FormState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `field(self, field: FormField) -> Self` | Builder: append a field. |
| `validate_all(&mut self) -> bool` | Run every field's attached validators; `true` when all pass. |
| `get(&self, key: &str) -> Option<&str>` | Read a field's value by key, then label. Survives reordering. |
| `field_mut(&mut self, key: &str) -> Option<&mut FormField>` | Mutable field lookup by key, then label. |
| `value(&self, index: usize) -> &str` | Positional read of the Nth field's value, `""` if out of range. Breaks when fields are reordered; prefer `get`. |
| `validate_with(&mut self, f: impl Fn(&FormState) -> Vec<(usize, String)>) -> bool` | Cross-field validation; `f` returns `(field index, message)` errors. |

The positional `FormState::validate(&[FormValidator])` was removed in 0.26:
attach validators to each field with `FormField::validate` and use
`validate_with` for cross-field rules.

### Minimal example

<!-- slt-check: {"name": "form_state_validate", "features": [], "context": "ui"} -->
```rust
let mut form = FormState::new()
    .field(FormField::new("Name").validate(validators::required("required")))
    .field(FormField::new("Email").key("email").validate(validators::email()));
if form.validate_all() {
    form.submitted = true;
    let email = form.get("email").unwrap_or_default();
    ui.text(format!("submitted {email}"));
}
```

## StaticOutput

Source: `src/widgets/runtime.rs`.

Buffer of static lines emitted above an inline TUI via `slt::run_static`.

### Fields

All fields are private.

### Constructors

- `StaticOutput::new() -> Self`
- `StaticOutput::default() -> Self`
- `StaticOutput::new().with_history_limit(limit: usize) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `println(&mut self, line: impl Into<String>)` | Append one line. |
| `lines(&self) -> &[String]` | The retained lines, oldest first. |
| `drain_new(&mut self) -> Vec<String>` | Drain lines added since the previous drain. |
| `clear(&mut self)` | Remove every line. |
| `set_history_limit(&mut self, limit: Option<usize>)` | Keep at most `limit` lines in `lines()`; `None` keeps all. |
| `history_limit(&self) -> Option<usize>` | The current limit. |

Without a limit every line stays in memory for the life of the value, which
is what `lines()` promises. A process that prints for hours should set one:
lines already written to the terminal stay in its scrollback either way.

### Minimal example

<!-- slt-check: {"name": "static_output", "features": ["crossterm"], "context": "module"} -->
```rust
fn main() -> std::io::Result<()> {
    let mut out = StaticOutput::new();
    out.println("Saved record 123");
    slt::run_static(&mut out, 1, |ui| { ui.text("working..."); })
}
```

## ListState

Source: `src/widgets/collections.rs`.

Selectable list.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `selected` | `usize` | **Deprecated in 0.26.** Current selection as a **view index**. Use `selected_index()`, `selected_view_index()`, `set_selected_index()`. |

Items and filter state are private because they are coupled to search and
viewport caches. Read or mutate them through the methods below.

### Two index spaces: view vs data

`ListState` uses two different indices, and they only coincide while no filter
is active:

- **View index** — position in the filtered list the user sees.
  `selected_view_index()` / `set_selected_view_index()` use it.
- **Data index** — position in the underlying `items()`. `selected_index()`,
  `set_selected_index()`, `item`, `insert_item`, `remove_item`, and `move_item`
  use data indices.

`visible_indices()` maps one to the other: `visible_indices()[view] == data`.
To delete the item the user sees highlighted, filter or not:

<!-- slt-check: {"name": "list_remove_selected", "features": [], "context": "ui", "setup": "let mut list = ListState::new(vec![\"a\", \"b\"]);"} -->
```rust
if let Some(removed) = list.remove_selected() { // Option<String>
    ui.text(format!("removed {removed}"));
}
```

`selected_index()` returns the highlighted item's data index (`None` when the
filtered view is empty), so `list.item(i)` / `list.move_item(i, ..)` act on the
right item. `selected_item()` performs the same mapping when you only need the
text. The public `selected` field is deprecated since 0.26: it is a view index,
so `list.remove_item(list.selected)` removes the wrong item under a filter.

### Constructors

- `ListState::new(items: Vec<impl Into<String>>) -> Self`
- `ListState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `set_items(&mut self, items: Vec<impl Into<String>>)` | Replace items and rebuild filtered view. |
| `items(&self) -> &[String]` | Read all underlying items. |
| `len(&self) -> usize` / `is_empty(&self) -> bool` | Inspect the underlying collection size. |
| `item(&self, index: usize) -> Option<&str>` | Checked access by data index. |
| `push_item(...)`, `insert_item(...)`, `remove_item(...)`, `clear_items()` | Mutate items while rebuilding cache-coupled state. |
| `filter(&self) -> &str` | Read the active filter. |
| `set_filter(&mut self, filter: impl Into<String>)` | Update filter and recompute visible indices. |
| `visible_indices(&self) -> &[usize]` | Indices into `items` that survive the filter. |
| `selected_item(&self) -> Option<&str>` | Text of the currently selected item. |
| `selected_index(&self) -> Option<usize>` / `set_selected_index(&mut self, data: usize) -> bool` | Read or set the selection by data index; `false` if the item is hidden or out of range. |
| `selected_view_index(&self) -> usize` / `set_selected_view_index(&mut self, view: usize) -> bool` | Read or set the selection by view position. |
| `remove_selected(&mut self) -> Option<String>` | Remove the highlighted item. |
| `with_item_heights(...)`, `set_item_heights(...)`, `clear_item_heights()` | Configure variable-height virtualization. |
| `move_item(&mut self, from: usize, to: usize) -> bool` | Reorder an item while preserving cache invariants. |

### Minimal example

<!-- slt-check: {"name": "list_state_filter", "features": [], "context": "ui"} -->
```rust
let mut list = ListState::new(vec!["apple", "banana", "cherry"]);
list.set_filter("an");
ui.list(&mut list);
if let Some(item) = list.selected_item() { println!("{item}"); }
```

## FilePickerState

Source: `src/widgets/collections.rs`.

Directory browser with extension and hidden-file filters.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `current_dir` | `PathBuf` | Directory currently being browsed. |
| `entries` | `Vec<FileEntry>` | Visible entries. |
| `selected` | `usize` | Index into `entries`. |
| `selected_file` | `Option<PathBuf>` | The file the user confirmed. |
| `show_hidden` | `bool` | Include dotfiles. |
| `extensions` | `Vec<String>` | Allowed extensions (lowercase, no dot). |
| `dirty` | `bool` | Set when the listing needs a new scan; stays set while a background scan runs. |

### Constructors

- `FilePickerState::new(dir: impl Into<PathBuf>) -> Self`
- `FilePickerState::default() -> Self` (current directory)

### Methods

| Signature | Description |
|-----------|-------------|
| `show_hidden(self, show: bool) -> Self` | Builder: include dotfiles. |
| `extensions(self, exts: &[&str]) -> Self` | Builder: restrict to given extensions. |
| `background_scan(self, on: bool) -> Self` | Builder (0.27.1): `file_picker` reads directories on a worker thread instead of the frame thread. Default `false`. |
| `selected_file(&self) -> Option<&PathBuf>` | The chosen file, if any. |
| `refresh(&mut self)` | Re-read the directory listing and retain errors in state. Always synchronous. |
| `try_refresh(&mut self) -> Result<(), FilePickerScanError>` | Fallible refresh for immediate control flow. Always synchronous; supersedes a background scan in flight. |
| `retry(&mut self)` | Mark the listing for another scan after a transient failure (a background scan in flight is superseded). |
| `scan_status(&self) -> FilePickerScanStatus` | Read listing freshness. |
| `scan_errors(&self) -> &[FilePickerScanError]` | Read all failures from the latest scan. |
| `last_error(&self) -> Option<&FilePickerScanError>` | Read the most recent scan failure. |

### Minimal example

<!-- slt-check: {"name": "file_picker_state", "features": [], "context": "ui"} -->
```rust
let mut picker = FilePickerState::new(".").extensions(&["rs", "toml"]);
picker.refresh();
ui.file_picker(&mut picker);
```

### Background scanning

`file_picker` reads the directory on the frame thread, so a network mount or a
directory with tens of thousands of entries stalls the frame for as long as
`read_dir` and the per-file metadata take. Since 0.27.1,
`background_scan(true)` moves that work to a worker thread: the frame that
needs a listing starts the scan and returns, the widget shows `(loading)` (or,
for a re-scan of the same directory, the previous entries under
`(stale; refresh pending)`) and asks the run loop for frames until the result
arrives. Entering another directory starts from an empty list rather than
showing the old entries under the new path.

<!-- slt-check: {"name": "file_picker_background_scan", "features": [], "context": "ui"} -->
```rust
let mut picker = FilePickerState::new(".").background_scan(true);
if ui.file_picker(&mut picker).changed {
    let _chosen = picker.selected_file();
}
```

A result that arrives after the picker moved to another directory or changed
its filters is discarded, and the worker stops early once no state is waiting
for it. A clone made while a scan runs shares it; each copy applies the result
on its own next frame. Where no thread can be started (`wasm32-unknown-unknown`)
the scan runs synchronously, as without the option. `refresh()` and
`try_refresh()` stay synchronous in both modes.

## FileEntry

Source: `src/widgets/collections.rs`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `name` | `String` | Base name. |
| `path` | `PathBuf` | Full path. |
| `is_dir` | `bool` | Directory flag. |
| `size` | `Option<u64>` | Size in bytes, or `None` for directories and unreadable metadata. |

### Constructors

- `FileEntry::default() -> Self`

### Methods

No additional methods beyond field access.

## TabsState

Source: `src/widgets/selection.rs`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `labels` | `Vec<String>` | Tab labels. |
| `selected` | `usize` | Index of the active tab. |

### Constructors

- `TabsState::new(labels: Vec<impl Into<String>>) -> Self`
- `TabsState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `selected_label(&self) -> Option<&str>` | Text of the active tab. |

### Minimal example

<!-- slt-check: {"name": "tabs_state", "features": [], "context": "ui"} -->
```rust
let mut tabs = TabsState::new(vec!["General", "Keys", "About"]);
ui.tabs(&mut tabs);
match tabs.selected_label() {
    Some("General") => ui.text("general pane"),
    Some("Keys") => ui.text("key bindings"),
    _ => ui.text("about pane"),
};
```

## TableState

Source: `src/widgets/collections.rs`.

Sortable, filterable, paginated table.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `selected` | `usize` | **Deprecated in 0.26.** Focused row as a **view index** (after filter + sort). Use `selected_index()`, `selected_view_index()`, `set_selected_index()`. |
| `multi_selected` | `HashSet<usize>` | Multi-selected rows, as view indices. Sorting, filtering and row edits remap them so they keep pointing at the same data rows; a row filtered out of the view loses its selection. |
| `sort_column` | `Option<usize>` | Active sort column. |
| `sort_ascending` | `bool` | Sort direction. |
| `page` | `usize` | Current page (0-based). |
| `page_size` | `usize` | Rows per page; `0` disables pagination. |
| `zebra` | `bool` | Alternating row backgrounds. |

Headers, rows, filter text, and width caches are private. Use the methods below
so filtering, sorting, selection, and width caches stay synchronized.

Like `ListState`, `TableState` has two index spaces. The focused row
(`selected_view_index()`) and `multi_selected` are **view** indices (after
filter and sort, absolute across pages); `selected_index()`, `row`,
`insert_row`, and `remove_row` use **data** indices into `rows()`. They differ
as soon as a filter or sort is active. Act on the highlighted row with:

<!-- slt-check: {"name": "table_remove_selected", "features": [], "context": "ui", "setup": "let mut table = TableState::new(vec![\"Name\"], vec![vec![\"Alice\"]]);"} -->
```rust
if let Some(removed) = table.remove_selected() { // Option<Vec<String>>
    ui.text(format!("removed {}", removed.join(", ")));
}
```

`selected_row()` and `selected_rows()` perform the same mapping for reads.
`set_selected_index()` / `set_selected_view_index()` also switch to the row's
page when pagination is on.

### Constructors

- `TableState::new(headers: Vec<impl Into<String>>, rows: Vec<Vec<impl Into<String>>>) -> Self`
- `TableState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `set_rows(&mut self, rows: Vec<Vec<impl Into<String>>>)` | Replace rows; clamps selection and rebuilds the filter cache. |
| `headers(&self) -> &[String]` / `set_headers(...)` | Read or replace column headers. |
| `rows(&self) -> &[Vec<String>]` / `row(index)` | Read all rows or one checked row. |
| `row_count(&self) -> usize` / `is_empty(&self) -> bool` | Inspect the underlying row collection. |
| `push_row(...)`, `insert_row(...)`, `remove_row(...)`, `clear_rows()` | Mutate rows while rebuilding cache-coupled state. |
| `filter(&self) -> &str` | Read the active filter. |
| `toggle_sort(&mut self, column: usize)` | Sort by column; toggles direction if already sorted. |
| `sort_by(&mut self, column: usize)` | Sort ascending by column. |
| `set_filter(&mut self, filter: impl Into<String>)` | Update filter; resets the page. |
| `clear_sort(&mut self)` | Clear any active sort. |
| `next_page(&mut self)` | Advance one page, clamped to last. |
| `prev_page(&mut self)` | Go back one page, clamped to 0. |
| `total_pages(&self) -> usize` | Pages given current filter and `page_size`. |
| `visible_indices(&self) -> &[usize]` | Row indices after filter + sort. |
| `selected_row(&self) -> Option<&[String]>` | The currently selected row. |
| `selected_index(&self) -> Option<usize>` / `set_selected_index(&mut self, data: usize) -> bool` | Read or set the focused row by data index (switches page when paged). |
| `selected_view_index(&self) -> usize` / `set_selected_view_index(&mut self, view: usize) -> bool` | Read or set the focused row by view position. |
| `remove_selected(&mut self) -> Option<Vec<String>>` | Remove the highlighted row. |
| `column_widths_spec(&mut self, specs: &[TableColumn])` | Configure per-column width policies. |
| `selected_rows(&self) -> Vec<&[String]>` | Resolve multi-selected rows in visible order. |
| `is_row_selected(&self, view_idx: usize) -> bool` | Check focused or multi-selected state. |
| `clear_selection(&mut self)` | Clear multi-selection. |

### Minimal example

<!-- slt-check: {"name": "table_state_sort", "features": [], "context": "ui"} -->
```rust
let mut table = TableState::new(
    vec!["Name", "Score"],
    vec![vec!["Alice", "95"], vec!["Bob", "72"]],
);
table.sort_by(1);
ui.table(&mut table);
```

## ScrollState

Source: `src/widgets/layout.rs`.

Vertical scroll bookkeeping for `Context::scrollable`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `offset` | `usize` | First visible row. |
| `offset_x` | `usize` | First visible horizontal column. |
| `dragging` | `bool` | Whether the scrollbar thumb is being dragged. |
| `follow_focus` | `bool` | Default `true`: reveal focused children/carets when their layout changes; disable for manual positioning. |

### Constructors

- `ScrollState::new() -> Self`
- `ScrollState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `can_scroll_up(&self) -> bool` | `offset > 0`. |
| `max_offset(&self) -> usize`, `max_offset_x(&self) -> usize` | Bounds from the latest viewport binding, including leading clipping. |
| `can_scroll_down(&self) -> bool` | Content extends past the viewport. |
| `content_height(&self) -> u32` | Total content rows. |
| `viewport_height(&self) -> u32` | Visible rows. |
| `progress_ratio(&self) -> f64` | Scroll progress in `[0.0, 1.0]`. |
| `scroll_up(&mut self, amount: usize)` | Clamp to 0. |
| `scroll_down(&mut self, amount: usize)` | Clamp to max offset. |
| `set_offset(&mut self, offset: usize)` | Set and clamp the vertical offset. |
| `can_scroll_left/right`, `content_width`, `viewport_width`, `progress_x` | Inspect horizontal scrolling. |
| `scroll_left/right`, `set_highlights`, `highlights`, `highlight_next/previous` | Horizontal and highlighted-range navigation. |

`max_offset()` / `max_offset_x()` include leading clipping, so use them instead
of assuming the maximum equals content extent minus visible extent.

Use one `ScrollState` per scrollable container; a clone has its own binding
identity. With `follow_focus` on, layout corrections render against the
current geometry and are written back into the state on its next binding,
unless application code changed the offset in between. Set
`follow_focus = false` to keep the position fully application-controlled.

## SelectState

Source: `src/widgets/selection.rs`.

Dropdown.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `selected` | `usize` | Selected option, as a data index into `items()`. The type-to-filter query never changes its meaning. |
| `open` | `bool` | Whether the dropdown is expanded. |
| `placeholder` | `String` | Fallback label when `items` is empty. |
| `filter` | `String` | Live type-to-filter query while open. |

Option storage, the internal cursor and the open list's scroll offset are
private. Use `items()` and `set_items()` to preserve cursor and selection
bounds.

### Constructors

- `SelectState::new(items: Vec<impl Into<String>>) -> Self`
- `SelectState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `items(&self) -> &[String]` | Read all option labels. |
| `len(&self) -> usize` / `is_empty(&self) -> bool` | Inspect the option count. |
| `set_items(&mut self, items: Vec<impl Into<String>>)` | Replace options and clamp selection state. |
| `placeholder(self, p: impl Into<String>) -> Self` | Builder: set placeholder. |
| `selected_item(&self) -> Option<&str>` | Currently selected label. |

### Minimal example

<!-- slt-check: {"name": "select_state", "features": [], "context": "ui"} -->
```rust
let mut dropdown = SelectState::new(vec!["Low", "Medium", "High"])
    .placeholder("select priority");
ui.select(&mut dropdown);
```

Since 0.26 the open list floats in an overlay below the trigger (above it near
the bottom edge) instead of pushing the following widgets down. A click
outside closes it and does not reach the widget underneath. Since 0.27.1 a
list longer than the panel scrolls to keep the highlighted row visible: Up /
Down, the mouse wheel over the list, type-to-filter and reopening at a far
`selected` all bring that row into view, and a click picks the row drawn under
the pointer.

## MenuState

Source: `src/widgets/overlay.rs`.

Context menu for `ui.context_menu(&mut menu, &trigger_response)`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `items` | `Vec<MenuItem>` | Menu entries. Edit while the menu is closed. |

Open state, anchor and keyboard cursor are private.

### Constructors

- `MenuState::new(items: Vec<MenuItem>) -> Self`
- `MenuState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `is_open(&self) -> bool` | Whether the menu is open. |
| `open_at(&mut self, anchor: Rect)` | Open programmatically below `anchor` (a zero-size rect opens at that cell). |
| `close(&mut self)` | Close the menu and any submenu. |
| `cursor(&self) -> Option<usize>` | Highlighted entry in the innermost open level. |

### MenuItem

`MenuItem::new(id, label)` is an action; `MenuItem::separator()` a rule;
`MenuItem::submenu(id, label, children)` opens a nested menu. Chain
`.shortcut("Ctrl+S")` (display-only hint) and `.disabled(bool)`. Public
fields: `id`, `label`, `shortcut`, `disabled`, `children`; `is_separator()`
and `has_submenu()` inspect the kind.

### Minimal example

<!-- slt-check: {"name": "context_menu_state", "features": [], "context": "ui"} -->
```rust
let mut menu = MenuState::new(vec![
    MenuItem::new("copy", "Copy").shortcut("Ctrl+C"),
    MenuItem::separator(),
    MenuItem::new("delete", "Delete").disabled(true),
]);
let row = ui.button("notes.md").show();
if let Some(id) = ui.context_menu(&mut menu, &row) {
    ui.notify(&format!("ran {id}"), ToastLevel::Info); // run the command named `id`
}
```

One `MenuState` can serve every row of a list: the open menu is handled once
per frame, and the row whose call turned `is_open()` from `false` to `true`
is the one that opened it.

## MenuBarState

Source: `src/widgets/overlay.rs`.

Application menu bar for `ui.menu_bar(&mut bar)`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `menus` | `Vec<(String, Vec<MenuItem>)>` | `(title, entries)` per menu, in display order. |

Active / open state, the selected title and the dropdown cursor are private.

### Constructors

- `MenuBarState::new(menus: impl IntoIterator<Item = (impl Into<String>, Vec<MenuItem>)>) -> Self`
- `MenuBarState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `titles(&self) -> impl Iterator<Item = &str>` | Menu titles in order. |
| `is_active(&self) -> bool` | Whether the bar holds the keyboard (after `F10`, `Alt+letter` or a title click). |
| `is_open(&self) -> bool` | Whether a dropdown is open. |
| `selected(&self) -> usize` | Highlighted title. |
| `close(&mut self)` | Deactivate the bar and close its dropdown. |

### Minimal example

<!-- slt-check: {"name": "menu_bar_state", "features": [], "context": "ui"} -->
```rust
let mut bar = MenuBarState::new(vec![
    ("File", vec![MenuItem::new("open", "Open"), MenuItem::new("quit", "Quit")]),
    ("Help", vec![MenuItem::new("about", "About")]),
]);
if let Some(id) = ui.menu_bar(&mut bar) {
    if id == "quit" { ui.quit(); } // run the command named `id`
}
```

## RadioState

Source: `src/widgets/selection.rs`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `items` | `Vec<String>` | Option labels. |
| `selected` | `usize` | Current selection. |

### Constructors

- `RadioState::new(items: Vec<impl Into<String>>) -> Self`
- `RadioState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `selected_item(&self) -> Option<&str>` | Current label. |

## MultiSelectState

Source: `src/widgets/selection.rs`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `cursor` | `usize` | Keyboard focus cursor. |
| `selected` | `HashSet<usize>` | Checked indices. |

Option storage and the window offset are private. Use `items()` and
`set_items()` so stale selected indices are pruned.

### Constructors

- `MultiSelectState::new(items: Vec<impl Into<String>>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `items(&self) -> &[String]` | Read all option labels. |
| `len(&self) -> usize` / `is_empty(&self) -> bool` | Inspect the option count. |
| `set_items(&mut self, items: Vec<impl Into<String>>)` | Replace options and synchronize selection. |
| `selected_items(&self) -> Vec<&str>` | Selected labels in ascending-index order. |
| `toggle(&mut self, index: usize)` | Add or remove `index` from `selected`. |
| `max_visible(self, rows: usize) -> Self` | Builder (0.27.1): draw at most `rows` options, windowed around the cursor, plus a dim `first-last / total` line when the list is longer. Clicks and the mouse wheel work through the window. Default: every option is drawn, so an enclosing `scrollable` sees the whole list. |

### Minimal example

<!-- slt-check: {"name": "multi_select_state", "features": [], "context": "ui"} -->
```rust
let mut ms = MultiSelectState::new(vec!["bold", "italic", "underline"]);
ms.toggle(0);
ui.multi_select(&mut ms);
```

A long list in a fixed space:

<!-- slt-check: {"name": "multi_select_max_visible", "features": [], "context": "ui"} -->
```rust
let fonts: Vec<String> = (1..=200).map(|i| format!("font {i}")).collect();
let mut picker = MultiSelectState::new(fonts).max_visible(8);
ui.multi_select(&mut picker);
```

## TreeNode

Source: `src/widgets/collections.rs`.

One node in a hierarchical tree.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `label` | `String` | Display label. |
| `children` | `Vec<TreeNode>` | Child nodes. |
| `expanded` | `bool` | Whether children are visible. |

### Constructors

- `TreeNode::new(label: impl Into<String>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `expanded(self) -> Self` | Builder: mark as expanded. |
| `children(self, children: Vec<TreeNode>) -> Self` | Builder: set children. |
| `is_leaf(&self) -> bool` | `true` when there are no children. |

## TreeState

Source: `src/widgets/collections.rs`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `nodes` | `Vec<TreeNode>` | Root nodes. |
| `selected` | `usize` | Row index in the flattened visible tree. |

### Constructors

- `TreeState::new(nodes: Vec<TreeNode>) -> Self`

### Methods

The user-facing tree API is built on the public fields plus `TreeNode`
helpers above; `TreeState` itself exposes only `new`. Internal expand
and flatten helpers are `pub(crate)` and called by `Context::tree`.

### Minimal example

<!-- slt-check: {"name": "tree_state", "features": [], "context": "ui"} -->
```rust
let root = TreeNode::new("project").expanded().children(vec![
    TreeNode::new("src").children(vec![TreeNode::new("main.rs")]),
    TreeNode::new("Cargo.toml"),
]);
let mut tree = TreeState::new(vec![root]);
ui.tree(&mut tree);
```

## DirectoryTreeState

Source: `src/widgets/collections.rs`.

Directory-flavored tree with icon toggle.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `tree` | `TreeState` | Underlying tree state. |
| `show_icons` | `bool` | Whether to render file icons. |

### Constructors

- `DirectoryTreeState::new(nodes: Vec<TreeNode>) -> Self`
- `DirectoryTreeState::from_paths(paths: &[&str]) -> Self` (slash-delimited paths, e.g. `"src/main.rs"`)
- `DirectoryTreeState::default() -> Self` (empty)

### Methods

| Signature | Description |
|-----------|-------------|
| `selected_label(&self) -> Option<&str>` | Label of the currently selected node. |

### Minimal example

<!-- slt-check: {"name": "directory_tree_state", "features": [], "context": "ui"} -->
```rust
let mut dt = DirectoryTreeState::from_paths(&[
    "src/main.rs", "src/lib.rs", "Cargo.toml",
]);
ui.directory_tree(&mut dt);
```

## PaletteCommand

Source: `src/widgets/commanding.rs`.

One entry in a command palette.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `label` | `String` | Primary label. |
| `description` | `String` | Supplemental description. |
| `shortcut` | `Option<String>` | Keyboard hint text. |

### Constructors

- `PaletteCommand::new(label: impl Into<String>, description: impl Into<String>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `shortcut(self, s: impl Into<String>) -> Self` | Builder: attach a shortcut hint. |

## CommandPaletteState

Source: `src/widgets/commanding.rs`.

Modal palette with fuzzy search.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `input` | `String` | Current search query. |
| `cursor` | `usize` | Cursor into `input`. |
| `open` | `bool` | Whether the modal is visible. |
| `last_selected` | `Option<usize>` | Last confirmed command index. Consume after `response.changed`. |

Command storage, the filtered-selection cache, the selection and the list's
scroll position are private. Mutate commands through the synchronization
methods below. `Context::command_palette` lays out only the rows that fit on
the screen and scrolls them to keep the selected row visible.

### Constructors

- `CommandPaletteState::new(commands: Vec<PaletteCommand>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `commands(&self) -> &[PaletteCommand]` | Read all commands. |
| `set_commands(&mut self, commands: Vec<PaletteCommand>)` | Replace commands and synchronize cached state. |
| `push_command(...)`, `remove_command(...)`, `clear_commands()` | Mutate commands while invalidating filter state. |
| `toggle(&mut self)` | Open or close; resets input when opening. |

### Minimal example

<!-- slt-check: {"name": "command_palette_state", "features": [], "context": "ui", "setup": "fn run(_: usize) {}"} -->
```rust
let mut palette = CommandPaletteState::new(vec![
    PaletteCommand::new("Open File", "Pick a file").shortcut("Ctrl+O"),
]);
if ui.key_mod('p', KeyModifiers::CONTROL) { palette.toggle(); }
let r = ui.command_palette(&mut palette);
if r.changed { if let Some(i) = palette.last_selected { run(i); } }
```

## StreamingTextState

Source: `src/widgets/rich.rs`.

Plain-text streaming buffer.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `content` | `String` | Accumulated text. |
| `streaming` | `bool` | Whether the stream is still active. |

### Constructors

- `StreamingTextState::new() -> Self`
- `StreamingTextState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `push(&mut self, chunk: &str)` | Append a chunk. |
| `finish(&mut self)` | Mark the stream complete. |
| `start(&mut self)` | Begin a fresh session, clearing previous content. |
| `clear(&mut self)` | Wipe everything. |

## StreamingMarkdownState

Source: `src/widgets/rich.rs`.

Streaming markdown buffer with fenced-code awareness.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `content` | `String` | Accumulated markdown. |
| `streaming` | `bool` | Stream active flag. |
| `cursor_visible` | `bool` | Blink state for the typing indicator. |
| `cursor_tick` | `u64` | Cursor animation tick. |
| `in_code_block` | `bool` | Whether the parser is inside a fenced block. |
| `code_block_lang` | `String` | Language label of the active fenced block. |

### Constructors

- `StreamingMarkdownState::new() -> Self`
- `StreamingMarkdownState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `push(&mut self, chunk: &str)` | Append a chunk. |
| `start(&mut self)` | Begin a fresh session. |
| `finish(&mut self)` | Mark complete; hides the typing cursor. |
| `clear(&mut self)` | Reset state. |

## ScreenState

Source: `src/widgets/commanding.rs`.

Navigation stack for multi-screen apps. Used with `Context::screen`.

### Fields

All fields are private. Use the methods below to read and mutate state.

### Constructors

- `ScreenState::new(initial: impl Into<String>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `current(&self) -> &str` | Top-of-stack screen name. |
| `push(&mut self, name: impl Into<String>)` | Navigate forward. |
| `pop(&mut self)` | Navigate back; preserves the root screen. |
| `depth(&self) -> usize` | Stack size. |
| `can_pop(&self) -> bool` | `true` when more than one screen is pushed. |
| `reset(&mut self)` | Truncate to the root screen. |
| `contains(&self, name: &str) -> bool` | Whether `name` is on the stack. |
| `remove_inactive(&mut self, name: &str) -> bool`, `retain_inactive(&mut self, keep)` | Drop the saved focus of screens off the stack. |
| `focus_state_count(&self) -> usize` | Screens with saved focus. |

A screen keeps its hook slots and saved focus after it is popped. Release
screens that will not come back with `Context::remove_screen_state` /
`Context::retain_screen_state` (both hook slots and focus; see
[Releasing keyed and per-screen state](../guide/02-state.md#releasing-keyed-and-per-screen-state)).

### Minimal example

<!-- slt-check: {"name": "screen_state", "features": [], "context": "ui"} -->
```rust
let mut screens = ScreenState::new("home");
if ui.button("Settings").clicked { screens.push("settings"); }
if screens.current() == "settings" && ui.button("Back").clicked {
    screens.pop();
}
```

## ModeState

Source: `src/widgets/commanding.rs`.

Named modes, each containing an independent `ScreenState`.

### Fields

All fields are private.

### Constructors

- `ModeState::new(mode: impl Into<String>, screen: impl Into<String>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `add_mode(&mut self, mode: impl Into<String>, screen: impl Into<String>)` | Register a mode with its root screen. |
| `switch_mode(&mut self, mode: impl Into<String>)` | Switch; panics if the mode is unknown. |
| `try_switch_mode(&mut self, mode: impl Into<String>) -> bool` | Non-panicking variant that returns `false` for unknown modes. |
| `active_mode(&self) -> &str` | Current mode name. |
| `screens(&self) -> &ScreenState` | Immutable view of the active mode's screen stack. |
| `screens_mut(&mut self) -> &mut ScreenState` | Mutable view of the active mode's screen stack. |

### Minimal example

<!-- slt-check: {"name": "mode_state", "features": [], "context": "ui"} -->
```rust
let mut modes = ModeState::new("app", "home");
modes.add_mode("settings", "general");
if ui.key('2') { modes.try_switch_mode("settings"); }
modes.screens_mut().push("advanced");
```

## ToolApprovalState

Source: `src/widgets/rich.rs`.

Human-in-the-loop approval prompt for an AI tool call.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `tool_name` | `String` | Name of the tool. |
| `description` | `String` | What the tool will do. |
| `action` | `ApprovalAction` | Current status. |

### Constructors

- `ToolApprovalState::new(tool_name: impl Into<String>, description: impl Into<String>) -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `reset(&mut self)` | Set `action` back to `Pending`. |

### Related enum

`ApprovalAction` has variants `Pending`, `Approved`, `Rejected`.

## DiffState

Source: `src/widgets/rich/diff.rs`.

Parsed unified diff plus review state (collapsed hunks, per-hunk decisions,
cursor) for `Context::diff`. Parse once with `from_unified` and keep the
state across frames.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `keys` | `DiffKeys` | Key bindings used while the viewer is focused (`up`, `down`, `next_hunk`, `prev_hunk`, `toggle`, `accept`, `reject`, each a `Vec<KeyCode>`). |

### Constructors

- `DiffState::new() -> Self` (also `Default`) — empty diff.
- `DiffState::from_unified(patch: &str) -> Result<Self, DiffParseError>` —
  parse multi-file unified / `git diff` output. Malformed input returns
  `DiffParseError` (`.line()`, `.kind()`); it never panics.

### Methods

| Signature | Description |
|-----------|-------------|
| `to_unified(&self) -> String` | Write the parsed patch back as unified diff text. |
| `files(&self) -> &[DiffFile]` | Parsed files in patch order. |
| `is_empty(&self) -> bool` | `true` when the patch has no files. |
| `hunk_count(&self) -> usize` | Total hunks across all files. |
| `hunk_ids(&self) -> impl Iterator<Item = HunkId>` | Every hunk id in patch order. |
| `hunk(&self, id: HunkId) -> Option<&DiffHunk>` | The hunk for `id`. |
| `decision(&self, id: HunkId) -> Option<HunkDecision>` | Stored decision, `None` when out of range. |
| `set_decision(&mut self, id: HunkId, decision: HunkDecision) -> bool` | Set a decision; not reported in `DiffResponse::hunk_actions`. |
| `is_collapsed(&self, id: HunkId) -> bool` | Whether the hunk body is hidden. |
| `set_collapsed(&mut self, id: HunkId, collapsed: bool) -> bool` | Collapse or expand one hunk. |
| `collapse_all(&mut self)` / `expand_all(&mut self)` | Collapse or expand every hunk. |
| `focused_hunk(&self) -> Option<HunkId>` | Hunk under the cursor. |
| `focus_hunk(&mut self, id: HunkId) -> bool` | Move the cursor to a hunk header. |

### Related types

- `HunkId { file, hunk }` indexes `files()[file].hunks[hunk]`.
- `HunkDecision`: `Pending` (default), `Accepted`, `Rejected`.
- `HunkAction`: `Accept`, `Reject` — reported once per change in
  `DiffResponse::hunk_actions`, alongside `toggled` and `focused_hunk`.
- `DiffLayout`: `Unified` (default), `Split`.
- `DiffColors { added_bg, removed_bg, hunk_fg }` overrides the theme-derived
  colors.
- Model types in `slt::widgets`: `DiffFile`, `DiffHunk`, `DiffLine`,
  `DiffLineKind`, `DiffFileStatus`.

## ContextItem

Source: `src/widgets/rich.rs`.

Entry in a context bar for AI chat UIs.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `label` | `String` | Display label. |
| `tokens` | `usize` | Token count or size indicator. |

### Constructors

- `ContextItem::new(label: impl Into<String>, tokens: usize) -> Self`

### Methods

None beyond the constructor.

## RichLogState

Source: `src/widgets/rich.rs`.

Multi-style append-only log.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `auto_scroll` | `bool` | Follow the tail when new rows arrive. |
| `max_entries` | `Option<usize>` | Optional deque retention cap (`None` = unbounded). |

### Constructors

- `RichLogState::new() -> Self` — bounded at `RichLogState::DEFAULT_MAX_ENTRIES`
  (10,000 entries). Older entries are dropped from the front when the cap is
  exceeded. **Recommended default for long-running apps** to prevent unbounded
  memory growth.
- `RichLogState::new_unbounded() -> Self` — opt-in unbounded log
  (`max_entries = None`). Use only when the host explicitly bounds growth
  elsewhere (e.g. you call `clear()` periodically or cap entries upstream).
- `RichLogState::default() -> Self` — same as `new()` (bounded at 10,000).

### Associated constants

- `RichLogState::DEFAULT_MAX_ENTRIES: usize = 10_000`

### Methods

| Signature | Description |
|-----------|-------------|
| `push(&mut self, text: impl Into<String>, style: Style)` | Append one styled entry. |
| `push_plain(&mut self, text: impl Into<String>)` | Append with default style. |
| `push_segments(&mut self, segments: Vec<(String, Style)>)` | Append a mixed-style entry; honors `max_entries` and `auto_scroll`. |
| `push_entry(&mut self, entry: RichLogEntry)` | Append a pre-built entry while enforcing retention. |
| `clear(&mut self)` | Remove everything and reset scroll. |
| `len(&self) -> usize` | Entry count. |
| `is_empty(&self) -> bool` | `true` when there are no entries. |
| `entries(&self)` / `entries_mut(&mut self)` | Iterate oldest-to-newest without exposing storage. |
| `entry(&self, index)` / `entry_mut(&mut self, index)` | Checked indexed access. |

### Related type

`RichLogEntry { pub segments: Vec<(String, Style)> }`.

## CalendarState

Source: `src/widgets/collections.rs`.

Date picker.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `year` | `i32` | Displayed year. |
| `month` | `u32` | Displayed month (1–12). |
| `selected_day` | `Option<u32>` | Day number of the selected date. The month it belongs to comes from `selected_date()`, which stays put while the view pages to other months. |

### Constructors

- `CalendarState::new() -> Self` (current month)
- `CalendarState::from_ym(year: i32, month: u32) -> Self`
- `CalendarState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `with_range(&mut self) -> &mut Self` | Switch to date-range selection. |
| `with_time(&mut self) -> &mut Self` | Enable time selection. |
| `mode(&self) -> CalendarSelect` | Read the active selection mode. |
| `selected_date(&self) -> Option<(i32, u32, u32)>` | Returns `(year, month, day)` when a day is selected. |
| `set_selected_date(&mut self, year: i32, month: u32, day: u32) -> bool` | Select a date in any month; `false` for a date that does not exist. |
| `selected_range(&self) -> Option<(CalDate, CalDate)>` | Read the normalized selected range. |
| `selected_time(&self) -> Option<(u8, u8)>` | Read the selected hour and minute. |
| `set_time(&mut self, hour: u8, minute: u8) -> &mut Self` | Set the time shown and returned (clamped to 23:59). The widget has no key bindings for the time; the app sets it. |
| `prev_month(&mut self)` | Move view back one month. |
| `next_month(&mut self)` | Move view forward one month. |

### Minimal example

<!-- slt-check: {"name": "calendar_state", "features": [], "context": "ui"} -->
```rust
let mut cal = CalendarState::new();
ui.calendar(&mut cal);
if let Some((y, m, d)) = cal.selected_date() { println!("{y}-{m:02}-{d:02}"); }
```

## SpinnerState

Source: `src/widgets/feedback.rs`.

Tick-driven spinner.

### Fields

Internal character set only.

### Constructors

- `SpinnerState::dots() -> Self` — braille dots
- `SpinnerState::line() -> Self` — ASCII bar (`| / - \`)
- `SpinnerState::default() -> Self` — equivalent to `dots`

### Methods

| Signature | Description |
|-----------|-------------|
| `frame(&self, tick: u64) -> char` | Character for the given frame tick. |

### Minimal example

<!-- slt-check: {"name": "spinner_state", "features": [], "context": "ui"} -->
```rust
let spinner = SpinnerState::dots();
let ch = spinner.frame(ui.tick());
ui.text(format!("{ch} Loading..."));
```

## ToastState

Source: `src/widgets/feedback.rs`.

Stack of timed toast notifications. Pass to `Context::toast` each frame.
Durations are counted in rendered frames (ticks), so their wall-clock length
follows the frame rate: 30 ticks is about half a second at the default 16 ms
tick rate and three seconds at 100 ms. For a toast that lasts a fixed time,
use `Context::notify_for(message, level, duration)`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `messages` | `Vec<ToastMessage>` | Active messages, oldest first. |

### Constructors

- `ToastState::new() -> Self`
- `ToastState::default() -> Self`

### Methods

| Signature | Description |
|-----------|-------------|
| `info(&mut self, text: impl Into<String>, tick: u64)` | Push an info toast for 30 ticks. |
| `success(&mut self, text: impl Into<String>, tick: u64)` | Push a success toast for 30 ticks. |
| `warning(&mut self, text: impl Into<String>, tick: u64)` | Push a warning toast for 50 ticks. |
| `error(&mut self, text: impl Into<String>, tick: u64)` | Push an error toast for 80 ticks. |
| `push(&mut self, text: impl Into<String>, level: ToastLevel, tick: u64, duration_ticks: u64)` | Push a toast with a custom level and duration. |
| `cleanup(&mut self, current_tick: u64)` | Drop expired messages. Called automatically by `Context::toast`. |

### Related types

- `ToastMessage { pub text, level, created_tick, duration_ticks }` — impls `Default`.
- `ToastLevel` with variants `Info`, `Success`, `Warning`, `Error`.
- `AlertLevel` with variants `Info`, `Success`, `Warning`, `Error` (non-exhaustive). Used by alert widgets rather than toasts.

### Minimal example

<!-- slt-check: {"name": "toast_state", "features": [], "context": "ui"} -->
```rust
let mut toasts = ToastState::new();
if ui.key('s') { toasts.success("Saved", ui.tick()); }
ui.toast(&mut toasts);
```

## ButtonVariant

Source: `src/widgets/selection.rs`.

Visual variant accepted by `ui.button(label).variant(..)`. It composes with
`.colors(&WidgetColors)`, which layers literal overrides on top of the variant.


### Variants

- `Default` — theme text color, primary when focused (same as `button()`).
- `Primary` — primary color background with contrasting text.
- `Danger` — error color for destructive actions.
- `Outline` — bordered appearance without fill.

`#[non_exhaustive]` — do not `match` without a wildcard arm. Derives
`Default` (to `Default`), `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`,
`Debug`.

## Trend

Source: `src/widgets/display.rs`.

### Variants

- `Up` — positive movement.
- `Down` — negative movement.

`#[non_exhaustive]`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Debug`.

## NumberInputState

Source: `src/widgets/text_input.rs`.

Editable numeric stepper with normalized bounds.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `value` | `f64` | Committed value. |
| `min` / `max` | `f64` | Inclusive normalized range. |
| `step` | `f64` | Per-action increment. |
| `integer` | `bool` | Round and render as a whole number. |
| `editing` | `Option<String>` | In-progress typed buffer. |
| `parse_error` | `Option<String>` | Latest typed-value parse error. |

### Constructors and methods

- `NumberInputState::new(value: f64, min: f64, max: f64) -> Self`
- `NumberInputState::integer(value: i64, min: i64, max: i64) -> Self`
- `step(self, step: f64) -> Self`
- `normalize(&mut self)` after direct public-field mutation
- `clamped(&self) -> f64`

## PaginatorState

Source: `src/widgets/collections.rs`.

Standalone page navigation for arbitrary data.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `total_items` | `usize` | Total item count. |
| `per_page` | `usize` | Items per page, normalized to at least 1 by methods. |
| `page` | `usize` | Current zero-based page. |
| `style` | `PaginatorStyle` | `Dots` or compact `Arabic` rendering. |

### Constructors and methods

- `PaginatorState::new(total_items: usize, per_page: usize) -> Self`
- `total_pages(&self) -> usize` and `page_bounds(&self) -> (usize, usize)`
- `next_page(&mut self)`, `prev_page(&mut self)`, `set_page(&mut self, page: usize)`
- `set_total_items(&mut self, total: usize)` and `set_per_page(&mut self, per_page: usize)`

## SplitPaneState

Source: `src/widgets/layout.rs`.

Shared state for `Context::split_pane` and `Context::vsplit_pane`.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `ratio` | `f64` | Fraction assigned to the first pane. |
| `dragging` | `bool` | Whether the divider is being dragged. |
| `min_ratio` | `f64` | Minimum fraction assigned to either pane. |

### Constructors and methods

- `SplitPaneState::new(ratio: f64) -> Self`
- `SplitPaneState::default() -> Self` (ratio 0.5)
- `with_min_ratio(self, min: f64) -> Self`
- `set_ratio(&mut self, ratio: f64)`

## ColorPickerState

Source: `src/widgets/selection.rs`.

Palette-grid and hex-entry color selection.

### Fields

| Field | Type | Purpose |
|-------|------|---------|
| `colors` | `Vec<Color>` | Row-major palette swatches. |
| `columns` | `usize` | Swatches per row. |
| `selected` | `usize` | Selected palette index. |
| `mode` | `PickerMode` | `Palette` or `Hex`. |
| `hex_input` | `TextInputState` | Backing field for hex mode. |

### Constructors and methods

- `ColorPickerState::new(colors: Vec<Color>) -> Self`
- `ColorPickerState::tailwind() -> Self`
- `columns(self, n: usize) -> Self`
- `selected(&self) -> Color` — in `Hex` mode a valid parsed `#RRGGBB` / `#RGB`
  value wins; otherwise the highlighted swatch (`Color::Reset` if the palette is empty)

## ChordState

Source: `src/widgets/commanding.rs`.

All fields are private and there are no user-facing methods. `Context` owns the
default-constructed state across frames; callers use `Context::key_chord`,
`Context::key_chord_timeout` (timeout in ticks) and `Context::key_chord_within`
(timeout in frame-clock time) rather than constructing or mutating it
directly.

## SchedulerState

Source: `src/widgets/runtime.rs`.

All fields and methods are crate-internal. `Context` owns the default-constructed
timer and exclusive-claim state across frames; callers use `Context::schedule`,
`Context::every`, their keyed variants, and `Context::exclusive`.

## Coverage contract

Public method counts are intentionally not copied into this guide: they drift
as soon as a state type gains a method. Rustdoc is the authoritative inventory,
and repository contract tests compile maintained snippets and compare advertised
commands with Cargo metadata. A public method missing from this guide remains a
documentation bug, but a stale hand-count cannot hide it.

## See also

- [Widget Guide](widgets.md) — widget catalog and quick state table
- [Patterns guide](../guide/03-patterns.md) — how to combine state types with container layout
- [AI guide](ai-guide.md) — general rules for AI agents
- [State guide](../guide/02-state.md#the-previous-frame-rule) — when `Response.rect` is valid
