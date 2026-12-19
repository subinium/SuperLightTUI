//! Grapheme index of a [`TextInputState`] value (#514).
//!
//! `text_input` works in grapheme-cluster indices (the cursor, the
//! selection) and display columns (horizontal scrolling), while the value is
//! a byte string. Answering "where is cluster `i`" by segmenting from the
//! start costs O(i) per question, and a frame asked several of them: with the
//! cursor at the end of a long value every frame walked the whole value a
//! few times, focused or not.
//!
//! [`ValueIndex`] segments the value once and keeps a checkpoint every
//! [`STRIDE`] clusters, so a lookup walks at most `STRIDE` clusters from the
//! nearest checkpoint. `TextInputState::value` is public and may change
//! without the widget seeing an edit, so every lookup first compares the
//! value against the copy the index was built from (one byte comparison, the
//! same policy as the textarea wrap cache). When it differs, the checkpoints
//! before the first changed byte are kept and segmentation resumes from the
//! last of them: typing at the end of a long value re-segments a few dozen
//! clusters, not the value.

use super::*;

/// Clusters between two checkpoints: the most a lookup walks.
pub(crate) const STRIDE: usize = 64;

/// Grapheme-cluster checkpoints of one string; see the module docs.
#[derive(Clone, Default)]
pub(crate) struct ValueIndex {
    /// The value the checkpoints describe.
    text: String,
    /// `(byte, column)` where cluster `k * STRIDE` starts, for every `k`.
    /// Columns count each cluster as `max(1, width)` cells, the unit the
    /// widget scrolls in. Empty until the first lookup.
    marks: Vec<(usize, usize)>,
    /// Number of clusters in `text`.
    len: usize,
    /// Display columns of `text`.
    width: usize,
    /// Clusters segmented so far (tests pin the cost of a frame with it).
    #[cfg(test)]
    pub(crate) walked: usize,
}

impl std::fmt::Debug for ValueIndex {
    // The copy of the value stays out of `Debug` output: a masked input's
    // plaintext must not end up in logs through its state.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValueIndex")
            .field("len", &self.len)
            .field("width", &self.width)
            .field("marks", &self.marks.len())
            .finish_non_exhaustive()
    }
}

/// Display columns the widget gives one cluster.
fn cells(cluster: &str) -> usize {
    crate::context::cluster_width(cluster).max(1) as usize
}

/// Length of the longest common byte prefix of `a` and `b`.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    const CHUNK: usize = 64;
    let shared = a.len().min(b.len());
    let mut at = 0;
    // Whole chunks compare as slices (a `memcmp`), the tail byte by byte.
    while at + CHUNK <= shared && a[at..at + CHUNK] == b[at..at + CHUNK] {
        at += CHUNK;
    }
    while at < shared && a[at] == b[at] {
        at += 1;
    }
    at
}

impl ValueIndex {
    /// Bring the checkpoints up to date with `value`.
    fn refresh(&mut self, value: &str) {
        if !self.marks.is_empty() && self.text == value {
            return;
        }
        // Checkpoint `(b, _)` survives when the scalar starting at `b` and
        // everything before it are unchanged: whether `b` is a cluster
        // boundary depends only on those, and so do the clusters (and
        // columns) before it. Flooring the common prefix to a char boundary
        // keeps exactly the checkpoints whose scalar lies inside it.
        let mut common = common_prefix(self.text.as_bytes(), value.as_bytes());
        while !value.is_char_boundary(common) {
            common -= 1;
        }
        let keep = self
            .marks
            .partition_point(|&(byte, _)| byte < common)
            .max(1);
        self.marks.truncate(keep);
        if self.marks.is_empty() {
            self.marks.push((0, 0));
        }
        let first = self.marks.len() - 1;
        let (start, mut col) = self.marks[first];
        let mut index = first * STRIDE;
        // Segmenting from a cluster boundary yields the same clusters as
        // segmenting the whole value (the property-based test below checks
        // this against a full walk).
        for (offset, cluster) in value[start..].grapheme_indices(true) {
            if index.is_multiple_of(STRIDE) && index > first * STRIDE {
                self.marks.push((start + offset, col));
            }
            col += cells(cluster);
            index += 1;
        }
        #[cfg(test)]
        {
            self.walked += index - first * STRIDE;
        }
        self.len = index;
        self.width = col;
        self.text.truncate(common.min(self.text.len()));
        // `truncate` needs a char boundary of `text`; the common prefix is
        // one in both strings, as their bytes agree up to it.
        self.text.push_str(&value[common..]);
    }

    /// The first cluster at or after checkpoint `mark` for which `stop`
    /// holds, as `(cluster index, byte, column, cluster)`.
    fn find_from<'v>(
        &mut self,
        value: &'v str,
        mark: usize,
        mut stop: impl FnMut(usize, usize, usize, &str) -> bool,
    ) -> Option<(usize, usize, usize, &'v str)> {
        let (start, mut col) = self.marks[mark];
        let mut found = None;
        #[cfg(test)]
        let mut steps = 0;
        for (step, (offset, cluster)) in value[start..].grapheme_indices(true).enumerate() {
            let (index, byte) = (mark * STRIDE + step, start + offset);
            #[cfg(test)]
            {
                steps = step + 1;
            }
            if stop(index, byte, col, cluster) {
                found = Some((index, byte, col, cluster));
                break;
            }
            col += cells(cluster);
        }
        #[cfg(test)]
        {
            self.walked += steps;
        }
        found
    }

    /// Number of grapheme clusters in `value`.
    pub(crate) fn len(&mut self, value: &str) -> usize {
        self.refresh(value);
        self.len
    }

    /// `(byte, column)` where cluster `index` of `value` starts; the end of
    /// the value for `index >= len`.
    pub(crate) fn locate(&mut self, value: &str, index: usize) -> (usize, usize) {
        self.refresh(value);
        if index >= self.len {
            return (value.len(), self.width);
        }
        self.find_from(value, index / STRIDE, |at, _, _, _| at == index)
            .map_or((value.len(), self.width), |(_, byte, col, _)| (byte, col))
    }

    /// `(index, byte, column)` of the first cluster of `value` that ends
    /// after column `col` (the cluster covering `col`); the end of the value
    /// when no cluster reaches that far.
    pub(crate) fn seek_column(&mut self, value: &str, col: usize) -> (usize, usize, usize) {
        self.refresh(value);
        if col >= self.width {
            return (self.len, value.len(), self.width);
        }
        // Checkpoint columns strictly increase (every cluster is at least
        // one cell wide), so the covering cluster follows the last
        // checkpoint at or before `col`.
        let mark = self
            .marks
            .partition_point(|&(_, at)| at <= col)
            .saturating_sub(1);
        self.find_from(value, mark, |_, _, at, cluster| at + cells(cluster) > col)
            .map_or(
                (self.len, value.len(), self.width),
                |(index, byte, at, _)| (index, byte, at),
            )
    }

    /// Number of clusters of `value` that start before byte `byte`: the
    /// cluster index of a cursor placed at that edge (see
    /// [`grapheme_cursor_after`]).
    pub(crate) fn cursor_after(&mut self, value: &str, byte: usize) -> usize {
        self.refresh(value);
        if byte == 0 {
            return 0;
        }
        let mark = self
            .marks
            .partition_point(|&(at, _)| at < byte)
            .saturating_sub(1);
        self.find_from(value, mark, |_, at, _, _| at >= byte)
            .map_or(self.len, |(index, ..)| index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn check(index: &mut ValueIndex, value: &str) {
        // Full walk: `(byte, column, cells)` of every cluster.
        let mut col = 0;
        let clusters: Vec<(usize, usize, usize)> = value
            .grapheme_indices(true)
            .map(|(byte, cluster)| {
                let at = (byte, col, cells(cluster));
                col += at.2;
                at
            })
            .collect();
        let width = col;
        let len = clusters.len();
        assert_eq!(index.len(value), len, "len of {value:?}");
        for (i, &(byte, col, _)) in clusters.iter().enumerate() {
            assert_eq!(
                index.locate(value, i),
                (byte, col),
                "locate {i} in {value:?}"
            );
        }
        assert_eq!(index.locate(value, len), (value.len(), width));
        assert_eq!(index.locate(value, len + 3), (value.len(), width));
        let mut covering = 0;
        for col in 0..=width + 1 {
            while covering < len && clusters[covering].1 + clusters[covering].2 <= col {
                covering += 1;
            }
            let expected = clusters
                .get(covering)
                .map_or((len, value.len(), width), |&(byte, at, _)| {
                    (covering, byte, at)
                });
            assert_eq!(
                index.seek_column(value, col),
                expected,
                "seek {col} in {value:?}"
            );
        }
        for byte in (0..=value.len()).filter(|&byte| value.is_char_boundary(byte)) {
            assert_eq!(
                index.cursor_after(value, byte),
                grapheme_cursor_after(value, byte),
                "cursor_after {byte} in {value:?}"
            );
        }
    }

    fn piece() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            proptest::sample::select(vec![
                "a",
                "b",
                " ",
                "\r",
                "\n",
                "\u{301}",
                "\u{200d}",
                "\u{600}",
                "\u{903}",
                "\u{915}",
                "\u{94d}",
                "\u{1100}",
                "\u{1161}",
                "\u{11a8}",
                "\u{1f1f0}",
                "\u{1f1f7}",
                "\u{1f469}",
                "\u{1f4bb}",
                "\u{1f3fd}",
                "가",
                "漢",
                "e\u{301}",
            ]),
            0..12,
        )
        .prop_map(|parts| parts.concat())
    }

    #[test]
    fn checkpoints_span_long_values() {
        let mut index = ValueIndex::default();
        let value = "가a🇰🇷".repeat(200);
        check(&mut index, &value);
        let mut edited = value.clone();
        edited.insert_str(edited.len() / 2, "\u{301}漢");
        check(&mut index, &edited);
        check(&mut index, "");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]
        /// The index answers exactly what a full walk answers, before and
        /// after arbitrary edits (incremental re-segmentation included).
        #[test]
        fn index_matches_a_full_walk_across_edits(
            base in proptest::collection::vec(piece(), 0..24),
            edits in proptest::collection::vec((any::<proptest::sample::Index>(), any::<proptest::sample::Index>(), piece()), 1..6),
        ) {
            let mut value = base.concat();
            let mut index = ValueIndex::default();
            check(&mut index, &value);
            for (at, cut, inserted) in edits {
                let bounds: Vec<usize> = (0..=value.len()).filter(|&b| value.is_char_boundary(b)).collect();
                let start = bounds[at.index(bounds.len())];
                let tail: Vec<usize> = bounds.iter().copied().filter(|&b| b >= start).collect();
                let end = tail[cut.index(tail.len()).min(2)];
                value.replace_range(start..end, &inserted);
                check(&mut index, &value);
            }
        }

        /// Inserting at a cluster boundary never yields more clusters than
        /// the value and the inserted text have apart: the bound behind the
        /// `max_length` shortcut in `insert_text_as`.
        #[test]
        fn insertion_never_adds_clusters(
            value in piece(), more in piece(), text in piece(), at in any::<proptest::sample::Index>(),
        ) {
            let value = value + &more;
            let starts: Vec<usize> = value
                .grapheme_indices(true)
                .map(|(byte, _)| byte)
                .chain(std::iter::once(value.len()))
                .collect();
            let byte = starts[at.index(starts.len())];
            let mut result = value.clone();
            result.insert_str(byte, &text);
            prop_assert!(
                result.graphemes(true).count()
                    <= value.graphemes(true).count() + text.graphemes(true).count()
            );
        }
    }
}
