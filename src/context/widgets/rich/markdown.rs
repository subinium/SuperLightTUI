//! The `markdown` widget: block parsing (headings, lists, quotes, code,
//! tables) and inline segments (emphasis, code, links).
//!
//! Rendering is split in two. [`MarkdownDoc`] parses the text into a flat
//! list of [`MarkdownOp`]s, and [`Context::markdown`] replays those through
//! the ordinary widget calls. The parsed form is kept in a process-wide
//! cache, so a frame that shows the same text again only replays, and text
//! that grew by appending is parsed from its last finished block onward.

use super::*;
use crate::context::widgets::media::{CacheLimits, FrameCache, FrameStamp, NO_SOURCE, lock_cache};
use crate::syntax::HighlightedLines;
use crate::widgets::{ContentFingerprint, MarkdownThemeKey};
use std::sync::{Arc, Mutex};

/// Inline markdown segment — text, link, or image reference.
enum MdInline {
    Text(String),
    Link { text: String, url: String },
    Image { alt: String },
}

/// One inline piece of a parsed line.
#[derive(Debug, PartialEq)]
enum MarkdownSpan {
    /// Recorded with `ui.styled`.
    Styled(String, Style),
    /// Recorded with `ui.link`.
    Link { text: String, url: String },
}

/// One recorded element of a parsed document. Each variant names the widget
/// call that replays it, so replaying is the same sequence of calls a direct
/// render would make.
#[derive(Debug, PartialEq)]
enum MarkdownOp {
    /// `ui.text(" ")`: an empty line.
    Blank,
    /// `ui.styled(text, style)`.
    Styled(String, Style),
    /// `ui.text(text).wrap().fg(color)`: a paragraph without inline markup.
    Wrapped(String, Color),
    /// `ui.line(..)` holding the spans.
    Line(Vec<MarkdownSpan>),
    /// `ui.line_wrap(..)` holding the spans.
    LineWrap(Vec<MarkdownSpan>),
    /// A closed code fence. `highlighted` is shared with the syntax cache;
    /// `plain` holds the raw lines only when the language has no highlighter.
    Code {
        highlighted: Option<Arc<HighlightedLines>>,
        plain: Vec<String>,
    },
}

impl MarkdownSpan {
    fn heap_bytes(&self) -> usize {
        match self {
            Self::Styled(text, _) => text.capacity(),
            Self::Link { text, url } => text.capacity() + url.capacity(),
        }
    }
}

impl MarkdownOp {
    /// Heap bytes this element keeps alive, for the cache budget.
    fn heap_bytes(&self) -> usize {
        match self {
            Self::Blank => 0,
            Self::Styled(text, _) | Self::Wrapped(text, _) => text.capacity(),
            Self::Line(spans) | Self::LineWrap(spans) => spans
                .iter()
                .map(MarkdownSpan::heap_bytes)
                .sum::<usize>()
                .saturating_add(spans.capacity() * std::mem::size_of::<MarkdownSpan>()),
            Self::Code { highlighted, plain } => {
                let highlighted = highlighted
                    .as_deref()
                    .map_or(0, crate::syntax::highlighted_heap_bytes);
                plain
                    .iter()
                    .map(String::capacity)
                    .sum::<usize>()
                    .saturating_add(plain.capacity() * std::mem::size_of::<String>())
                    .saturating_add(highlighted)
            }
        }
    }
}

/// The four text styles every block derives its spans from.
#[derive(Clone, Copy)]
struct MarkdownStyles {
    text: Style,
    bold: Style,
    code: Style,
    border: Style,
}

impl MarkdownStyles {
    fn of(theme: &Theme) -> Self {
        Self {
            text: Style::new().fg(theme.text),
            bold: Style::new().fg(theme.text).bold(),
            code: Style::new().fg(theme.accent),
            border: Style::new().fg(theme.border).dim(),
        }
    }
}

/// Split one `split_inclusive('\n')` piece into its line and whether a
/// newline ended it, with the same rules as [`str::lines`]: a `\r` is part of
/// the line ending only directly before the `\n`.
pub(super) fn split_line_ending(piece: &str) -> (&str, bool) {
    match piece.strip_suffix('\n') {
        Some(line) => (line.strip_suffix('\r').unwrap_or(line), true),
        None => (piece, false),
    }
}

/// Line-at-a-time block parser. Everything that spans lines (an open code
/// fence, table rows waiting for the table to end) lives here.
struct MarkdownParser<'a> {
    theme: &'a Theme,
    styles: MarkdownStyles,
    ops: Vec<MarkdownOp>,
    in_code_block: bool,
    code_block_lang: String,
    code_block_lines: Vec<String>,
    table_lines: Vec<String>,
}

impl<'a> MarkdownParser<'a> {
    fn new(theme: &'a Theme, ops: Vec<MarkdownOp>) -> Self {
        Self {
            theme,
            styles: MarkdownStyles::of(theme),
            ops,
            in_code_block: false,
            code_block_lang: String::new(),
            code_block_lines: Vec::new(),
            table_lines: Vec::new(),
        }
    }

    /// `true` between blocks: nothing parsed so far can still change, and
    /// parsing may resume from the next line with a fresh parser.
    fn between_blocks(&self) -> bool {
        !self.in_code_block && self.table_lines.is_empty()
    }

    fn line(&mut self, line: &str) {
        #[cfg(test)]
        PARSED_LINES.with(|lines| lines.set(lines.get() + 1));
        let theme = self.theme;
        let styles = self.styles;
        let trimmed = line.trim();

        if self.in_code_block {
            if trimmed.starts_with("```") {
                self.in_code_block = false;
                let code_content = self.code_block_lines.join("\n");
                let highlighted = crate::syntax::highlight_code_cached(
                    &code_content,
                    &self.code_block_lang,
                    theme,
                );
                let plain = if highlighted.is_some() {
                    self.code_block_lines.clear();
                    Vec::new()
                } else {
                    std::mem::take(&mut self.code_block_lines)
                };
                self.ops.push(MarkdownOp::Code { highlighted, plain });
                self.code_block_lang.clear();
            } else {
                self.code_block_lines.push(line.to_string());
            }
            return;
        }

        // Table row detection — collect lines starting with `|`
        if trimmed.starts_with('|') && trimmed.matches('|').count() >= 2 {
            self.table_lines.push(trimmed.to_string());
            return;
        }
        // Flush accumulated table rows when a non-table line is encountered
        if !self.table_lines.is_empty() {
            table_ops(&self.table_lines, styles, &mut self.ops);
            self.table_lines.clear();
        }

        if trimmed.is_empty() {
            self.ops.push(MarkdownOp::Blank);
            return;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            self.ops
                .push(MarkdownOp::Styled("─".repeat(40), styles.border));
            return;
        }
        if let Some(quote) = trimmed.strip_prefix("> ") {
            let quote_style = Style::new().fg(theme.text_dim).italic();
            let bar_style = Style::new().fg(theme.border);
            self.ops.push(MarkdownOp::Line(vec![
                MarkdownSpan::Styled("│ ".to_string(), bar_style),
                MarkdownSpan::Styled(quote.to_string(), quote_style),
            ]));
        } else if let Some(heading) = trimmed.strip_prefix("### ") {
            self.ops.push(MarkdownOp::Styled(
                heading.to_string(),
                Style::new().bold().fg(theme.accent),
            ));
        } else if let Some(heading) = trimmed.strip_prefix("## ") {
            self.ops.push(MarkdownOp::Styled(
                heading.to_string(),
                Style::new().bold().fg(theme.secondary),
            ));
        } else if let Some(heading) = trimmed.strip_prefix("# ") {
            self.ops.push(MarkdownOp::Styled(
                heading.to_string(),
                Style::new().bold().fg(theme.primary),
            ));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            let mut spans = vec![MarkdownSpan::Styled("  • ".to_string(), styles.text)];
            inline_spans(item, styles, &mut spans);
            self.ops.push(MarkdownOp::LineWrap(spans));
        } else if trimmed.starts_with(|c: char| c.is_ascii_digit())
            && let Some((number, item)) = trimmed.split_once(". ")
        {
            let mut prefix = String::with_capacity(4 + number.len());
            prefix.push_str("  ");
            prefix.push_str(number);
            prefix.push_str(". ");
            let mut spans = vec![MarkdownSpan::Styled(prefix, styles.text)];
            inline_spans(item, styles, &mut spans);
            self.ops.push(MarkdownOp::LineWrap(spans));
        } else if let Some(lang) = trimmed.strip_prefix("```") {
            self.in_code_block = true;
            self.code_block_lang = lang.trim().to_string();
        } else {
            self.ops.push(paragraph_op(trimmed, styles));
        }
    }

    /// End of input: an unclosed fence shows its lines as plain code and a
    /// pending table is drawn.
    fn finish(mut self) -> Vec<MarkdownOp> {
        if self.in_code_block {
            for line in self.code_block_lines.drain(..) {
                self.ops.push(MarkdownOp::Styled(line, self.styles.code));
            }
        }
        if !self.table_lines.is_empty() {
            table_ops(&self.table_lines, self.styles, &mut self.ops);
        }
        self.ops
    }
}

/// A parsed document plus the point up to which it is final.
#[derive(Debug, Default)]
struct MarkdownDoc {
    ops: Vec<MarkdownOp>,
    /// Bytes of source covered by finished blocks. Always directly after a
    /// newline that was read between blocks.
    stable_len: usize,
    /// `ops[..stable_ops]` came from `source[..stable_len]` and no appended
    /// text can change them.
    stable_ops: usize,
    /// Heap bytes held by `ops[..stable_ops]`.
    stable_bytes: usize,
    /// Heap bytes held by all of `ops`.
    heap_bytes: usize,
}

impl MarkdownDoc {
    fn parse(text: &str, theme: &Theme) -> Self {
        let mut doc = Self::default();
        doc.extend(text, theme);
        doc
    }

    /// Bring the document up to date with `text`, which must start with the
    /// text it was last parsed from. Only what follows the last finished
    /// block is parsed.
    fn extend(&mut self, text: &str, theme: &Theme) {
        let Some(unparsed) = text.get(self.stable_len..) else {
            *self = Self::parse(text, theme);
            return;
        };
        let first_new_op = self.stable_ops;
        self.ops.truncate(first_new_op);
        let mut parser = MarkdownParser::new(theme, std::mem::take(&mut self.ops));
        let mut offset = self.stable_len;
        for piece in unparsed.split_inclusive('\n') {
            let (line, terminated) = split_line_ending(piece);
            parser.line(line);
            offset += piece.len();
            if terminated && parser.between_blocks() {
                self.stable_len = offset;
                self.stable_ops = parser.ops.len();
            }
        }
        self.ops = parser.finish();

        let bytes = |ops: &[MarkdownOp]| ops.iter().map(MarkdownOp::heap_bytes).sum::<usize>();
        self.stable_bytes += bytes(&self.ops[first_new_op..self.stable_ops]);
        self.heap_bytes = self.stable_bytes
            + bytes(&self.ops[self.stable_ops..])
            + self.ops.capacity() * std::mem::size_of::<MarkdownOp>();
    }
}

#[cfg(test)]
thread_local! {
    /// Lines handed to [`MarkdownParser::line`] by this thread.
    pub(super) static PARSED_LINES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(PartialEq)]
struct MarkdownCacheKey {
    fingerprint: u64,
    len: usize,
    theme: MarkdownThemeKey,
}

struct MarkdownCacheEntry {
    /// The text `doc` was parsed from. A fingerprint finds the entry; this
    /// confirms it, and tells whether new text merely extends it.
    source: String,
    doc: Arc<MarkdownDoc>,
}

/// The soft budget covers a screenful of long documents; a frame showing
/// more keeps all of them, up to the hard ceiling.
const MARKDOWN_CACHE_LIMITS: CacheLimits = CacheLimits {
    entries: 64,
    weight: 16 * 1024 * 1024,
    frame_entries: 1024,
    frame_weight: 128 * 1024 * 1024,
    idle_frames: 600,
};

type MarkdownCache = Mutex<FrameCache<MarkdownCacheKey, MarkdownCacheEntry>>;

static MARKDOWN_CACHE: MarkdownCache = Mutex::new(FrameCache::new(MARKDOWN_CACHE_LIMITS));

/// The parsed form of `text`, from `cache` when this text (or a prefix of
/// it) was parsed before.
fn parsed_markdown(
    cache: &MarkdownCache,
    stamp: FrameStamp,
    text: &str,
    theme: &Theme,
) -> Arc<MarkdownDoc> {
    let key = MarkdownCacheKey {
        fingerprint: ContentFingerprint::of(text.as_bytes()),
        len: text.len(),
        theme: MarkdownThemeKey::of(theme),
    };
    let grown = {
        let mut cache = lock_cache(cache);
        if let Some(entry) = cache.get(stamp, &key, NO_SOURCE, |entry| entry.source == text) {
            return Arc::clone(&entry.doc);
        }
        // A document that an earlier frame showed and that has only been
        // appended to since (a response still streaming in): continue it
        // instead of starting over. The longest such prefix wins.
        cache.take_best(stamp, |candidate, entry| {
            (candidate.theme == key.theme
                && entry.source.len() < text.len()
                && text.as_bytes().starts_with(entry.source.as_bytes()))
            .then_some(entry.source.len())
        })
    };

    // Parsed outside the lock: other threads keep rendering meanwhile.
    let (source, doc) = match grown {
        Some((_, MarkdownCacheEntry { mut source, doc })) => match Arc::try_unwrap(doc) {
            Ok(mut doc) => {
                doc.extend(text, theme);
                source.push_str(&text[source.len()..]);
                (source, doc)
            }
            // Another thread is still replaying the shorter document.
            Err(_) => (text.to_string(), MarkdownDoc::parse(text, theme)),
        },
        None => (text.to_string(), MarkdownDoc::parse(text, theme)),
    };
    let weight = source.capacity().saturating_add(doc.heap_bytes);
    let doc = Arc::new(doc);
    lock_cache(cache).insert(
        stamp,
        key,
        MarkdownCacheEntry {
            source,
            doc: Arc::clone(&doc),
        },
        weight,
        NO_SOURCE,
    );
    doc
}

/// Spans for one inline run: emphasis, inline code, links and image alt text.
fn inline_spans(text: &str, styles: MarkdownStyles, spans: &mut Vec<MarkdownSpan>) {
    push_inline_items(Context::split_md_links(text), styles, spans);
}

fn push_inline_items(items: Vec<MdInline>, styles: MarkdownStyles, spans: &mut Vec<MarkdownSpan>) {
    for item in items {
        match item {
            MdInline::Text(text) => {
                let segments =
                    Context::parse_inline_segments(&text, styles.text, styles.bold, styles.code);
                spans.extend(
                    segments
                        .into_iter()
                        .map(|(text, style)| MarkdownSpan::Styled(text, style)),
                );
            }
            MdInline::Link { text, url } => spans.push(MarkdownSpan::Link { text, url }),
            // Alt text only — matches md_strip() output for width consistency
            MdInline::Image { alt } => spans.push(MarkdownSpan::Styled(alt, styles.code)),
        }
    }
}

/// A paragraph line: `[text](url)` becomes a clickable link and
/// `![alt](url)` an image placeholder; the rest goes through
/// `parse_inline_segments`.
fn paragraph_op(text: &str, styles: MarkdownStyles) -> MarkdownOp {
    let items = Context::split_md_links(text);

    // Fast path: no links/images found
    if items.len() == 1
        && let MdInline::Text(ref plain) = items[0]
    {
        let segments = Context::parse_inline_segments(plain, styles.text, styles.bold, styles.code);
        if segments.len() <= 1 {
            return MarkdownOp::Wrapped(text.to_string(), styles.text.fg.unwrap_or(Color::Reset));
        }
        return MarkdownOp::LineWrap(
            segments
                .into_iter()
                .map(|(text, style)| MarkdownSpan::Styled(text, style))
                .collect(),
        );
    }

    // Mixed content — one wrapping line holding both text and links
    let mut spans = Vec::new();
    push_inline_items(items, styles, &mut spans);
    MarkdownOp::LineWrap(spans)
}

/// Elements for a GFM-style pipe table collected from markdown lines.
fn table_ops(lines: &[String], styles: MarkdownStyles, ops: &mut Vec<MarkdownOp>) {
    if lines.is_empty() {
        return;
    }

    // Separate header, separator, and data rows
    let is_separator = |line: &str| -> bool {
        let inner = line.trim_matches('|').trim();
        !inner.is_empty()
            && inner
                .chars()
                .all(|c| c == '-' || c == ':' || c == '|' || c == ' ')
    };

    let parse_row = |line: &str| -> Vec<String> {
        let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
        trimmed.split('|').map(|c| c.trim().to_string()).collect()
    };

    let mut header: Option<Vec<String>> = None;
    let mut data_rows: Vec<Vec<String>> = Vec::new();
    let mut found_separator = false;

    for (i, line) in lines.iter().enumerate() {
        if is_separator(line) {
            found_separator = true;
            continue;
        }
        if i == 0 && !found_separator {
            header = Some(parse_row(line));
        } else {
            data_rows.push(parse_row(line));
        }
    }

    // If no separator found, treat first row as header anyway
    if !found_separator && header.is_none() && !data_rows.is_empty() {
        header = Some(data_rows.remove(0));
    }

    // Calculate column count and widths
    let all_rows: Vec<&Vec<String>> = header.iter().chain(data_rows.iter()).collect();
    let col_count = all_rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if col_count == 0 {
        return;
    }
    let mut col_widths = vec![0usize; col_count];
    // Strip markdown formatting for accurate display-width calculation
    let stripped_rows: Vec<Vec<String>> = all_rows
        .iter()
        .map(|row| row.iter().map(|c| Context::md_strip(c)).collect())
        .collect();
    for row in &stripped_rows {
        for (i, cell) in row.iter().enumerate() {
            if i < col_count {
                col_widths[i] = col_widths[i].max(crate::width::unicode_width(cell.as_str()));
            }
        }
    }

    let rule = |left: char, joint: char, right: char| -> String {
        let mut line = String::from(left);
        for (i, &w) in col_widths.iter().enumerate() {
            for _ in 0..w + 2 {
                line.push('─');
            }
            line.push(if i < col_count - 1 { joint } else { right });
        }
        line
    };

    // Top border ┌───┬───┐
    ops.push(MarkdownOp::Styled(rule('┌', '┬', '┐'), styles.border));

    // Header row │ H1 │ H2 │
    if let Some(ref hdr) = header {
        let mut spans = vec![MarkdownSpan::Styled("│".to_string(), styles.border)];
        for (i, w) in col_widths.iter().enumerate() {
            let raw = hdr.get(i).map(String::as_str).unwrap_or("");
            let display_text = Context::md_strip(raw);
            let cell_w = crate::width::unicode_width(display_text.as_str());
            let padding: String = " ".repeat(w.saturating_sub(cell_w));
            spans.push(MarkdownSpan::Styled(" ".to_string(), styles.bold));
            spans.push(MarkdownSpan::Styled(display_text, styles.bold));
            spans.push(MarkdownSpan::Styled(padding, styles.bold));
            spans.push(MarkdownSpan::Styled(" │".to_string(), styles.border));
        }
        ops.push(MarkdownOp::Line(spans));

        // Separator ├───┼───┤
        ops.push(MarkdownOp::Styled(rule('├', '┼', '┤'), styles.border));
    }

    // Data rows — render with inline formatting (bold, italic, code, links)
    for row in &data_rows {
        let mut spans = vec![MarkdownSpan::Styled("│".to_string(), styles.border)];
        for (i, w) in col_widths.iter().enumerate() {
            let raw = row.get(i).map(String::as_str).unwrap_or("");
            let display_text = Context::md_strip(raw);
            let cell_w = crate::width::unicode_width(display_text.as_str());
            let padding: String = " ".repeat(w.saturating_sub(cell_w));
            spans.push(MarkdownSpan::Styled(" ".to_string(), styles.text));
            inline_spans(raw, styles, &mut spans);
            spans.push(MarkdownSpan::Styled(padding, styles.text));
            spans.push(MarkdownSpan::Styled(" │".to_string(), styles.border));
        }
        ops.push(MarkdownOp::Line(spans));
    }

    // Bottom border └───┴───┘
    ops.push(MarkdownOp::Styled(rule('└', '┴', '┘'), styles.border));
}

fn record_spans(ui: &mut Context, spans: &[MarkdownSpan]) {
    for span in spans {
        match span {
            MarkdownSpan::Styled(text, style) => {
                ui.styled(text, *style);
            }
            MarkdownSpan::Link { text, url } => {
                ui.link(text, url);
            }
        }
    }
}

impl Context {
    // ── markdown ─────────────────────────────────────────────────────

    /// Render a markdown string with basic formatting.
    ///
    /// Supports headers (`#`), bold (`**`), italic (`*`), inline code (`` ` ``),
    /// unordered lists (`-`/`*`), ordered lists (`1.`), blockquotes (`>`),
    /// horizontal rules (`---`), links (`[text](url)`), image placeholders
    /// (`![alt](url)`), code blocks with syntax highlighting, and GFM-style
    /// pipe tables. Paragraph text auto-wraps to container width.
    ///
    /// Links are rendered with [`Context::link`] and follow its rules: only
    /// `http`, `https` and `mailto` targets are opened on activation, other
    /// schemes are never launched, and nothing is spawned over SSH/mosh (the
    /// OSC 8 hyperlink is still emitted for the local terminal).
    ///
    /// The parsed form of `text` is kept in a process-wide cache keyed by the
    /// text and the theme colors, so calling this every frame with unchanged
    /// text parses it once, and text that only grows (a response streaming
    /// in) is parsed from its last finished block onward. See
    /// [`Context::clear_markdown_cache`] for releasing the cache.
    pub fn markdown(&mut self, text: &str) -> Response {
        self.commands
            .push(Command::BeginContainer(BeginContainerArgs {
                direction: Direction::Column,
                gap: 0,
                align: Align::Start,
                align_self: None,
                justify: Justify::Start,
                border: None,
                border_sides: BorderSides::all(),
                border_style: Style::new().fg(self.theme.border),
                bg_color: None,
                padding: Padding::default(),
                margin: Margin::default(),
                constraints: Constraints::default(),
                title: None,
                grow: 0,
                group_name: None,
            }));
        self.skip_interaction_slot();

        if !text.is_empty() {
            let theme = self.theme;
            let doc = parsed_markdown(&MARKDOWN_CACHE, FrameStamp::of(self), text, &theme);
            self.record_markdown(&doc.ops);
        }

        self.commands.push(Command::EndContainer);
        self.rollback.last_text_idx = None;
        Response::none()
    }

    /// Release every parsed document [`Context::markdown`] keeps.
    ///
    /// The cache holds the documents of recent frames (64 documents or
    /// 16 MiB, more only while a single frame shows more) and drops what has
    /// not been shown for 600 frames the next time `markdown` runs. An app
    /// that stops rendering markdown altogether never triggers that, so call
    /// this when a long document or transcript is closed to give the memory
    /// back at once; the next `markdown` call parses again.
    ///
    /// It is an associated function because the cache belongs to the
    /// process, not to one frame.
    ///
    /// # Example
    ///
    /// ```
    /// // The transcript view was just closed.
    /// slt::Context::clear_markdown_cache();
    /// ```
    pub fn clear_markdown_cache() {
        lock_cache(&MARKDOWN_CACHE).clear();
    }

    /// Replay parsed elements through the widget calls they stand for.
    fn record_markdown(&mut self, ops: &[MarkdownOp]) {
        for op in ops {
            match op {
                MarkdownOp::Blank => {
                    self.text(" ");
                }
                MarkdownOp::Styled(text, style) => {
                    self.styled(text, *style);
                }
                MarkdownOp::Wrapped(text, color) => {
                    self.text(text).wrap().fg(*color);
                }
                MarkdownOp::Line(spans) => {
                    let _ = self.line(|ui| record_spans(ui, spans));
                }
                MarkdownOp::LineWrap(spans) => {
                    self.line_wrap(|ui| record_spans(ui, spans));
                }
                MarkdownOp::Code { highlighted, plain } => {
                    let theme = self.theme;
                    let code_pad = theme.spacing.xs();
                    let code_style = Style::new().fg(theme.accent);
                    let _ = self.container().bg(theme.surface).p(code_pad).col(|ui| {
                        if let Some(hl_lines) = highlighted {
                            for segs in hl_lines.iter() {
                                if segs.is_empty() {
                                    ui.text(" ");
                                } else {
                                    let _ = ui.line(|ui| {
                                        for (t, s) in segs {
                                            ui.styled(t, *s);
                                        }
                                    });
                                }
                            }
                        } else {
                            for cl in plain {
                                ui.styled(cl, code_style);
                            }
                        }
                    });
                }
            }
        }
    }

    pub(crate) fn parse_inline_segments(
        text: &str,
        base: Style,
        bold: Style,
        code: Style,
    ) -> Vec<(String, Style)> {
        // All inline markers (`**`, `*`, `` ` ``) are single-byte ASCII, so
        // byte-index slicing of `text` is safe — multi-byte chars in `inner`
        // are never split. Avoids the `chars().collect::<Vec<_>>()` allocation
        // and per-match `String` reconstructions of the prior implementation.
        let mut segments: Vec<(String, Style)> = Vec::new();
        let bytes = text.as_bytes();
        let mut current = String::new();
        let mut i: usize = 0;

        while i < bytes.len() {
            // Bold: **text**
            if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                let after_open = i + 2;
                if let Some(rel_end) = text[after_open..].find("**") {
                    let close = after_open + rel_end;
                    if !current.is_empty() {
                        segments.push((std::mem::take(&mut current), base));
                    }
                    let inner = text[after_open..close].to_string();
                    segments.push((inner, bold));
                    i = close + 2;
                    continue;
                }
            }

            // Italic: *text* — skipped if part of a `**` run.
            if bytes[i] == b'*'
                && (i + 1 >= bytes.len() || bytes[i + 1] != b'*')
                && (i == 0 || bytes[i - 1] != b'*')
            {
                let after_open = i + 1;
                if let Some(rel_end) = text[after_open..].find('*') {
                    let close = after_open + rel_end;
                    if !current.is_empty() {
                        segments.push((std::mem::take(&mut current), base));
                    }
                    let inner = text[after_open..close].to_string();
                    segments.push((inner, base.italic()));
                    i = close + 1;
                    continue;
                }
            }

            // Inline code: `text`
            if bytes[i] == b'`' {
                let after_open = i + 1;
                if let Some(rel_end) = text[after_open..].find('`') {
                    let close = after_open + rel_end;
                    if !current.is_empty() {
                        segments.push((std::mem::take(&mut current), base));
                    }
                    let inner = text[after_open..close].to_string();
                    segments.push((inner, code));
                    i = close + 1;
                    continue;
                }
            }

            // No marker — append one whole character (possibly multi-byte)
            // and advance past it.
            let ch = text[i..]
                .chars()
                .next()
                .expect("non-empty tail past bounds check");
            current.push(ch);
            i += ch.len_utf8();
        }

        if !current.is_empty() {
            segments.push((current, base));
        }
        segments
    }

    /// Split a markdown line into text, link, and image segments.
    fn split_md_links(text: &str) -> Vec<MdInline> {
        let chars: Vec<char> = text.chars().collect();
        let mut items: Vec<MdInline> = Vec::new();
        let mut current = String::new();
        let mut i = 0;

        while i < chars.len() {
            // Image: ![alt](url)
            if chars[i] == '!'
                && i + 1 < chars.len()
                && chars[i + 1] == '['
                && let Some((alt, _url, consumed)) = Self::parse_md_bracket_paren(&chars, i + 1)
            {
                if !current.is_empty() {
                    items.push(MdInline::Text(std::mem::take(&mut current)));
                }
                items.push(MdInline::Image { alt });
                i += 1 + consumed;
                continue;
            }
            // Link: [text](url)
            if chars[i] == '['
                && let Some((link_text, url, consumed)) = Self::parse_md_bracket_paren(&chars, i)
            {
                if !current.is_empty() {
                    items.push(MdInline::Text(std::mem::take(&mut current)));
                }
                items.push(MdInline::Link {
                    text: link_text,
                    url,
                });
                i += consumed;
                continue;
            }
            current.push(chars[i]);
            i += 1;
        }
        if !current.is_empty() {
            items.push(MdInline::Text(current));
        }
        if items.is_empty() {
            items.push(MdInline::Text(String::new()));
        }
        items
    }

    /// Parse `[text](url)` starting at `chars[start]` which must be `[`.
    /// Returns `(text, url, chars_consumed)` or `None` if no match.
    fn parse_md_bracket_paren(chars: &[char], start: usize) -> Option<(String, String, usize)> {
        if start >= chars.len() || chars[start] != '[' {
            return None;
        }
        // Find closing ]
        let mut depth = 0i32;
        let mut bracket_end = None;
        for (j, &ch) in chars.iter().enumerate().skip(start) {
            if ch == '[' {
                depth += 1;
            } else if ch == ']' {
                depth -= 1;
                if depth == 0 {
                    bracket_end = Some(j);
                    break;
                }
            }
        }
        let bracket_end = bracket_end?;
        // Must be followed by (
        if bracket_end + 1 >= chars.len() || chars[bracket_end + 1] != '(' {
            return None;
        }
        // Find closing )
        let paren_start = bracket_end + 2;
        let mut paren_end = None;
        let mut paren_depth = 1i32;
        for (j, &ch) in chars.iter().enumerate().skip(paren_start) {
            if ch == '(' {
                paren_depth += 1;
            } else if ch == ')' {
                paren_depth -= 1;
                if paren_depth == 0 {
                    paren_end = Some(j);
                    break;
                }
            }
        }
        let paren_end = paren_end?;
        let text: String = chars[start + 1..bracket_end].iter().collect();
        let url: String = chars[paren_start..paren_end].iter().collect();
        let consumed = paren_end - start + 1;
        Some((text, url, consumed))
    }

    /// Strip markdown inline formatting, returning plain display text.
    ///
    /// `**bold**` → `bold`, `*italic*` → `italic`, `` `code` `` → `code`,
    /// `[text](url)` → `text`, `![alt](url)` → `alt`.
    fn md_strip(text: &str) -> String {
        // Bracket/paren parsing for links/images still uses a `Vec<char>`
        // because the helper takes a char-slice; pre-build it once and reuse
        // the precomputed char→byte mapping for both code paths.
        let chars: Vec<char> = text.chars().collect();
        let char_to_byte = {
            let mut v = Vec::with_capacity(chars.len() + 1);
            let mut acc = 0usize;
            v.push(0);
            for ch in &chars {
                acc += ch.len_utf8();
                v.push(acc);
            }
            v
        };
        let bytes = text.as_bytes();
        let mut result = String::with_capacity(text.len());
        let mut ci: usize = 0;

        while ci < chars.len() {
            // Image: ![alt](url) — char-based bracket scanner is reused as-is.
            if chars[ci] == '!'
                && ci + 1 < chars.len()
                && chars[ci + 1] == '['
                && let Some((alt, _, consumed)) = Self::parse_md_bracket_paren(&chars, ci + 1)
            {
                result.push_str(&alt);
                ci += 1 + consumed;
                continue;
            }
            // Link: [text](url)
            if chars[ci] == '['
                && let Some((link_text, _, consumed)) = Self::parse_md_bracket_paren(&chars, ci)
            {
                result.push_str(&link_text);
                ci += consumed;
                continue;
            }

            let bi = char_to_byte[ci];

            // Bold: **text**
            if bytes[bi] == b'*' && bi + 1 < bytes.len() && bytes[bi + 1] == b'*' {
                let after_open = bi + 2;
                if let Some(rel_end) = text[after_open..].find("**") {
                    let close = after_open + rel_end;
                    let inner = &text[after_open..close];
                    result.push_str(inner);
                    ci += 2 + inner.chars().count() + 2;
                    continue;
                }
            }

            // Italic: *text* — skipped inside a `**` run.
            if bytes[bi] == b'*'
                && (bi + 1 >= bytes.len() || bytes[bi + 1] != b'*')
                && (bi == 0 || bytes[bi - 1] != b'*')
            {
                let after_open = bi + 1;
                if let Some(rel_end) = text[after_open..].find('*') {
                    let close = after_open + rel_end;
                    let inner = &text[after_open..close];
                    result.push_str(inner);
                    ci += 1 + inner.chars().count() + 1;
                    continue;
                }
            }

            // Inline code: `text`
            if bytes[bi] == b'`' {
                let after_open = bi + 1;
                if let Some(rel_end) = text[after_open..].find('`') {
                    let close = after_open + rel_end;
                    let inner = &text[after_open..close];
                    result.push_str(inner);
                    ci += 1 + inner.chars().count() + 1;
                    continue;
                }
            }

            result.push(chars[ci]);
            ci += 1;
        }
        result
    }
}

#[cfg(test)]
mod markdown_cache_tests {
    use super::*;
    use crate::TestBackend;

    fn frame(tick: u64) -> FrameStamp {
        static EPOCH: std::sync::OnceLock<crate::clock::Instant> = std::sync::OnceLock::new();
        FrameStamp::new(tick, *EPOCH.get_or_init(crate::clock::Instant::now))
    }

    fn parsed_lines() -> usize {
        PARSED_LINES.with(std::cell::Cell::get)
    }

    fn local_cache() -> MarkdownCache {
        Mutex::new(FrameCache::new(MARKDOWN_CACHE_LIMITS))
    }

    /// Every block kind, with blocks that span lines placed where a split can
    /// land inside them.
    fn sample(sections: usize) -> String {
        let mut doc = String::new();
        for i in 0..sections {
            doc.push_str(&format!("## Section {i}\n\n"));
            doc.push_str(
                "Text with **bold**, *italic*, `code` and a [link](https://example.com).\n",
            );
            doc.push_str("- item **one**\n* item two\n1. first `x`\n2. second\n\n> quote\n\n---\n");
            doc.push_str("| name | value |\n|------|-------|\n| a | **1** |\n| b | ![alt](u) |\n");
            doc.push_str("after the table\r\n");
            doc.push_str(&format!("```rust\nfn f{i}() -> u32 {{\n    {i}\n}}\n```\n"));
            doc.push_str("```\nno language\n```\n\n");
        }
        doc
    }

    #[test]
    fn extending_a_document_equals_parsing_it_whole() {
        let theme = Theme::dark();
        let mut text = sample(2);
        // End inside an open fence and without a final newline.
        text.push_str("tail paragraph\n| open | table |\n```rust\nlet unfinished = 1;");
        let whole = MarkdownDoc::parse(&text, &theme);

        let boundaries: Vec<usize> = (0..=text.len())
            .filter(|&at| text.is_char_boundary(at))
            .collect();
        // Two-step: every prefix, then the full text.
        for &cut in &boundaries {
            let mut doc = MarkdownDoc::parse(&text[..cut], &theme);
            assert_eq!(
                doc.ops,
                MarkdownDoc::parse(&text[..cut], &theme).ops,
                "parse is deterministic at {cut}"
            );
            doc.extend(&text, &theme);
            assert_eq!(doc.ops, whole.ops, "prefix of {cut} bytes, then the rest");
            assert_eq!(doc.stable_len, whole.stable_len);
            assert_eq!(doc.stable_ops, whole.stable_ops);
            assert_eq!(doc.stable_bytes, whole.stable_bytes);
        }
        // Many steps: grow a character at a time, as a stream does.
        let mut doc = MarkdownDoc::default();
        for &cut in &boundaries {
            doc.extend(&text[..cut], &theme);
        }
        assert_eq!(doc.ops, whole.ops);
    }

    #[test]
    fn extension_parses_only_what_follows_the_last_finished_block() {
        let theme = Theme::dark();
        let mut text = sample(200);
        let lines = text.lines().count();
        let before = parsed_lines();
        let mut doc = MarkdownDoc::parse(&text, &theme);
        assert_eq!(parsed_lines() - before, lines);
        assert_eq!(doc.stable_len, text.len(), "the sample ends between blocks");

        // One more paragraph line: one line parsed, not `lines + 1`.
        text.push_str("one more line");
        let before = parsed_lines();
        doc.extend(&text, &theme);
        assert_eq!(parsed_lines() - before, 1);

        // A fence that stays open is parsed again from its first line, and
        // nothing before it.
        text.push_str("\n```rust\nlet a = 1;\nlet b = 2;");
        let before = parsed_lines();
        doc.extend(&text, &theme);
        assert_eq!(parsed_lines() - before, 4);
        assert_eq!(doc.ops, MarkdownDoc::parse(&text, &theme).ops);
    }

    #[test]
    fn unchanged_text_is_parsed_once() {
        let cache = local_cache();
        let theme = Theme::dark();
        let text = sample(50);
        let before = parsed_lines();
        let first = parsed_markdown(&cache, frame(1), &text, &theme);
        let cold = parsed_lines() - before;
        assert_eq!(cold, text.lines().count());

        for tick in 2..8 {
            let again = parsed_markdown(&cache, frame(tick), &text, &theme);
            assert!(Arc::ptr_eq(&first, &again), "frame {tick} reuses the parse");
        }
        assert_eq!(parsed_lines() - before, cold, "later frames parse nothing");
    }

    #[test]
    fn appended_text_continues_the_cached_document() {
        let cache = local_cache();
        let theme = Theme::dark();
        let mut text = sample(50);
        let _ = parsed_markdown(&cache, frame(1), &text, &theme);

        let mut parsed = 0;
        for tick in 2..40 {
            text.push_str("token ");
            let before = parsed_lines();
            let doc = parsed_markdown(&cache, frame(tick), &text, &theme);
            parsed += parsed_lines() - before;
            assert_eq!(doc.ops.len(), MarkdownDoc::parse(&text, &theme).ops.len());
        }
        assert_eq!(parsed, 38, "each frame parsed the one unfinished line");
        assert_eq!(lock_cache(&cache).len(), 1, "the document grew in place");
        let doc = parsed_markdown(&cache, frame(40), &text, &theme);
        assert_eq!(doc.ops, MarkdownDoc::parse(&text, &theme).ops);
    }

    #[test]
    fn a_prefix_shown_in_the_same_frame_is_left_alone() {
        let cache = local_cache();
        let theme = Theme::dark();
        let short = sample(3);
        let long = format!("{short}and more\n");
        for tick in 1..4 {
            let a = parsed_markdown(&cache, frame(tick), &short, &theme);
            let b = parsed_markdown(&cache, frame(tick), &long, &theme);
            assert_eq!(a.ops, MarkdownDoc::parse(&short, &theme).ops);
            assert_eq!(b.ops, MarkdownDoc::parse(&long, &theme).ops);
        }
        assert_eq!(lock_cache(&cache).len(), 2);
    }

    #[test]
    fn edited_text_and_changed_theme_are_parsed_again() {
        let cache = local_cache();
        let dark = Theme::dark();
        let text = sample(4);
        let first = parsed_markdown(&cache, frame(1), &text, &dark);

        // Same length, one byte different.
        let edited = text.replacen("Section 0", "Section X", 1);
        assert_eq!(edited.len(), text.len());
        let second = parsed_markdown(&cache, frame(2), &edited, &dark);
        assert_ne!(first.ops, second.ops);
        assert_eq!(second.ops, MarkdownDoc::parse(&edited, &dark).ops);

        let light = Theme::light();
        let themed = parsed_markdown(&cache, frame(3), &text, &light);
        assert_ne!(first.ops, themed.ops);
        assert_eq!(themed.ops, MarkdownDoc::parse(&text, &light).ops);
        // The dark parse is still there.
        let again = parsed_markdown(&cache, frame(3), &text, &dark);
        assert!(Arc::ptr_eq(&first, &again));
    }

    #[test]
    fn fenced_code_shares_the_highlight_instead_of_copying_it() {
        if !crate::syntax::is_language_supported("rust") {
            return;
        }
        let theme = Theme::dark();
        let code = "fn shared_highlight_probe() -> u8 {\n    7\n}";
        let text = format!("```rust\n{code}\n```\n");
        let doc = MarkdownDoc::parse(&text, &theme);
        let [
            MarkdownOp::Code {
                highlighted: Some(lines),
                plain,
            },
        ] = doc.ops.as_slice()
        else {
            panic!("one highlighted code block, got {:?}", doc.ops);
        };
        assert!(plain.is_empty());
        let cached = crate::syntax::highlight_code_cached(code, "rust", &theme).unwrap();
        // The syntax cache is shared with parallel tests and may have dropped
        // the block in between; when it has not, the allocation is the same.
        assert_eq!(lines.as_ref(), cached.as_ref());
        assert!(doc.heap_bytes >= crate::syntax::highlighted_heap_bytes(lines));
    }

    #[test]
    fn cached_and_grown_frames_render_the_same_cells_as_a_cold_frame() {
        let text = sample(3);
        let cut = text.len() / 2;
        let cells = |backend: &TestBackend| -> Vec<crate::Cell> {
            let buffer = backend.buffer();
            (0..backend.height())
                .flat_map(|y| (0..backend.width()).map(move |x| (x, y)))
                .map(|(x, y)| buffer.get(x, y).clone())
                .collect()
        };

        // Warm: first the prefix, then the full text twice.
        let mut warm = TestBackend::new(60, 120);
        warm.render(|ui| {
            let _ = ui.markdown(&text[..cut]);
        });
        warm.render(|ui| {
            let _ = ui.markdown(&text);
        });
        let grown = cells(&warm);
        warm.render(|ui| {
            let _ = ui.markdown(&text);
        });
        let cached = cells(&warm);

        // Cold: nothing cached.
        Context::clear_markdown_cache();
        let mut cold = TestBackend::new(60, 120);
        cold.render(|ui| {
            let _ = ui.markdown(&text);
        });
        let fresh = cells(&cold);
        assert!(grown == fresh, "a grown document renders like a fresh one");
        assert!(
            cached == fresh,
            "a cached document renders like a fresh one"
        );
    }
}
