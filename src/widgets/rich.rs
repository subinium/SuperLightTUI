//! Rich-content family state — rich log, streaming text / markdown, tool
//! approval, context items and the diff viewer.
//!
//! Rendered by `context/widgets/rich.rs`.

use super::*;

mod diff;
pub use diff::*;

/// State for the rich log viewer widget.
#[derive(Debug, Clone)]
pub struct RichLogState {
    /// Log entries to display, ordered from oldest to newest.
    entries: std::collections::VecDeque<RichLogEntry>,
    /// Scroll offset (0 = top).
    pub(crate) scroll_offset: usize,
    /// Whether to auto-scroll to bottom when new entries are added.
    pub auto_scroll: bool,
    /// Maximum number of entries to keep (None = unlimited).
    pub max_entries: Option<usize>,
}

/// A single entry in a RichLog.
#[derive(Debug, Clone)]
pub struct RichLogEntry {
    /// Styled text segments for this entry.
    pub segments: Vec<(String, Style)>,
}

impl RichLogState {
    /// Default maximum entry cap used by [`RichLogState::new`].
    ///
    /// Long-running apps that push log entries continuously would otherwise
    /// accumulate state without bound. Use [`RichLogState::new_unbounded`] to
    /// opt out explicitly.
    pub const DEFAULT_MAX_ENTRIES: usize = 10_000;

    /// Create an empty rich log state with the default entry cap
    /// ([`Self::DEFAULT_MAX_ENTRIES`]).
    pub fn new() -> Self {
        Self {
            max_entries: Some(Self::DEFAULT_MAX_ENTRIES),
            ..Self::new_unbounded()
        }
    }

    /// Create an empty rich log state without an entry cap.
    ///
    /// Prefer [`RichLogState::new`] in long-running apps. Use this constructor
    /// only when the host explicitly bounds growth elsewhere.
    pub fn new_unbounded() -> Self {
        Self {
            entries: std::collections::VecDeque::new(),
            scroll_offset: 0,
            auto_scroll: true,
            max_entries: None,
        }
    }

    /// Add a single-style entry to the log.
    pub fn push(&mut self, text: impl Into<String>, style: Style) {
        self.push_segments(vec![(text.into(), style)]);
    }

    /// Add a plain text entry using default style.
    pub fn push_plain(&mut self, text: impl Into<String>) {
        self.push(text, Style::new());
    }

    /// Add a multi-segment styled entry to the log.
    pub fn push_segments(&mut self, segments: Vec<(String, Style)>) {
        self.push_entry(RichLogEntry { segments });
    }

    /// Add a pre-built entry to the log and enforce the configured cap.
    ///
    /// This replaces direct `entries.push(...)` access from earlier releases.
    pub fn push_entry(&mut self, entry: RichLogEntry) {
        self.entries.push_back(entry);

        if let Some(max_entries) = self.max_entries
            && self.entries.len() > max_entries
        {
            let remove_count = self.entries.len() - max_entries;
            for _ in 0..remove_count {
                let _ = self.entries.pop_front();
            }
            self.scroll_offset = self.scroll_offset.saturating_sub(remove_count);
        }

        if self.auto_scroll {
            self.scroll_offset = usize::MAX;
        }
    }

    /// Clear all entries and reset scroll position.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.scroll_offset = 0;
    }

    /// Return number of entries in the log.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return true when no entries are present.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate over entries from oldest to newest.
    ///
    /// This replaces `entries.iter()` from earlier releases. Use [`entry`](Self::entry)
    /// for indexed access.
    pub fn entries(
        &self,
    ) -> impl DoubleEndedIterator<Item = &RichLogEntry> + ExactSizeIterator + '_ {
        self.entries.iter()
    }

    /// Mutably iterate over entries from oldest to newest.
    ///
    /// Entry contents may be changed, but insertion and removal remain behind
    /// [`push_entry`](Self::push_entry) and [`clear`](Self::clear) so retention
    /// invariants cannot be bypassed.
    pub fn entries_mut(
        &mut self,
    ) -> impl DoubleEndedIterator<Item = &mut RichLogEntry> + ExactSizeIterator + '_ {
        self.entries.iter_mut()
    }

    /// Return an entry by its zero-based position in oldest-to-newest order.
    ///
    /// This replaces `entries[index]` from earlier releases without exposing
    /// the retention storage type.
    pub fn entry(&self, index: usize) -> Option<&RichLogEntry> {
        self.entries.get(index)
    }

    /// Return a mutable entry by its zero-based position in retention order.
    pub fn entry_mut(&mut self, index: usize) -> Option<&mut RichLogEntry> {
        self.entries.get_mut(index)
    }
}

impl Default for RichLogState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod rich_log_tests {
    use super::*;

    fn texts(state: &RichLogState) -> Vec<&str> {
        state
            .entries()
            .map(|entry| entry.segments[0].0.as_str())
            .collect()
    }

    #[test]
    fn cap_zero_discards_every_push() {
        let mut state = RichLogState::new();
        state.auto_scroll = false;
        state.max_entries = Some(0);

        state.push_plain("discarded");

        assert!(state.is_empty());
        assert_eq!(state.scroll_offset, 0);
    }

    #[test]
    fn cap_one_retains_only_the_newest_entry() {
        let mut state = RichLogState::new();
        state.max_entries = Some(1);

        state.push_plain("first");
        state.push_plain("second");

        assert_eq!(texts(&state), ["second"]);
    }

    #[test]
    fn default_cap_retains_order_without_front_shifts() {
        let mut state = RichLogState::new();
        for index in 0..=RichLogState::DEFAULT_MAX_ENTRIES {
            state.push_plain(index.to_string());
        }

        assert_eq!(state.len(), RichLogState::DEFAULT_MAX_ENTRIES);
        assert_eq!(state.entry(0).unwrap().segments[0].0, "1");
        assert_eq!(
            state.entry(state.len() - 1).unwrap().segments[0].0,
            RichLogState::DEFAULT_MAX_ENTRIES.to_string()
        );
    }

    #[test]
    fn unbounded_state_retains_more_than_the_default_cap() {
        let mut state = RichLogState::new_unbounded();
        for index in 0..=RichLogState::DEFAULT_MAX_ENTRIES {
            state.push_plain(index.to_string());
        }

        assert_eq!(state.len(), RichLogState::DEFAULT_MAX_ENTRIES + 1);
        assert_eq!(state.entry(0).unwrap().segments[0].0, "0");
    }

    #[test]
    fn lowering_cap_evicts_in_bulk_on_the_next_push_and_adjusts_scroll() {
        let mut state = RichLogState::new_unbounded();
        state.auto_scroll = false;
        for index in 0..5 {
            state.push_plain(index.to_string());
        }
        state.scroll_offset = 4;
        state.max_entries = Some(2);

        state.push_plain("5");

        assert_eq!(texts(&state), ["4", "5"]);
        assert_eq!(state.scroll_offset, 0);
    }

    #[test]
    fn raising_and_disabling_cap_preserves_existing_order() {
        let mut state = RichLogState::new();
        state.max_entries = Some(1);
        state.push_plain("first");
        state.max_entries = Some(3);
        state.push_plain("second");
        state.push_plain("third");
        state.max_entries = None;
        state.push_plain("fourth");

        assert_eq!(texts(&state), ["first", "second", "third", "fourth"]);
    }

    #[test]
    fn entry_mutation_and_clear_preserve_state_contract() {
        let mut state = RichLogState::new();
        state.push_plain("before");
        state.entry_mut(0).unwrap().segments[0].0 = "after".to_owned();

        assert_eq!(texts(&state), ["after"]);

        state.clear();
        assert!(state.is_empty());
        assert_eq!(state.scroll_offset, 0);
    }
}

/// Order-sensitive 64-bit content fingerprint that can absorb its input in
/// pieces: feeding `a` then `b` gives the same value as feeding `a + b`.
///
/// The markdown caches use it to recognise text they have already parsed
/// without keeping a second copy of it, and to extend the fingerprint of a
/// stream's finished lines as more of them arrive. It is not a cryptographic
/// hash; equal fingerprints of equal-length text are treated as equal text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ContentFingerprint {
    state: u64,
    /// Up to seven bytes that have not filled a word yet.
    pending: u64,
    pending_len: u32,
    len: u64,
}

impl ContentFingerprint {
    const SEED: u64 = 0x9E37_79B9_7F4A_7C15;
    const MULTIPLIER: u64 = 0xD6E8_FEB8_6659_FD93;

    pub(crate) const fn new() -> Self {
        Self {
            state: Self::SEED,
            pending: 0,
            pending_len: 0,
            len: 0,
        }
    }

    /// Fingerprint of `bytes` fed in one piece.
    pub(crate) fn of(bytes: &[u8]) -> u64 {
        let mut fingerprint = Self::new();
        fingerprint.write(bytes);
        fingerprint.finish()
    }

    /// Multiply to 128 bits and fold the halves together, so every input bit
    /// reaches every output bit in one step.
    fn mix(state: u64, word: u64) -> u64 {
        let wide = u128::from(state ^ word) * u128::from(Self::MULTIPLIER);
        (wide as u64) ^ ((wide >> 64) as u64)
    }

    pub(crate) fn write(&mut self, mut bytes: &[u8]) {
        self.len = self.len.wrapping_add(bytes.len() as u64);
        // Top up a partly filled word first so the word boundaries, and with
        // them the result, do not depend on how the input was split.
        while self.pending_len > 0 {
            let Some((&byte, rest)) = bytes.split_first() else {
                return;
            };
            self.pending |= u64::from(byte) << (8 * self.pending_len);
            self.pending_len += 1;
            bytes = rest;
            if self.pending_len == 8 {
                self.state = Self::mix(self.state, self.pending);
                self.pending = 0;
                self.pending_len = 0;
            }
        }
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.state = Self::mix(self.state, u64::from_le_bytes(*word));
        }
        for &byte in rest {
            self.pending |= u64::from(byte) << (8 * self.pending_len);
            self.pending_len += 1;
        }
    }

    pub(crate) fn finish(&self) -> u64 {
        Self::mix(Self::mix(self.state, self.pending), self.len)
    }
}

/// The theme colors a parsed markdown document depends on. A parse is reused
/// only while all of them are unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkdownThemeKey {
    text: crate::style::Color,
    text_dim: crate::style::Color,
    accent: crate::style::Color,
    secondary: crate::style::Color,
    primary: crate::style::Color,
    border: crate::style::Color,
    syntax: crate::style::SyntaxPalette,
}

impl MarkdownThemeKey {
    pub(crate) fn of(theme: &crate::style::Theme) -> Self {
        Self {
            text: theme.text,
            text_dim: theme.text_dim,
            accent: theme.accent,
            secondary: theme.secondary,
            primary: theme.primary,
            border: theme.border,
            syntax: theme.syntax,
        }
    }
}

/// One token of a code line colored by the keyword fallback highlighter.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CodeSpan {
    pub(crate) text: String,
    /// `None` keeps the inherited text color.
    pub(crate) fg: Option<crate::style::Color>,
    pub(crate) italic: bool,
}

/// One parsed line of a [`StreamingMarkdownState`], ready to be recorded.
///
/// The typing cursor is not part of it: it blinks, and it only ever follows
/// the last line, so it is added while recording.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StreamOp {
    /// A single run of text in one style.
    Styled(String, Style),
    /// An empty line.
    Blank,
    /// A row of differently styled runs.
    Line(Vec<(String, Style)>),
    /// A line inside a code fence, already split into colored tokens.
    Code(Vec<CodeSpan>),
}

/// What [`Context::streaming_markdown`](crate::Context::streaming_markdown)
/// keeps between frames so a frame only parses text it has not seen.
///
/// Lines that end in a newline never change when more text is appended, so
/// their parsed form is kept and only the unfinished last line is parsed
/// again. The two fingerprints tie the kept lines to the bytes they came
/// from: `content` is a public field, and a caller may replace or edit it
/// without going through `push`.
pub(crate) struct StreamingMarkdownCache {
    /// One entry per line of the parsed content.
    pub(crate) ops: Vec<StreamOp>,
    pub(crate) theme: Option<MarkdownThemeKey>,
    /// Length of the content `ops` was parsed from.
    pub(crate) content_len: usize,
    /// Bytes covered by newline-terminated lines.
    pub(crate) complete_len: usize,
    /// `ops[..complete_ops]` are the lines within `complete_len`.
    pub(crate) complete_ops: usize,
    /// Fingerprint of `content[..complete_len]`.
    pub(crate) complete_fingerprint: ContentFingerprint,
    /// Fingerprint of `content[complete_len..]`, the unfinished last line.
    pub(crate) tail_fingerprint: u64,
    /// Code-fence state after the complete lines.
    pub(crate) complete_in_code_block: bool,
    pub(crate) complete_code_block_lang: String,
    /// Code-fence state at the end of the content.
    pub(crate) in_code_block: bool,
    pub(crate) code_block_lang: String,
}

impl Default for StreamingMarkdownCache {
    fn default() -> Self {
        Self {
            ops: Vec::new(),
            theme: None,
            content_len: 0,
            complete_len: 0,
            complete_ops: 0,
            complete_fingerprint: ContentFingerprint::new(),
            tail_fingerprint: ContentFingerprint::of(&[]),
            complete_in_code_block: false,
            complete_code_block_lang: String::new(),
            in_code_block: false,
            code_block_lang: String::new(),
        }
    }
}

impl Clone for StreamingMarkdownCache {
    /// A clone starts without the parsed lines: they are derived from the
    /// content, and the first frame that renders the clone rebuilds them.
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for StreamingMarkdownCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamingMarkdownCache")
            .field("lines", &self.ops.len())
            .field("content_len", &self.content_len)
            .field("complete_len", &self.complete_len)
            .finish_non_exhaustive()
    }
}

/// State for a streaming text display.
///
/// Accumulates text chunks as they arrive from an LLM stream.
/// Pass to [`Context::streaming_text`](crate::Context::streaming_text) each frame.
#[derive(Debug, Clone)]
pub struct StreamingTextState {
    /// The accumulated text content.
    pub content: String,
    /// Whether the stream is still receiving data.
    pub streaming: bool,
    /// Cursor blink state (for the typing indicator).
    pub(crate) cursor_visible: bool,
    pub(crate) cursor_tick: u64,
    /// Monotonic content version, bumped on every content mutation
    /// (`push` / `start` / `clear`). See [`StreamingTextState::version`].
    pub(crate) version: u64,
}

impl StreamingTextState {
    /// Create a new empty streaming text state.
    pub fn new() -> Self {
        Self {
            content: String::new(),
            streaming: false,
            cursor_visible: true,
            cursor_tick: 0,
            version: 0,
        }
    }

    /// Append a chunk of text (e.g., from an LLM stream delta).
    pub fn push(&mut self, chunk: &str) {
        self.content.push_str(chunk);
        self.version = self.version.wrapping_add(1);
    }

    /// Mark the stream as complete (hides the typing cursor).
    pub fn finish(&mut self) {
        self.streaming = false;
    }

    /// Start a new streaming session, clearing previous content.
    pub fn start(&mut self) {
        self.content.clear();
        self.streaming = true;
        self.cursor_visible = true;
        self.cursor_tick = 0;
        self.version = self.version.wrapping_add(1);
    }

    /// Clear all content and reset state.
    pub fn clear(&mut self) {
        self.content.clear();
        self.streaming = false;
        self.cursor_visible = true;
        self.cursor_tick = 0;
        self.version = self.version.wrapping_add(1);
    }

    /// Monotonic version counter, bumped on every content mutation
    /// (`push` / `start` / `clear`).
    ///
    /// The stream itself changes every token, so this value is **not** a
    /// useful cache key for the streaming region. Its purpose is the
    /// inverse: it lets you detect when the stream *did* change so you can
    /// decide whether the *surrounding static chrome* is stable. Combine a
    /// hash of your non-streaming inputs into a key for
    /// [`ContainerBuilder::cached`](crate::ContainerBuilder::cached) and wrap
    /// the chrome — not the stream — in it.
    ///
    /// Since 0.21.0.
    ///
    /// # Example
    /// ```no_run
    /// let mut stream = slt::StreamingTextState::new();
    /// stream.push("hello");
    /// assert_eq!(stream.version(), 1);
    /// stream.push(" world");
    /// assert_eq!(stream.version(), 2);
    /// ```
    pub fn version(&self) -> u64 {
        self.version
    }
}

impl Default for StreamingTextState {
    fn default() -> Self {
        Self::new()
    }
}

/// State for a streaming markdown display.
///
/// Accumulates markdown chunks as they arrive from an LLM stream.
/// Pass to [`Context::streaming_markdown`](crate::Context::streaming_markdown) each frame.
///
/// The state also keeps the parsed form of the lines it has already
/// rendered, so a frame parses only what was appended since the previous
/// one. That copy is several times the size of `content` (around ten times
/// for text that is mostly short code tokens) and is released by
/// [`start`](Self::start) and [`clear`](Self::clear).
#[derive(Debug, Clone)]
pub struct StreamingMarkdownState {
    /// The accumulated markdown content.
    pub content: String,
    /// Whether the stream is still receiving data.
    pub streaming: bool,
    /// Cursor blink state (for the typing indicator).
    pub cursor_visible: bool,
    /// Cursor animation tick counter.
    pub cursor_tick: u64,
    /// Whether the parser is currently inside a fenced code block.
    pub in_code_block: bool,
    /// Language label of the active fenced code block.
    pub code_block_lang: String,
    /// Monotonic content version, bumped on every content mutation
    /// (`push` / `start` / `clear`). See [`StreamingMarkdownState::version`].
    pub(crate) version: u64,
    /// Parsed lines of `content`, reused across frames.
    pub(crate) cache: StreamingMarkdownCache,
}

impl StreamingMarkdownState {
    /// Create a new empty streaming markdown state.
    pub fn new() -> Self {
        Self {
            content: String::new(),
            streaming: false,
            cursor_visible: true,
            cursor_tick: 0,
            in_code_block: false,
            code_block_lang: String::new(),
            version: 0,
            cache: StreamingMarkdownCache::default(),
        }
    }

    /// Append a markdown chunk (e.g., from an LLM stream delta).
    pub fn push(&mut self, chunk: &str) {
        self.content.push_str(chunk);
        self.version = self.version.wrapping_add(1);
    }

    /// Start a new streaming session, clearing previous content.
    pub fn start(&mut self) {
        self.content.clear();
        self.streaming = true;
        self.cursor_visible = true;
        self.cursor_tick = 0;
        self.in_code_block = false;
        self.code_block_lang.clear();
        self.version = self.version.wrapping_add(1);
        self.cache = StreamingMarkdownCache::default();
    }

    /// Mark the stream as complete (hides the typing cursor).
    pub fn finish(&mut self) {
        self.streaming = false;
    }

    /// Clear all content and reset state.
    pub fn clear(&mut self) {
        self.content.clear();
        self.streaming = false;
        self.cursor_visible = true;
        self.cursor_tick = 0;
        self.in_code_block = false;
        self.code_block_lang.clear();
        self.version = self.version.wrapping_add(1);
        self.cache = StreamingMarkdownCache::default();
    }

    /// Monotonic version counter, bumped on every content mutation
    /// (`push` / `start` / `clear`).
    ///
    /// As with [`StreamingTextState::version`], use this to detect stream
    /// deltas and key the *surrounding static chrome* into
    /// [`ContainerBuilder::cached`](crate::ContainerBuilder::cached) — not to
    /// cache the stream region itself.
    ///
    /// Since 0.21.0.
    ///
    /// # Example
    /// ```no_run
    /// let mut md = slt::StreamingMarkdownState::new();
    /// md.push("# Title");
    /// assert_eq!(md.version(), 1);
    /// ```
    pub fn version(&self) -> u64 {
        self.version
    }
}

impl Default for StreamingMarkdownState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod content_fingerprint_tests {
    use super::ContentFingerprint;

    #[test]
    fn fingerprint_does_not_depend_on_how_the_input_is_split() {
        let text: Vec<u8> = (0..257u32).map(|i| (i * 31 + 7) as u8).collect();
        let whole = ContentFingerprint::of(&text);
        for split in 0..=text.len() {
            let mut pieces = ContentFingerprint::new();
            pieces.write(&text[..split]);
            pieces.write(&text[split..]);
            assert_eq!(pieces.finish(), whole, "split at {split}");
        }
        let mut bytewise = ContentFingerprint::new();
        for byte in &text {
            bytewise.write(std::slice::from_ref(byte));
        }
        assert_eq!(bytewise.finish(), whole);
    }

    #[test]
    fn fingerprint_tells_apart_edits_reorderings_and_lengths() {
        let base = ContentFingerprint::of(b"streaming markdown content");
        assert_eq!(base, ContentFingerprint::of(b"streaming markdown content"));
        assert_ne!(base, ContentFingerprint::of(b"streaming markdown Content"));
        assert_ne!(base, ContentFingerprint::of(b"markdown streaming content"));
        assert_ne!(
            base,
            ContentFingerprint::of(b"streaming markdown content\0")
        );
        // Trailing zero bytes change the length, not the pending word.
        assert_ne!(ContentFingerprint::of(b""), ContentFingerprint::of(b"\0"));
        assert_ne!(
            ContentFingerprint::of(b"\0"),
            ContentFingerprint::of(b"\0\0")
        );
    }
}

#[cfg(test)]
mod streaming_version_tests {
    //! Issue #273 — the monotonic `version()` counter on streaming states.
    use super::{StreamingMarkdownState, StreamingTextState};

    #[test]
    fn text_version_starts_at_zero_and_bumps_on_mutation() {
        let mut s = StreamingTextState::new();
        assert_eq!(s.version(), 0, "fresh state has version 0");
        s.push("a");
        assert_eq!(s.version(), 1);
        s.push("b");
        assert_eq!(s.version(), 2);
        s.start();
        assert_eq!(s.version(), 3, "start() is a mutation");
        s.clear();
        assert_eq!(s.version(), 4, "clear() is a mutation");
    }

    #[test]
    fn text_finish_does_not_bump_version() {
        let mut s = StreamingTextState::new();
        s.push("x");
        let v = s.version();
        s.finish();
        assert_eq!(s.version(), v, "finish() only toggles the streaming flag");
    }

    #[test]
    fn markdown_version_bumps_on_mutation() {
        let mut s = StreamingMarkdownState::new();
        assert_eq!(s.version(), 0);
        s.push("# h");
        assert_eq!(s.version(), 1);
        s.start();
        assert_eq!(s.version(), 2);
        s.clear();
        assert_eq!(s.version(), 3);
        let v = s.version();
        s.finish();
        assert_eq!(s.version(), v, "finish() does not bump");
    }
}

/// Approval state for a tool call.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalAction {
    /// No action taken yet.
    Pending,
    /// User approved the tool call.
    Approved,
    /// User rejected the tool call.
    Rejected,
}

/// State for a tool approval widget.
///
/// Displays a tool call with approve/reject buttons for human-in-the-loop
/// AI workflows. Pass to [`Context::tool_approval`](crate::Context::tool_approval)
/// each frame.
#[derive(Debug, Clone)]
pub struct ToolApprovalState {
    /// The name of the tool being invoked.
    pub tool_name: String,
    /// A human-readable description of what the tool will do.
    pub description: String,
    /// The current approval status.
    pub action: ApprovalAction,
}

impl ToolApprovalState {
    /// Create a new tool approval prompt.
    pub fn new(tool_name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            tool_name: tool_name.into(),
            description: description.into(),
            action: ApprovalAction::Pending,
        }
    }

    /// Reset to pending state.
    pub fn reset(&mut self) {
        self.action = ApprovalAction::Pending;
    }
}

/// Item in a context bar showing active context sources.
#[derive(Debug, Clone)]
pub struct ContextItem {
    /// Display label for this context source.
    pub label: String,
    /// Token count or size indicator.
    pub tokens: usize,
}

impl ContextItem {
    /// Create a new context item with a label and token count.
    pub fn new(label: impl Into<String>, tokens: usize) -> Self {
        Self {
            label: label.into(),
            tokens,
        }
    }
}
