//! AI-oriented streaming widgets: `streaming_text`, `streaming_markdown`,
//! `tool_approval` and `context_bar`.

use super::markdown::split_line_ending;
use super::*;
use crate::widgets::{ContentFingerprint, MarkdownThemeKey, StreamOp, StreamingMarkdownCache};

/// The typing cursor shown after the last line of a live stream.
const STREAM_CURSOR: &str = "▌";

#[cfg(test)]
thread_local! {
    /// Lines parsed by [`parse_stream_line`] on this thread.
    pub(super) static PARSED_STREAM_LINES: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Bring `cache` up to date with `content`.
///
/// Costs one pass over the bytes to confirm what is cached, and parses only
/// the lines the cache does not hold yet: none when nothing changed, the
/// appended ones when the content grew, all of them when the earlier part of
/// the content (or the theme) is no longer what was parsed.
fn refresh_stream_cache(cache: &mut StreamingMarkdownCache, content: &str, theme: &Theme) {
    let key = MarkdownThemeKey::of(theme);
    let bytes = content.as_bytes();
    let prefix_kept = cache.theme == Some(key)
        && content.is_char_boundary(cache.complete_len)
        && ContentFingerprint::of(&bytes[..cache.complete_len])
            == cache.complete_fingerprint.finish();
    if prefix_kept {
        if bytes.len() == cache.content_len
            && ContentFingerprint::of(&bytes[cache.complete_len..]) == cache.tail_fingerprint
        {
            return;
        }
    } else {
        *cache = StreamingMarkdownCache::default();
        cache.theme = Some(key);
    }

    // Everything up to the last newline is final; start after it.
    cache.ops.truncate(cache.complete_ops);
    let mut in_code_block = cache.complete_in_code_block;
    let mut code_block_lang = cache.complete_code_block_lang.clone();
    let mut offset = cache.complete_len;
    let first_unparsed = offset;
    for piece in content[first_unparsed..].split_inclusive('\n') {
        let (line, terminated) = split_line_ending(piece);
        cache.ops.push(parse_stream_line(
            line,
            &mut in_code_block,
            &mut code_block_lang,
            theme,
        ));
        offset += piece.len();
        if terminated {
            cache.complete_len = offset;
            cache.complete_ops = cache.ops.len();
            cache.complete_in_code_block = in_code_block;
            cache.complete_code_block_lang.clone_from(&code_block_lang);
        }
    }
    cache
        .complete_fingerprint
        .write(&bytes[first_unparsed..cache.complete_len]);
    cache.tail_fingerprint = ContentFingerprint::of(&bytes[cache.complete_len..]);
    cache.content_len = bytes.len();
    cache.in_code_block = in_code_block;
    cache.code_block_lang = code_block_lang;
}

/// Parse one line of streamed markdown given the code-fence state before it,
/// updating that state.
fn parse_stream_line(
    line: &str,
    in_code_block: &mut bool,
    code_block_lang: &mut String,
    theme: &Theme,
) -> StreamOp {
    #[cfg(test)]
    PARSED_STREAM_LINES.with(|lines| lines.set(lines.get() + 1));
    let text_style = Style::new().fg(theme.text);
    let bold_style = Style::new().fg(theme.text).bold();
    let code_style = Style::new().fg(theme.accent);
    let border_style = Style::new().fg(theme.border).dim();
    let trimmed = line.trim();

    if *in_code_block {
        if trimmed.starts_with("```") {
            *in_code_block = false;
            code_block_lang.clear();
            return StreamOp::Styled("  └────".to_string(), border_style);
        }
        return StreamOp::Code(fallback_code_spans(line, theme));
    }

    if trimmed.is_empty() {
        return StreamOp::Blank;
    }

    if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        return StreamOp::Styled("─".repeat(40), border_style);
    }

    if let Some(heading) = trimmed.strip_prefix("### ") {
        return StreamOp::Styled(heading.to_string(), Style::new().bold().fg(theme.accent));
    }

    if let Some(heading) = trimmed.strip_prefix("## ") {
        return StreamOp::Styled(heading.to_string(), Style::new().bold().fg(theme.secondary));
    }

    if let Some(heading) = trimmed.strip_prefix("# ") {
        return StreamOp::Styled(heading.to_string(), Style::new().bold().fg(theme.primary));
    }

    if let Some(code) = trimmed.strip_prefix("```") {
        *in_code_block = true;
        *code_block_lang = code.trim().to_string();
        let mut line = String::with_capacity(16 + code_block_lang.len());
        line.push_str("  ┌─");
        if code_block_lang.is_empty() {
            line.push_str("code");
        } else {
            line.push_str("code:");
            line.push_str(code_block_lang);
        }
        line.push('─');
        return StreamOp::Styled(line, border_style);
    }

    if let Some(item) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        let segs = Context::parse_inline_segments(item, text_style, bold_style, code_style);
        if segs.len() <= 1 {
            let mut line = String::with_capacity(4 + item.len());
            line.push_str("  • ");
            line.push_str(item);
            return StreamOp::Styled(line, text_style);
        }
        let mut segments = Vec::with_capacity(segs.len() + 1);
        segments.push(("  • ".to_string(), text_style));
        segments.extend(segs);
        return StreamOp::Line(segments);
    }

    if trimmed.starts_with(|c: char| c.is_ascii_digit())
        && let Some((number, item)) = trimmed.split_once(". ")
    {
        let segs = Context::parse_inline_segments(item, text_style, bold_style, code_style);
        let mut prefix = String::with_capacity(4 + number.len() + item.len());
        prefix.push_str("  ");
        prefix.push_str(number);
        prefix.push_str(". ");
        if segs.len() <= 1 {
            prefix.push_str(item);
            return StreamOp::Styled(prefix, text_style);
        }
        let mut segments = Vec::with_capacity(segs.len() + 1);
        segments.push((prefix, text_style));
        segments.extend(segs);
        return StreamOp::Line(segments);
    }

    let mut segs = Context::parse_inline_segments(trimmed, text_style, bold_style, code_style);
    if segs.len() <= 1 {
        return StreamOp::Styled(trimmed.to_string(), text_style);
    }
    // Kept for as long as the stream is: drop the growth slack.
    segs.shrink_to_fit();
    StreamOp::Line(segs)
}

impl Context {
    /// Render streaming text with a typing cursor indicator.
    ///
    /// Displays the accumulated text content. While `streaming` is true,
    /// shows a blinking cursor (`▌`) at the end.
    ///
    /// ```no_run
    /// use slt::widgets::StreamingTextState;
    ///
    /// let mut stream = StreamingTextState::new();
    /// stream.start();
    /// stream.push("Hello from ");
    /// stream.push("the AI!");
    /// slt::run(|ui: &mut slt::Context| {
    ///     // Push new tokens here as they arrive (e.g. drained from a channel).
    ///     ui.streaming_text(&mut stream);
    /// })?;
    /// # Ok::<_, std::io::Error>(())
    /// ```
    pub fn streaming_text(&mut self, state: &mut StreamingTextState) -> Response {
        if state.streaming {
            state.cursor_tick = state.cursor_tick.wrapping_add(1);
            state.cursor_visible = (state.cursor_tick / 8).is_multiple_of(2);
            // #490: the cursor blinks on rendered ticks.
            self.request_frame();
        }

        if state.content.is_empty() && state.streaming {
            let cursor = if state.cursor_visible { "▌" } else { " " };
            let primary = self.theme.primary;
            self.text(cursor).fg(primary);
            return Response::none();
        }

        if !state.content.is_empty() {
            self.text(&state.content).wrap();
            if state.streaming && state.cursor_visible {
                let primary = self.theme.primary;
                self.styled("▌", Style::new().fg(primary));
            }
        }

        Response::none()
    }

    /// Render streaming markdown with a typing cursor indicator.
    ///
    /// Parses accumulated markdown content line-by-line while streaming.
    /// Supports headings, lists, inline formatting, horizontal rules, and
    /// fenced code blocks with open/close tracking across stream chunks.
    ///
    /// Finished lines are parsed once and kept in `state`; a frame parses
    /// only the text appended since the previous one, and nothing when the
    /// content is unchanged.
    ///
    /// ```no_run
    /// use slt::widgets::StreamingMarkdownState;
    ///
    /// let mut stream = StreamingMarkdownState::new();
    /// stream.start();
    /// stream.push("# Hello\n");
    /// stream.push("- **streaming** markdown\n");
    /// stream.push("```rust\nlet x = 1;\n");
    /// slt::run(|ui: &mut slt::Context| {
    ///     // Push new chunks here as they arrive (e.g. drained from a channel).
    ///     ui.streaming_markdown(&mut stream);
    /// })?;
    /// # Ok::<_, std::io::Error>(())
    /// ```
    pub fn streaming_markdown(
        &mut self,
        state: &mut crate::widgets::StreamingMarkdownState,
    ) -> Response {
        if state.streaming {
            state.cursor_tick = state.cursor_tick.wrapping_add(1);
            state.cursor_visible = (state.cursor_tick / 8).is_multiple_of(2);
            // #490: the cursor blinks on rendered ticks.
            self.request_frame();
        }

        if state.content.is_empty() && state.streaming {
            let cursor = if state.cursor_visible { "▌" } else { " " };
            let primary = self.theme.primary;
            self.text(cursor).fg(primary);
            return Response::none();
        }

        let show_cursor = state.streaming && state.cursor_visible;
        let trailing_newline = state.content.ends_with('\n');
        let theme = self.theme;
        refresh_stream_cache(&mut state.cache, &state.content, &theme);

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

        // The cursor follows the last line unless the text ends in a newline,
        // in which case it gets a line of its own below.
        let cursor_line =
            (show_cursor && !trailing_newline).then(|| state.cache.ops.len().saturating_sub(1));
        for (idx, op) in state.cache.ops.iter().enumerate() {
            self.record_stream_op(op, cursor_line == Some(idx));
        }

        if show_cursor && trailing_newline {
            if state.cache.in_code_block {
                self.styled("  ▌", Style::new().fg(self.theme.accent));
            } else {
                self.styled("▌", Style::new().fg(self.theme.primary));
            }
        }

        if state.in_code_block != state.cache.in_code_block {
            state.in_code_block = state.cache.in_code_block;
        }
        if state.code_block_lang != state.cache.code_block_lang {
            state
                .code_block_lang
                .clone_from(&state.cache.code_block_lang);
        }

        self.commands.push(Command::EndContainer);
        self.rollback.last_text_idx = None;
        Response::none()
    }

    /// Record one parsed stream line, with the typing cursor after it when
    /// `cursor` is set.
    fn record_stream_op(&mut self, op: &StreamOp, cursor: bool) {
        match op {
            StreamOp::Styled(text, style) => {
                if cursor {
                    let mut line = String::with_capacity(text.len() + STREAM_CURSOR.len());
                    line.push_str(text);
                    line.push_str(STREAM_CURSOR);
                    self.styled(line, *style);
                } else {
                    self.styled(text, *style);
                }
            }
            StreamOp::Blank => {
                if cursor {
                    self.styled(STREAM_CURSOR, Style::new().fg(self.theme.primary));
                } else {
                    self.text(" ");
                }
            }
            StreamOp::Line(segments) => {
                let _ = self.line(|ui| {
                    for (text, style) in segments {
                        ui.styled(text, *style);
                    }
                    if cursor {
                        ui.styled(STREAM_CURSOR, Style::new().fg(ui.theme.primary));
                    }
                });
            }
            StreamOp::Code(spans) => {
                let _ = self.line(|ui| {
                    ui.text("  ");
                    render_code_spans(ui, spans);
                    if cursor {
                        ui.styled(STREAM_CURSOR, Style::new().fg(ui.theme.primary));
                    }
                });
            }
        }
    }

    /// Render a tool approval widget with approve/reject buttons.
    ///
    /// Shows the tool name, description, and two action buttons.
    /// Returns the updated [`ApprovalAction`] each frame.
    ///
    /// ```no_run
    /// use slt::widgets::{ApprovalAction, ToolApprovalState};
    ///
    /// let mut tool = ToolApprovalState::new("read_file", "Read contents of config.toml");
    /// slt::run(|ui: &mut slt::Context| {
    ///     ui.tool_approval(&mut tool);
    ///     if tool.action == ApprovalAction::Approved {
    ///         // run the tool
    ///     }
    /// })?;
    /// # Ok::<_, std::io::Error>(())
    /// ```
    pub fn tool_approval(&mut self, state: &mut ToolApprovalState) -> Response {
        let old_action = state.action;
        let theme = self.theme;
        let _ = self.bordered(Border::Rounded).col(|ui| {
            let _ = ui.row(|ui| {
                ui.text("⚡").fg(theme.warning);
                ui.text(&state.tool_name).bold().fg(theme.primary);
            });
            ui.text(&state.description).dim();

            if state.action == ApprovalAction::Pending {
                let _ = ui.row(|ui| {
                    if ui.button("✓ Approve").clicked {
                        state.action = ApprovalAction::Approved;
                    }
                    if ui.button("✗ Reject").clicked {
                        state.action = ApprovalAction::Rejected;
                    }
                });
            } else {
                let (label, color) = match state.action {
                    ApprovalAction::Approved => ("✓ Approved", theme.success),
                    ApprovalAction::Rejected => ("✗ Rejected", theme.error),
                    ApprovalAction::Pending => unreachable!(),
                };
                ui.text(label).fg(color).bold();
            }
        });

        Response {
            changed: state.action != old_action,
            ..Response::none()
        }
    }

    /// Render a context bar showing active context items with token counts.
    ///
    /// Displays a horizontal bar of context sources (files, URLs, etc.)
    /// with their token counts, useful for AI chat interfaces.
    ///
    /// ```no_run
    /// # use slt::widgets::ContextItem;
    /// # slt::run(|ui: &mut slt::Context| {
    /// let items = vec![ContextItem::new("main.rs", 1200), ContextItem::new("lib.rs", 800)];
    /// ui.context_bar(&items);
    /// # });
    /// ```
    pub fn context_bar(&mut self, items: &[ContextItem]) -> Response {
        if items.is_empty() {
            return Response::none();
        }

        let theme = self.theme;
        let total: usize = items.iter().map(|item| item.tokens).sum();

        let _ = self.container().row(|ui| {
            ui.text("📎").dim();
            for item in items {
                let token_count = format_token_count(item.tokens);
                let mut line = String::with_capacity(item.label.len() + token_count.len() + 3);
                line.push_str(&item.label);
                line.push_str(" (");
                line.push_str(&token_count);
                line.push(')');
                ui.text(line).fg(theme.secondary);
            }
            ui.spacer();
            let total_text = format_token_count(total);
            let mut line = String::with_capacity(2 + total_text.len());
            line.push_str("Σ ");
            line.push_str(&total_text);
            ui.text(line).dim();
        });

        Response::none()
    }
}

#[cfg(test)]
mod streaming_cache_tests {
    use super::*;
    use crate::TestBackend;
    use crate::widgets::StreamingMarkdownState;

    fn parsed_lines() -> usize {
        PARSED_STREAM_LINES.with(std::cell::Cell::get)
    }

    fn render(backend: &mut TestBackend, state: &mut StreamingMarkdownState) {
        backend.render(|ui| {
            let _ = ui.streaming_markdown(state);
        });
    }

    fn sample(sections: usize) -> String {
        let mut doc = String::new();
        for i in 0..sections {
            doc.push_str(&format!(
                "## Section {i}\n\nText with **bold** and `code`.\n"
            ));
            doc.push_str("- item **one**\n1. first\n---\n");
            doc.push_str(&format!(
                "```rust\nfn f{i}() {{\n    call({i}, \"s\"); // note\n}}\n```\n"
            ));
        }
        doc
    }

    #[test]
    fn unchanged_stream_parses_no_lines() {
        let mut state = StreamingMarkdownState::new();
        state.push(&sample(40));
        let lines = state.content.lines().count();
        let mut backend = TestBackend::new(60, 20);

        let before = parsed_lines();
        render(&mut backend, &mut state);
        assert_eq!(
            parsed_lines() - before,
            lines,
            "the first frame parses every line"
        );
        for _ in 0..5 {
            render(&mut backend, &mut state);
        }
        assert_eq!(parsed_lines() - before, lines, "later frames parse nothing");

        // Still nothing while the cursor blinks on a live stream.
        state.streaming = true;
        for _ in 0..20 {
            render(&mut backend, &mut state);
        }
        assert_eq!(parsed_lines() - before, lines);
    }

    #[test]
    fn appended_chunks_parse_only_the_unfinished_line_and_what_follows() {
        let mut state = StreamingMarkdownState::new();
        state.start();
        state.push(&sample(40));
        let mut backend = TestBackend::new(60, 20);
        render(&mut backend, &mut state);

        // A token on a new line: that one line.
        let before = parsed_lines();
        state.push("Hello");
        render(&mut backend, &mut state);
        assert_eq!(parsed_lines() - before, 1);

        // More of the same line: the same line again, nothing else.
        let before = parsed_lines();
        state.push(", **world**");
        render(&mut backend, &mut state);
        assert_eq!(parsed_lines() - before, 1);

        // The line ends and two more arrive: three lines.
        let before = parsed_lines();
        state.push("!\nsecond\nthird");
        render(&mut backend, &mut state);
        assert_eq!(parsed_lines() - before, 3);

        // Appending directly to the public field is noticed the same way.
        let before = parsed_lines();
        state.content.push_str(" and more");
        render(&mut backend, &mut state);
        assert_eq!(parsed_lines() - before, 1);
    }

    #[test]
    fn incremental_parse_equals_a_fresh_parse_at_every_step() {
        let text = format!(
            "{}tail **bold**\n```python\ndef f():\r\n    return 1",
            sample(2)
        );
        let mut backend = TestBackend::new(60, 20);
        let mut streamed = StreamingMarkdownState::new();
        streamed.start();
        for (at, ch) in text.char_indices() {
            streamed.push(ch.encode_utf8(&mut [0; 4]));
            render(&mut backend, &mut streamed);

            let mut fresh = StreamingMarkdownState::new();
            fresh.content = text[..at + ch.len_utf8()].to_string();
            render(&mut backend, &mut fresh);
            assert_eq!(
                streamed.cache.ops,
                fresh.cache.ops,
                "after {} bytes",
                at + 1
            );
            assert_eq!(streamed.in_code_block, fresh.in_code_block);
            assert_eq!(streamed.code_block_lang, fresh.code_block_lang);
        }
        assert!(streamed.in_code_block);
        assert_eq!(streamed.code_block_lang, "python");
    }

    #[test]
    fn content_replaced_or_edited_in_place_is_parsed_again() {
        let mut backend = TestBackend::new(40, 6);
        let mut state = StreamingMarkdownState::new();
        state.content = "# Title\nfirst body line\n".to_string();
        render(&mut backend, &mut state);
        backend.assert_contains("first body line");

        // Same length, no `push`: the version does not move, the bytes do.
        let version = state.version();
        state.content = "# Title\nother body line\n".to_string();
        assert_eq!(state.version(), version);
        render(&mut backend, &mut state);
        backend.assert_contains("other body line");
        assert!(!backend.to_string().contains("first body line"));

        // An edit in the finished part of the content, same length again.
        state.content.replace_range(2..7, "Named");
        render(&mut backend, &mut state);
        backend.assert_contains("Named");

        // Shorter content.
        state.content.truncate(8);
        render(&mut backend, &mut state);
        assert!(!backend.to_string().contains("other body line"));
        assert_eq!(state.cache.ops.len(), 1);
    }

    #[test]
    fn theme_change_parses_again_with_the_new_colors() {
        let mut backend = TestBackend::new(40, 4);
        let mut state = StreamingMarkdownState::new();
        state.push("# Title\n");
        let mut theme = Theme::dark();
        backend.render(|ui| {
            ui.set_theme(theme);
            let _ = ui.streaming_markdown(&mut state);
        });
        assert_eq!(backend.buffer().get(0, 0).style.fg, Some(theme.primary));

        theme.primary = Color::Rgb(1, 2, 3);
        backend.render(|ui| {
            ui.set_theme(theme);
            let _ = ui.streaming_markdown(&mut state);
        });
        assert_eq!(
            backend.buffer().get(0, 0).style.fg,
            Some(Color::Rgb(1, 2, 3))
        );
    }

    #[test]
    fn start_clear_and_clone_drop_the_parsed_lines() {
        let mut backend = TestBackend::new(40, 6);
        let mut state = StreamingMarkdownState::new();
        state.push("one\ntwo\nthree");
        render(&mut backend, &mut state);
        assert_eq!(state.cache.ops.len(), 3);

        // A clone carries the content, not the derived lines, and renders
        // the same once it has parsed them.
        let mut copy = state.clone();
        assert!(copy.cache.ops.is_empty());
        let original = backend.to_string();
        render(&mut backend, &mut copy);
        assert_eq!(backend.to_string(), original);
        assert_eq!(copy.cache.ops, state.cache.ops);

        state.clear();
        assert!(state.cache.ops.is_empty());
        state.push("again");
        render(&mut backend, &mut state);
        state.start();
        assert!(state.cache.ops.is_empty());
        assert_eq!(state.cache.ops.capacity(), 0, "the storage is released too");
    }
}
