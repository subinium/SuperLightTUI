//! Keyword-based fallback syntax highlighter and tree-sitter line renderer
//! for code blocks.

use super::*;
use crate::widgets::CodeSpan;

const KEYWORDS: &[&str] = &[
    "fn",
    "let",
    "mut",
    "pub",
    "use",
    "impl",
    "struct",
    "enum",
    "trait",
    "type",
    "const",
    "static",
    "if",
    "else",
    "match",
    "for",
    "while",
    "loop",
    "return",
    "break",
    "continue",
    "where",
    "self",
    "super",
    "crate",
    "mod",
    "async",
    "await",
    "move",
    "ref",
    "in",
    "as",
    "true",
    "false",
    "Some",
    "None",
    "Ok",
    "Err",
    "Self",
    "def",
    "class",
    "import",
    "from",
    "pass",
    "lambda",
    "yield",
    "with",
    "try",
    "except",
    "raise",
    "finally",
    "elif",
    "del",
    "global",
    "nonlocal",
    "assert",
    "is",
    "not",
    "and",
    "or",
    "function",
    "var",
    "const",
    "export",
    "default",
    "switch",
    "case",
    "throw",
    "catch",
    "typeof",
    "instanceof",
    "new",
    "delete",
    "void",
    "this",
    "null",
    "undefined",
    "func",
    "package",
    "defer",
    "go",
    "chan",
    "select",
    "range",
    "map",
    "interface",
    "fallthrough",
    "nil",
];

pub(super) fn render_tree_sitter_lines(
    ui: &mut Context,
    lines: &[Vec<(String, crate::style::Style)>],
) {
    for segs in lines {
        if segs.is_empty() {
            ui.text(" ");
        } else {
            ui.line(|ui| {
                for (text, style) in segs {
                    ui.styled(text, *style);
                }
            });
        }
    }
}

/// Record one code line colored by the keyword fallback highlighter.
pub(super) fn render_highlighted_line(ui: &mut Context, line: &str) {
    let theme = ui.theme;
    tokenize_code_line(line, &theme, |text, fg, italic| {
        record_code_token(ui, text, fg, italic);
    });
}

/// The tokens [`render_highlighted_line`] records for `line`, as data.
///
/// Lets a caller that renders the same line on many frames tokenize it once
/// and replay the result with [`render_code_spans`].
pub(super) fn fallback_code_spans(line: &str, theme: &Theme) -> Vec<CodeSpan> {
    let mut spans = Vec::new();
    tokenize_code_line(line, theme, |text, fg, italic| {
        spans.push(CodeSpan {
            text: text.to_string(),
            fg,
            italic,
        });
    });
    // Kept for as long as the stream is: drop the growth slack.
    spans.shrink_to_fit();
    spans
}

/// Record tokens produced by [`fallback_code_spans`].
pub(super) fn render_code_spans(ui: &mut Context, spans: &[CodeSpan]) {
    for span in spans {
        record_code_token(ui, &span.text, span.fg, span.italic);
    }
}

fn record_code_token(ui: &mut Context, text: &str, fg: Option<Color>, italic: bool) {
    let token = ui.text(text);
    match (fg, italic) {
        (Some(color), true) => {
            token.fg(color).italic();
        }
        (Some(color), false) => {
            token.fg(color);
        }
        (None, _) => {}
    }
}

/// Split `line` into colored tokens, in order, handing each to
/// `token(text, color, italic)`. A `None` color keeps the inherited one.
fn tokenize_code_line(line: &str, theme: &Theme, mut token: impl FnMut(&str, Option<Color>, bool)) {
    let syntax = theme.syntax;
    let keyword_color = syntax.keyword;
    let string_color = syntax.string;
    let comment_color = theme.text_dim;
    let number_color = syntax.number;
    let fn_color = syntax.function;
    let macro_color = syntax.macro_;

    let trimmed = line.trim_start();
    let indent = &line[..line.len() - trimmed.len()];
    if !indent.is_empty() {
        token(indent, None, false);
    }

    if trimmed.starts_with("//") {
        token(trimmed, Some(comment_color), true);
        return;
    }

    let mut pos = 0;

    while pos < trimmed.len() {
        let ch = trimmed.as_bytes()[pos];

        if ch == b'"' {
            // An unclosed quote (a multi-line string, or a line that is still
            // streaming in) colors through the end of the line.
            let end = trimmed[pos + 1..]
                .find('"')
                .map_or(trimmed.len(), |end| pos + end + 2);
            token(&trimmed[pos..end], Some(string_color), false);
            pos = end;
            continue;
        }

        if ch.is_ascii_digit() && (pos == 0 || !trimmed.as_bytes()[pos - 1].is_ascii_alphanumeric())
        {
            let end = trimmed[pos..]
                .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '_')
                .map_or(trimmed.len(), |e| pos + e);
            token(&trimmed[pos..end], Some(number_color), false);
            pos = end;
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == b'_' {
            let end = trimmed[pos..]
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .map_or(trimmed.len(), |e| pos + e);
            let word = &trimmed[pos..end];

            if end < trimmed.len() && trimmed.as_bytes()[end] == b'!' {
                token(&trimmed[pos..end + 1], Some(macro_color), false);
                pos = end + 1;
            } else if end < trimmed.len()
                && trimmed.as_bytes()[end] == b'('
                && !KEYWORDS.contains(&word)
            {
                token(word, Some(fn_color), false);
                pos = end;
            } else if KEYWORDS.contains(&word) {
                token(word, Some(keyword_color), false);
                pos = end;
            } else {
                token(word, None, false);
                pos = end;
            }
            continue;
        }

        // Plain run: always consume the character at `pos` before looking for
        // the next token start, so every iteration makes progress.
        let first = trimmed[pos..].chars().next().map_or(1, char::len_utf8);
        let end = trimmed[pos + first..]
            .find(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '"')
            .map_or(trimmed.len(), |e| pos + first + e);
        token(&trimmed[pos..end], None, false);
        pos = end;
    }
}

#[cfg(test)]
mod fallback_syntax_theme_tests {
    use super::*;
    use crate::TestBackend;

    /// Renders `line` through the fallback highlighter and returns the row.
    fn highlighted_row(line: &'static str) -> String {
        let mut backend = TestBackend::new(60, 2);
        backend.render(|ui| {
            ui.line(|ui| render_highlighted_line(ui, line));
        });
        backend.line(0)
    }

    #[test]
    fn unclosed_string_terminates_and_colors_to_end_of_line() {
        // Used to spin forever: the plain-run scan found the same `"` again
        // at offset 0 and never advanced.
        assert_eq!(highlighted_row("let s = \"abc").trim_end(), "let s = \"abc");
        assert_eq!(
            highlighted_row("println!(\"Hel").trim_end(),
            "println!(\"Hel"
        );

        let mut theme = Theme::dark();
        theme.syntax.string = Color::Rgb(4, 5, 6);
        let mut backend = TestBackend::new(20, 1);
        backend.render(|ui| {
            ui.set_theme(theme);
            ui.line(|ui| render_highlighted_line(ui, "x = \"ab"));
        });
        let buffer = backend.buffer();
        for x in 4..7 {
            assert_eq!(
                buffer.get(x, 0).style.fg,
                Some(Color::Rgb(4, 5, 6)),
                "column {x} belongs to the unclosed string"
            );
        }
    }

    #[test]
    fn every_line_shape_terminates_and_round_trips() {
        for line in [
            "\"",
            "\"\"\"",
            "a\"b\"c\"",
            "1.0_f32 + x1 - 2",
            "한글 = \"문자열",
            "é\"",
            "(((",
            "   ",
            "",
            "foo!(bar(1), \"x\") // tail",
        ] {
            assert_eq!(
                highlighted_row(line).trim_end(),
                line.trim_end(),
                "{line:?}"
            );
        }
    }

    /// Replaying stored tokens records exactly what tokenizing on the spot
    /// records, cell for cell.
    #[test]
    fn stored_spans_replay_to_the_same_cells_as_direct_rendering() {
        for line in [
            "    let value = call(42, \"x\"); // tail",
            "// a comment line",
            "println!(\"Hel",
            "한글 = \"문자열",
            "",
        ] {
            let mut direct = TestBackend::new(60, 1);
            direct.render(|ui| {
                ui.line(|ui| render_highlighted_line(ui, line));
            });
            let mut replayed = TestBackend::new(60, 1);
            replayed.render(|ui| {
                let spans = fallback_code_spans(line, &ui.theme);
                ui.line(|ui| render_code_spans(ui, &spans));
            });
            for x in 0..60 {
                assert_eq!(
                    direct.buffer().get(x, 0),
                    replayed.buffer().get(x, 0),
                    "{line:?} column {x}"
                );
            }
        }
    }

    #[test]
    fn fallback_highlighter_uses_custom_semantic_palette_with_reset_background() {
        let mut theme = Theme::dark();
        theme.bg = Color::Reset;
        theme.is_dark = true;
        theme.syntax.keyword = Color::Rgb(1, 2, 3);
        theme.syntax.string = Color::Rgb(4, 5, 6);
        theme.syntax.number = Color::Rgb(7, 8, 9);
        theme.syntax.function = Color::Rgb(10, 11, 12);
        theme.syntax.macro_ = Color::Rgb(13, 14, 15);

        let mut backend = TestBackend::new(40, 2);
        backend.render(|ui| {
            ui.set_theme(theme);
            ui.line(|ui| render_highlighted_line(ui, "let value = call(42, \"x\");"));
        });

        let buffer = backend.buffer();
        let colors: Vec<Option<Color>> = (0..backend.width())
            .map(|x| buffer.get(x, 0).style.fg)
            .collect();
        assert!(colors.contains(&Some(theme.syntax.keyword)));
        assert!(colors.contains(&Some(theme.syntax.string)));
        assert!(colors.contains(&Some(theme.syntax.number)));
        assert!(colors.contains(&Some(theme.syntax.function)));
    }
}
