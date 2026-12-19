//! Image preparation caches, protocol encoders and half-block / RGBA
//! fallback drawing for image widgets.

use super::*;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Identifies one rendered frame on one UI thread.
///
/// The preparation caches are process-wide while frames are not: every
/// lookup carries the stamp of the frame that asked, so a cache can tell
/// "used by the frame being built right now" (never evicted) from "left over
/// from an earlier frame" (evictable, and dropped once idle long enough).
/// The thread tag keeps two UIs on different threads, whose tick counters
/// are unrelated, from ageing out each other's entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameStamp {
    thread: u64,
    tick: u64,
    /// Frame start time. Tells apart frames that share a tick, such as the
    /// first frame of each freshly created headless backend.
    started: crate::clock::Instant,
}

impl FrameStamp {
    /// Stamp of the frame `ui` is building.
    pub(crate) fn of(ui: &Context) -> Self {
        Self::new(ui.tick, ui.frame_instant)
    }

    /// Stamp for the frame numbered `tick` that started at `started` on the
    /// calling thread.
    pub(crate) fn new(tick: u64, started: crate::clock::Instant) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};

        static NEXT_THREAD_TAG: AtomicU64 = AtomicU64::new(1);
        thread_local! {
            static THREAD_TAG: u64 = NEXT_THREAD_TAG.fetch_add(1, Ordering::Relaxed);
        }
        Self {
            // `try_with` fails only during thread teardown; the shared tag 0
            // merely makes such a frame's entries look foreign.
            thread: THREAD_TAG.try_with(|tag| *tag).unwrap_or(0),
            tick,
            started,
        }
    }
}

/// Size policy of a [`FrameCache`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct CacheLimits {
    /// Entry count the cache shrinks back to whenever older frames' entries
    /// can be dropped.
    pub entries: usize,
    /// Retained weight (bytes) the cache shrinks back to, likewise.
    pub weight: usize,
    /// Hard entry ceiling. Entries of the frame being built are never
    /// evicted, so one frame may hold more than `entries`; past this ceiling
    /// a new value is handed back uncached instead of growing the cache.
    pub frame_entries: usize,
    /// Hard weight ceiling, same rule as `frame_entries`.
    pub frame_weight: usize,
    /// Frames an entry may go unused before the next lookup drops it.
    pub idle_frames: u64,
}

/// Marks an entry that was not prepared from a caller-owned buffer.
pub(crate) const NO_SOURCE: usize = 0;

struct FrameCacheEntry<K, V> {
    key: K,
    value: V,
    weight: usize,
    /// Address of the caller buffer this entry was last prepared from, or
    /// [`NO_SOURCE`]. Only a lookup hint: the bytes behind an address can
    /// change, so a match is always confirmed against the cached copy.
    source: usize,
    used: FrameStamp,
}

/// Least-recently-used cache that never evicts what the current frame uses.
///
/// A plain bounded LRU thrashes as soon as one frame needs more entries than
/// its capacity: every insert evicts a value the same frame is about to ask
/// for again, so nothing is ever reused. Stamping entries with the frame that
/// last used them lets eviction skip those, and gives an age to drop entries
/// by once their view is gone.
pub(crate) struct FrameCache<K, V> {
    /// Front = least recently used.
    entries: VecDeque<FrameCacheEntry<K, V>>,
    total_weight: usize,
    limits: CacheLimits,
    swept: Option<FrameStamp>,
}

impl<K: PartialEq, V> FrameCache<K, V> {
    pub(crate) const fn new(limits: CacheLimits) -> Self {
        Self {
            entries: VecDeque::new(),
            total_weight: 0,
            limits,
            swept: None,
        }
    }

    /// Drop what this thread has not used for `idle_frames` frames. Runs on
    /// the first lookup of each frame.
    fn sweep(&mut self, stamp: FrameStamp) {
        if self.swept == Some(stamp) {
            return;
        }
        self.swept = Some(stamp);
        let idle_frames = self.limits.idle_frames;
        let total_weight = &mut self.total_weight;
        self.entries.retain(|entry| {
            let idle = entry.used.thread == stamp.thread
                && stamp.tick.saturating_sub(entry.used.tick) > idle_frames;
            if idle {
                *total_weight = total_weight.saturating_sub(entry.weight);
            }
            !idle
        });
    }

    fn touch(&mut self, index: usize, stamp: FrameStamp, source: usize) -> Option<(&K, &V)> {
        let mut entry = self.entries.remove(index)?;
        entry.used = stamp;
        entry.source = source;
        self.entries.push_back(entry);
        self.entries.back().map(|entry| (&entry.key, &entry.value))
    }

    /// Find the entry prepared from the caller buffer at `source`.
    ///
    /// `same` must confirm the cached value still equals the caller's data.
    /// A buffer that was rewritten in place, or freed and reallocated at the
    /// same address, fails that check and loses its hint.
    pub(crate) fn get_by_source(
        &mut self,
        stamp: FrameStamp,
        source: usize,
        mut same: impl FnMut(&K, &V) -> bool,
    ) -> Option<(&K, &V)> {
        self.sweep(stamp);
        let mut found = None;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if entry.source != source {
                continue;
            }
            if same(&entry.key, &entry.value) {
                found = Some(index);
                break;
            }
            entry.source = NO_SOURCE;
        }
        self.touch(found?, stamp, source)
    }

    /// Find the entry stored under `key` for which `same` holds, and remember
    /// `source` as the buffer it was asked for.
    pub(crate) fn get(
        &mut self,
        stamp: FrameStamp,
        key: &K,
        source: usize,
        mut same: impl FnMut(&V) -> bool,
    ) -> Option<&V> {
        self.sweep(stamp);
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.key == key && same(&entry.value))?;
        self.touch(index, stamp, source).map(|(_, value)| value)
    }

    /// Remove and return the highest-scoring entry no frame is using right
    /// now. `score` returns `None` for entries that do not qualify.
    pub(crate) fn take_best(
        &mut self,
        stamp: FrameStamp,
        mut score: impl FnMut(&K, &V) -> Option<usize>,
    ) -> Option<(K, V)> {
        self.sweep(stamp);
        let index = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.used != stamp)
            .filter_map(|(index, entry)| Some((score(&entry.key, &entry.value)?, index)))
            .max()?
            .1;
        let entry = self.entries.remove(index)?;
        self.total_weight = self.total_weight.saturating_sub(entry.weight);
        Some((entry.key, entry.value))
    }

    /// Store `value`, evicting least-recently-used entries of earlier frames
    /// to stay within the limits. Returns `false` when the frame being built
    /// already fills the hard ceiling, in which case nothing is stored.
    pub(crate) fn insert(
        &mut self,
        stamp: FrameStamp,
        key: K,
        value: V,
        weight: usize,
        source: usize,
    ) -> bool {
        self.sweep(stamp);
        let mut index = 0;
        while index < self.entries.len()
            && (self.entries.len() >= self.limits.entries
                || self.total_weight.saturating_add(weight) > self.limits.weight)
        {
            if self.entries[index].used == stamp {
                index += 1;
                continue;
            }
            if let Some(evicted) = self.entries.remove(index) {
                self.total_weight = self.total_weight.saturating_sub(evicted.weight);
            }
        }
        if self.entries.len() >= self.limits.frame_entries
            || self.total_weight.saturating_add(weight) > self.limits.frame_weight
        {
            return false;
        }
        self.total_weight = self.total_weight.saturating_add(weight);
        self.entries.push_back(FrameCacheEntry {
            key,
            value,
            weight,
            source,
            used: stamp,
        });
        true
    }

    /// Drop every entry and give the backing storage back.
    pub(crate) fn clear(&mut self) {
        self.entries = VecDeque::new();
        self.total_weight = 0;
        self.swept = None;
    }

    /// Number of cached entries.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Sum of the weights of the cached entries.
    #[cfg(test)]
    pub(crate) fn weight(&self) -> usize {
        self.total_weight
    }
}

/// Lock a process-wide cache. A panic while it was held leaves the cache
/// structurally valid, so a poisoned lock is still usable.
pub(crate) fn lock_cache<T>(cache: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Limits shared by the four image caches. The soft budget is what stays
/// resident between views; the hard ceiling only bounds how much one frame
/// can pin.
const IMAGE_CACHE_LIMITS: CacheLimits = CacheLimits {
    entries: 16,
    weight: 32 * 1024 * 1024,
    frame_entries: 256,
    frame_weight: 256 * 1024 * 1024,
    idle_frames: 600,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreparedRgbaKey {
    content_hash: u64,
    width: u32,
    height: u32,
    bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreparedHalfblockKey {
    content_hash: u64,
    width: u32,
    height: u32,
    cells: usize,
}

/// Everything a Sixel payload depends on: the source pixels (by content
/// hash and size), the palette size and the pixel box it is scaled to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "crossterm")]
pub(super) struct PreparedSixelKey {
    pub(super) content_hash: u64,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) colors: u32,
    pub(super) target_width: u32,
    pub(super) target_height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "crossterm")]
struct PreparedItermKey {
    content_hash: u64,
    bytes: usize,
    cols: u32,
    rows: u32,
    preserve_aspect: bool,
}

type HalfblockPixels = Arc<Vec<(Color, Color)>>;

static RGBA_CACHE: Mutex<FrameCache<PreparedRgbaKey, Arc<Vec<u8>>>> =
    Mutex::new(FrameCache::new(IMAGE_CACHE_LIMITS));

static HALFBLOCK_CACHE: Mutex<FrameCache<PreparedHalfblockKey, HalfblockPixels>> =
    Mutex::new(FrameCache::new(IMAGE_CACHE_LIMITS));

#[cfg(feature = "crossterm")]
type EncodedMedia = (u64, Arc<str>);

#[cfg(feature = "crossterm")]
static SIXEL_CACHE: Mutex<FrameCache<PreparedSixelKey, EncodedMedia>> =
    Mutex::new(FrameCache::new(IMAGE_CACHE_LIMITS));

/// An iTerm2 payload together with the file bytes it was encoded from, kept
/// so an unchanged file is recognised by comparison instead of by hashing.
#[cfg(feature = "crossterm")]
struct PreparedIterm {
    source: Box<[u8]>,
    payload_hash: u64,
    payload: Arc<str>,
}

#[cfg(feature = "crossterm")]
static ITERM_CACHE: Mutex<FrameCache<PreparedItermKey, PreparedIterm>> =
    Mutex::new(FrameCache::new(IMAGE_CACHE_LIMITS));

/// Drop every prepared image held by the process-wide caches.
pub(super) fn clear_image_caches() {
    lock_cache(&RGBA_CACHE).clear();
    lock_cache(&HALFBLOCK_CACHE).clear();
    #[cfg(feature = "crossterm")]
    {
        lock_cache(&SIXEL_CACHE).clear();
        lock_cache(&ITERM_CACHE).clear();
    }
}

/// Work counters for the tests that pin down what an unchanged frame costs.
#[cfg(test)]
pub(super) mod probe {
    use std::cell::Cell;

    thread_local! {
        /// Bytes fed to a content hash on this thread.
        pub(crate) static HASHED_BYTES: Cell<usize> = const { Cell::new(0) };
        /// Bytes copied into a cache on this thread.
        pub(crate) static COPIED_BYTES: Cell<usize> = const { Cell::new(0) };
        /// Protocol encoder runs (Sixel / iTerm2) on this thread.
        pub(crate) static ENCODES: Cell<usize> = const { Cell::new(0) };
    }

    pub(crate) fn add(counter: &'static std::thread::LocalKey<Cell<usize>>, amount: usize) {
        counter.with(|cell| cell.set(cell.get() + amount));
    }

    pub(crate) fn take(counter: &'static std::thread::LocalKey<Cell<usize>>) -> usize {
        counter.with(Cell::take)
    }
}

/// Validate and retain a caller's RGBA buffer for the frame's draw closures.
///
/// Returns the content hash that identifies the pixels to the terminal layer
/// and a shared copy of them. A buffer the previous frame already prepared is
/// recognised by its address and confirmed with one comparison against the
/// retained copy; the content hash is only computed for a buffer not seen
/// before.
pub(super) fn prepare_rgba(
    stamp: FrameStamp,
    data: &[u8],
    width: u32,
    height: u32,
) -> Option<(u64, Arc<Vec<u8>>)> {
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if pixels == 0 || pixels > crate::buffer::MAX_IMAGE_PIXELS {
        return None;
    }
    let expected = usize::try_from(pixels).ok()?.checked_mul(4)?;
    if data.len() < expected {
        return None;
    }
    let normalized = &data[..expected];
    let source = normalized.as_ptr() as usize;

    if let Some((key, prepared)) =
        lock_cache(&RGBA_CACHE).get_by_source(stamp, source, |key, prepared| {
            key.width == width && key.height == height && prepared.as_slice() == normalized
        })
    {
        return Some((key.content_hash, Arc::clone(prepared)));
    }

    // Hashed outside the lock: a large image takes milliseconds.
    let content_hash = crate::buffer::hash_rgba(normalized);
    #[cfg(test)]
    probe::add(&probe::HASHED_BYTES, normalized.len());
    let key = PreparedRgbaKey {
        content_hash,
        width,
        height,
        bytes: expected,
    };
    let mut cache = lock_cache(&RGBA_CACHE);
    if let Some(prepared) = cache.get(stamp, &key, source, |prepared| {
        prepared.as_slice() == normalized
    }) {
        return Some((content_hash, Arc::clone(prepared)));
    }

    let prepared = Arc::new(normalized.to_vec());
    #[cfg(test)]
    probe::add(&probe::COPIED_BYTES, expected);
    cache.insert(stamp, key, Arc::clone(&prepared), expected, source);
    Some((content_hash, prepared))
}

pub(super) fn prepare_halfblock(
    stamp: FrameStamp,
    pixels: &[(Color, Color)],
    width: u32,
    height: u32,
) -> Option<HalfblockPixels> {
    use std::hash::{Hash, Hasher};

    let cells = usize::try_from(u64::from(width).saturating_mul(u64::from(height))).ok()?;
    if cells == 0 || pixels.len() < cells {
        return None;
    }
    let pixels = &pixels[..cells];
    let source = pixels.as_ptr() as usize;
    let weight = cells.saturating_mul(std::mem::size_of::<(Color, Color)>());

    if let Some((_, prepared)) =
        lock_cache(&HALFBLOCK_CACHE).get_by_source(stamp, source, |key, prepared| {
            key.width == width && key.height == height && prepared.as_slice() == pixels
        })
    {
        return Some(Arc::clone(prepared));
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    pixels.hash(&mut hasher);
    #[cfg(test)]
    probe::add(&probe::HASHED_BYTES, weight);
    let key = PreparedHalfblockKey {
        content_hash: hasher.finish(),
        width,
        height,
        cells,
    };
    let mut cache = lock_cache(&HALFBLOCK_CACHE);
    if let Some(prepared) = cache.get(stamp, &key, source, |prepared| {
        prepared.as_slice() == pixels
    }) {
        return Some(Arc::clone(prepared));
    }

    let prepared = Arc::new(pixels.to_vec());
    #[cfg(test)]
    probe::add(&probe::COPIED_BYTES, weight);
    cache.insert(stamp, key, Arc::clone(&prepared), weight, source);
    Some(prepared)
}

/// Encode already prepared RGBA pixels as the Sixel payload `key` describes.
///
/// `key.content_hash` and `rgba` are what [`prepare_rgba`] returned, so the
/// image is not hashed and compared a second time on the way to the encoder.
#[cfg(feature = "crossterm")]
pub(super) fn prepare_sixel(
    stamp: FrameStamp,
    key: PreparedSixelKey,
    rgba: &[u8],
) -> Option<EncodedMedia> {
    if let Some(prepared) = lock_cache(&SIXEL_CACHE).get(stamp, &key, NO_SOURCE, |_| true) {
        return Some(prepared.clone());
    }

    let scaled = crate::sixel::resize_rgba(
        rgba,
        key.width,
        key.height,
        key.target_width,
        key.target_height,
    )?;
    let encoded: Arc<str> =
        crate::sixel::encode_sixel(&scaled, key.target_width, key.target_height, key.colors).into();
    #[cfg(test)]
    probe::add(&probe::ENCODES, 1);
    if encoded.is_empty() {
        return None;
    }
    let payload_hash = crate::buffer::hash_rgba(encoded.as_bytes());
    lock_cache(&SIXEL_CACHE).insert(
        stamp,
        key,
        (payload_hash, encoded.clone()),
        encoded.len(),
        NO_SOURCE,
    );
    Some((payload_hash, encoded))
}

#[cfg(feature = "crossterm")]
pub(super) fn prepare_iterm(
    stamp: FrameStamp,
    data: &[u8],
    cols: u32,
    rows: u32,
    preserve_aspect: bool,
) -> Option<EncodedMedia> {
    encoded_image_dimensions(data)?;
    let source = data.as_ptr() as usize;

    if let Some((_, prepared)) =
        lock_cache(&ITERM_CACHE).get_by_source(stamp, source, |key, prepared| {
            key.cols == cols
                && key.rows == rows
                && key.preserve_aspect == preserve_aspect
                && *prepared.source == *data
        })
    {
        return Some((prepared.payload_hash, prepared.payload.clone()));
    }

    let content_hash = crate::buffer::hash_rgba(data);
    #[cfg(test)]
    probe::add(&probe::HASHED_BYTES, data.len());
    let key = PreparedItermKey {
        content_hash,
        bytes: data.len(),
        cols,
        rows,
        preserve_aspect,
    };
    if let Some(prepared) =
        lock_cache(&ITERM_CACHE).get(stamp, &key, source, |prepared| *prepared.source == *data)
    {
        return Some((prepared.payload_hash, prepared.payload.clone()));
    }

    let encoded: Arc<str> =
        crate::iterm::encode_iterm_osc1337(data, cols, rows, preserve_aspect).into();
    #[cfg(test)]
    probe::add(&probe::ENCODES, 1);
    if encoded.is_empty() {
        return None;
    }
    let payload_hash = crate::buffer::hash_rgba(encoded.as_bytes());
    lock_cache(&ITERM_CACHE).insert(
        stamp,
        key,
        PreparedIterm {
            source: data.into(),
            payload_hash,
            payload: encoded.clone(),
        },
        encoded.len().saturating_add(data.len()),
        source,
    );
    Some((payload_hash, encoded))
}

pub(super) fn encoded_image_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() >= 24
        && data[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        && data[12..16] == *b"IHDR"
    {
        let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        return (width > 0 && height > 0).then_some((width, height));
    }

    if data.len() >= 10 && (&data[..6] == b"GIF87a" || &data[..6] == b"GIF89a") {
        let width = u32::from(u16::from_le_bytes([data[6], data[7]]));
        let height = u32::from(u16::from_le_bytes([data[8], data[9]]));
        return (width > 0 && height > 0).then_some((width, height));
    }

    if data.starts_with(&[0xff, 0xd8]) {
        let mut offset = 2usize;
        let scan_limit = data.len().min(1024 * 1024);
        while offset + 3 < scan_limit {
            if data[offset] != 0xff {
                offset += 1;
                continue;
            }
            while offset < scan_limit && data[offset] == 0xff {
                offset += 1;
            }
            if offset >= scan_limit {
                break;
            }
            let marker = data[offset];
            offset += 1;
            if marker == 0xd9 || marker == 0xda {
                break;
            }
            if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
                continue;
            }
            if offset + 1 >= scan_limit {
                break;
            }
            let segment_len = usize::from(u16::from_be_bytes([data[offset], data[offset + 1]]));
            if segment_len < 2 || offset.saturating_add(segment_len) > scan_limit {
                break;
            }
            let is_start_of_frame = matches!(
                marker,
                0xc0 | 0xc1
                    | 0xc2
                    | 0xc3
                    | 0xc5
                    | 0xc6
                    | 0xc7
                    | 0xc9
                    | 0xca
                    | 0xcb
                    | 0xcd
                    | 0xce
                    | 0xcf
            );
            if is_start_of_frame && segment_len >= 7 {
                let height = u32::from(u16::from_be_bytes([data[offset + 3], data[offset + 4]]));
                let width = u32::from(u16::from_be_bytes([data[offset + 5], data[offset + 6]]));
                return (width > 0 && height > 0).then_some((width, height));
            }
            offset = offset.saturating_add(segment_len);
        }
    }

    None
}

pub(super) fn image_fit_rows(
    src_width: u32,
    src_height: u32,
    cols: u32,
    cell_w: u32,
    cell_h: u32,
) -> u32 {
    if src_width == 0 || src_height == 0 || cell_w == 0 || cell_h == 0 {
        return 1;
    }

    ((cols as f64 * src_height as f64 * cell_w as f64) / (src_width as f64 * cell_h as f64))
        .ceil()
        .max(1.0) as u32
}

fn sample_rgba_color(
    data: &[u8],
    src_width: u32,
    src_height: u32,
    dst_x: u32,
    dst_y: u32,
    dst_width: u32,
    dst_height: u32,
) -> Option<Color> {
    if src_width == 0 || src_height == 0 || dst_width == 0 || dst_height == 0 {
        return None;
    }

    let src_x = (u64::from(dst_x) * u64::from(src_width) / u64::from(dst_width))
        .min(u64::from(src_width.saturating_sub(1)));
    let src_y = (u64::from(dst_y) * u64::from(src_height) / u64::from(dst_height))
        .min(u64::from(src_height.saturating_sub(1)));
    let pixel = src_y
        .saturating_mul(u64::from(src_width))
        .saturating_add(src_x);
    let idx = usize::try_from(pixel).ok().and_then(|p| p.checked_mul(4))?;
    let px = data.get(idx..idx + 4)?;
    if px[3] == 0 {
        None
    } else {
        Some(Color::Rgb(px[0], px[1], px[2]))
    }
}

fn draw_halfblock_cell(
    buf: &mut crate::Buffer,
    x: u32,
    y: u32,
    upper: Option<Color>,
    lower: Option<Color>,
) {
    match (upper, lower) {
        (Some(upper), Some(lower)) => {
            buf.set_char(x, y, '▀', Style::new().fg(upper).bg(lower));
        }
        (Some(upper), None) => {
            buf.set_char(x, y, '▀', Style::new().fg(upper));
        }
        (None, Some(lower)) => {
            buf.set_char(x, y, '▄', Style::new().fg(lower));
        }
        (None, None) => {
            buf.set_char(x, y, ' ', Style::new());
        }
    }
}

pub(super) fn draw_rgba_fallback(
    buf: &mut crate::Buffer,
    rect: Rect,
    rgba: &[u8],
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
) {
    let (source_x, source_y) = buf.draw_source_offset();
    let pixel_rows = rows.saturating_mul(2).max(1);
    for y in 0..rect.height {
        for x in 0..rect.width {
            let sx = source_x.saturating_add(x);
            let sy = source_y.saturating_add(y).saturating_mul(2);
            let upper = sample_rgba_color(rgba, width, height, sx, sy, cols, pixel_rows);
            let lower = sample_rgba_color(
                rgba,
                width,
                height,
                sx,
                sy.saturating_add(1),
                cols,
                pixel_rows,
            );
            draw_halfblock_cell(buf, rect.x + x, rect.y + y, upper, lower);
        }
    }
}

#[cfg(test)]
mod media_preparation_tests {
    use super::*;

    /// A frame of this test thread. Stamps with equal ticks are the same
    /// frame, exactly as two widget calls inside one frame closure are.
    fn frame(tick: u64) -> FrameStamp {
        static EPOCH: std::sync::OnceLock<crate::clock::Instant> = std::sync::OnceLock::new();
        FrameStamp::new(tick, *EPOCH.get_or_init(crate::clock::Instant::now))
    }

    const SMALL: CacheLimits = CacheLimits {
        entries: 16,
        weight: 1_000,
        frame_entries: 64,
        frame_weight: 4_000,
        idle_frames: 10,
    };

    fn lookup(cache: &mut FrameCache<usize, usize>, stamp: FrameStamp, key: usize) -> bool {
        cache.get(stamp, &key, NO_SOURCE, |_| true).is_some()
    }

    #[cfg(feature = "crossterm")]
    fn sixel_key(content_hash: u64, target: (u32, u32)) -> PreparedSixelKey {
        PreparedSixelKey {
            content_hash,
            width: 2,
            height: 2,
            colors: 256,
            target_width: target.0,
            target_height: target.1,
        }
    }

    #[cfg(feature = "crossterm")]
    #[test]
    fn sixel_preparation_shares_payload_and_keys_final_geometry() {
        let rgba = [255, 0, 0, 255].repeat(4);
        let stamp = frame(1);
        let (hash, pixels) = prepare_rgba(stamp, &rgba, 2, 2).unwrap();
        let (_, first) = prepare_sixel(stamp, sixel_key(hash, (8, 16)), &pixels).unwrap();
        let (_, second) = prepare_sixel(stamp, sixel_key(hash, (8, 16)), &pixels).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        let (_, resized) = prepare_sixel(stamp, sixel_key(hash, (16, 8)), &pixels).unwrap();
        assert_ne!(first, resized);
    }

    #[test]
    fn rgba_preparation_is_strict_and_reuses_cached_allocation() {
        let rgba = [255u8, 0, 0, 255, 0, 255, 0, 255];
        let stamp = frame(1);
        let (_, first) = prepare_rgba(stamp, &rgba, 2, 1).expect("valid rgba");
        let (_, second) = prepare_rgba(stamp, &rgba, 2, 1).expect("cached rgba");
        assert!(Arc::ptr_eq(&first, &second));
        assert!(prepare_rgba(stamp, &rgba[..7], 2, 1).is_none());
        assert!(prepare_rgba(stamp, &rgba, 0, 1).is_none());
    }

    #[test]
    fn halfblock_preparation_reuses_cached_allocation() {
        let pixels = vec![(Color::Red, Color::Blue); 4];
        let stamp = frame(1);
        let first = prepare_halfblock(stamp, &pixels, 2, 2).expect("valid halfblock image");
        let second = prepare_halfblock(stamp, &pixels, 2, 2).expect("cached halfblock image");
        assert!(Arc::ptr_eq(&first, &second));
        assert!(prepare_halfblock(stamp, &pixels[..3], 2, 2).is_none());
    }

    /// A static image must cost one comparison per frame, not a hash of every
    /// byte plus a comparison: the buffer is recognised by its address.
    #[test]
    fn unchanged_rgba_buffer_is_neither_rehashed_nor_copied() {
        let (width, height) = (64u32, 33u32);
        let bytes = (width * height * 4) as usize;
        let mut rgba: Vec<u8> = (0..bytes).map(|i| (i * 7 + 13) as u8).collect();

        probe::take(&probe::HASHED_BYTES);
        probe::take(&probe::COPIED_BYTES);
        let (first_hash, first) = prepare_rgba(frame(1), &rgba, width, height).unwrap();
        assert_eq!(probe::take(&probe::HASHED_BYTES), bytes);
        assert_eq!(probe::take(&probe::COPIED_BYTES), bytes);

        for tick in 2..6 {
            let (hash, again) = prepare_rgba(frame(tick), &rgba, width, height).unwrap();
            assert_eq!(hash, first_hash);
            assert!(Arc::ptr_eq(&first, &again));
        }
        assert_eq!(
            probe::take(&probe::HASHED_BYTES),
            0,
            "unchanged frames hash nothing"
        );
        assert_eq!(
            probe::take(&probe::COPIED_BYTES),
            0,
            "unchanged frames copy nothing"
        );

        // The same allocation with other pixels in it is a different image:
        // the address is a hint, never proof.
        let last = rgba.len() - 2;
        rgba[last] ^= 0xff;
        let (changed_hash, changed) = prepare_rgba(frame(6), &rgba, width, height).unwrap();
        assert_ne!(changed_hash, first_hash);
        assert_eq!(changed.as_slice(), rgba.as_slice());
        assert_eq!(probe::take(&probe::HASHED_BYTES), bytes);

        // And the edited buffer is recognised by address again afterwards.
        let _ = prepare_rgba(frame(7), &rgba, width, height).unwrap();
        assert_eq!(probe::take(&probe::HASHED_BYTES), 0);
    }

    #[test]
    fn unchanged_halfblock_pixels_are_neither_rehashed_nor_copied() {
        let pixels: Vec<(Color, Color)> = (0..96u8)
            .map(|i| (Color::Rgb(i, 3, 5), Color::Rgb(7, i, 11)))
            .collect();
        probe::take(&probe::HASHED_BYTES);
        probe::take(&probe::COPIED_BYTES);
        let first = prepare_halfblock(frame(1), &pixels, 12, 8).unwrap();
        assert!(probe::take(&probe::HASHED_BYTES) > 0);
        assert!(probe::take(&probe::COPIED_BYTES) > 0);
        let second = prepare_halfblock(frame(2), &pixels, 12, 8).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(probe::take(&probe::HASHED_BYTES), 0);
        assert_eq!(probe::take(&probe::COPIED_BYTES), 0);
    }

    /// The widget looks the pixels up once; the encoder path must not hash
    /// or compare them a second time.
    #[cfg(feature = "crossterm")]
    #[test]
    fn unchanged_sixel_frame_hashes_nothing_and_encodes_nothing() {
        let (width, height) = (24u32, 18u32);
        let bytes = (width * height * 4) as usize;
        let rgba: Vec<u8> = (0..bytes).map(|i| (i * 5 + 3) as u8 | 0x80).collect();
        let render = |tick: u64| {
            let stamp = frame(tick);
            let (hash, pixels) = prepare_rgba(stamp, &rgba, width, height).unwrap();
            let mut key = sixel_key(hash, (48, 36));
            key.width = width;
            key.height = height;
            prepare_sixel(stamp, key, &pixels).unwrap().1
        };

        probe::take(&probe::HASHED_BYTES);
        probe::take(&probe::ENCODES);
        let first = render(1);
        assert_eq!(
            probe::take(&probe::HASHED_BYTES),
            bytes,
            "hashed once, not twice"
        );
        assert_eq!(probe::take(&probe::ENCODES), 1);

        let second = render(2);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(probe::take(&probe::HASHED_BYTES), 0);
        assert_eq!(probe::take(&probe::ENCODES), 0);
    }

    #[cfg(feature = "crossterm")]
    #[test]
    fn unchanged_iterm_file_is_neither_rehashed_nor_reencoded() {
        let mut png = vec![0u8; 4096];
        png[..8].copy_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        png[12..16].copy_from_slice(b"IHDR");
        png[16..20].copy_from_slice(&320u32.to_be_bytes());
        png[20..24].copy_from_slice(&200u32.to_be_bytes());
        png[100..]
            .iter_mut()
            .enumerate()
            .for_each(|(i, b)| *b = (i * 31) as u8);

        probe::take(&probe::HASHED_BYTES);
        probe::take(&probe::ENCODES);
        let (first_hash, first) = prepare_iterm(frame(1), &png, 20, 4, false).unwrap();
        assert_eq!(probe::take(&probe::HASHED_BYTES), png.len());
        assert_eq!(probe::take(&probe::ENCODES), 1);

        let (second_hash, second) = prepare_iterm(frame(2), &png, 20, 4, false).unwrap();
        assert_eq!(first_hash, second_hash);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(probe::take(&probe::HASHED_BYTES), 0);
        assert_eq!(probe::take(&probe::ENCODES), 0);

        // Same bytes, other cell box: a different payload.
        let (_, resized) = prepare_iterm(frame(2), &png, 10, 2, false).unwrap();
        assert_ne!(first, resized);

        // File bytes replaced in place.
        png[200] ^= 0xff;
        let (changed_hash, _) = prepare_iterm(frame(3), &png, 20, 4, false).unwrap();
        assert_ne!(changed_hash, first_hash);
        assert_eq!(probe::take(&probe::ENCODES), 2);
    }

    #[test]
    fn encoded_image_dimensions_reads_png_gif_and_jpeg_headers() {
        let mut png = vec![0u8; 24];
        png[..8].copy_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        png[12..16].copy_from_slice(b"IHDR");
        png[16..20].copy_from_slice(&320u32.to_be_bytes());
        png[20..24].copy_from_slice(&200u32.to_be_bytes());
        assert_eq!(encoded_image_dimensions(&png), Some((320, 200)));

        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&64u16.to_le_bytes());
        gif.extend_from_slice(&32u16.to_le_bytes());
        assert_eq!(encoded_image_dimensions(&gif), Some((64, 32)));

        let jpeg = [
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x30, 0x00, 0x40, 0x03, 0x01, 0x11,
            0x00, 0x02, 0x11, 0x00, 0x03, 0x11, 0x00,
        ];
        assert_eq!(encoded_image_dimensions(&jpeg), Some((64, 48)));
        assert_eq!(encoded_image_dimensions(b"not an image"), None);
    }

    #[test]
    fn image_fit_rows_uses_source_aspect_ratio() {
        assert_eq!(image_fit_rows(400, 200, 20, 8, 16), 5);
        assert_eq!(image_fit_rows(200, 400, 20, 8, 16), 20);
    }

    #[test]
    fn frame_cache_evicts_least_recently_used_entries_of_earlier_frames() {
        // No idle sweep here: only the entry budget may evict.
        let mut cache = FrameCache::new(CacheLimits {
            idle_frames: u64::MAX,
            ..SMALL
        });
        for key in 0..SMALL.entries + 2 {
            // One entry per frame: nothing is pinned by the inserting frame.
            assert!(cache.insert(frame(key as u64), key, key, 1, NO_SOURCE));
        }
        assert_eq!(cache.len(), SMALL.entries);
        let now = frame(100);
        assert!(!lookup(&mut cache, now, 0));
        assert!(!lookup(&mut cache, now, 1));
        assert!(lookup(&mut cache, now, SMALL.entries + 1));
    }

    /// A frame that needs more entries than the capacity must not evict its
    /// own entries on insert, or no later frame would ever find one.
    #[test]
    fn frame_cache_keeps_every_entry_the_current_frame_uses() {
        let mut cache = FrameCache::new(SMALL);
        let thumbnails = SMALL.entries + 1;
        for key in 0..thumbnails {
            assert!(cache.insert(frame(1), key, key, 1, NO_SOURCE));
        }
        assert_eq!(cache.len(), thumbnails, "nothing of frame 1 was evicted");

        for tick in 2..5 {
            for key in 0..thumbnails {
                assert!(
                    lookup(&mut cache, frame(tick), key),
                    "frame {tick} key {key}"
                );
            }
        }

        // A later frame showing something else shrinks back to the budget,
        // dropping the least recently used leftovers first.
        assert!(cache.insert(frame(5), 1_000, 0, 1, NO_SOURCE));
        assert_eq!(cache.len(), SMALL.entries);
        assert!(lookup(&mut cache, frame(5), 1_000));
        assert!(!lookup(&mut cache, frame(5), 0));
        assert!(lookup(&mut cache, frame(5), thumbnails - 1));
    }

    #[test]
    fn frame_cache_weight_budget_is_soft_for_the_current_frame_and_hard_at_the_ceiling() {
        let mut cache = FrameCache::new(SMALL);
        // Heavier than the whole soft budget: refusing it would mean
        // preparing it again on every frame.
        assert!(cache.insert(frame(1), 1, 1, SMALL.weight + 500, NO_SOURCE));
        assert!(lookup(&mut cache, frame(2), 1));

        // Same frame, more weight: allowed up to the hard ceiling only.
        assert!(cache.insert(frame(2), 2, 2, 2_000, NO_SOURCE));
        assert!(!cache.insert(frame(2), 3, 3, 2_000, NO_SOURCE));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.weight(), SMALL.weight + 2_500);

        // Next frame: the oversized leftovers go as soon as room is needed.
        assert!(cache.insert(frame(3), 4, 4, 10, NO_SOURCE));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.weight(), 10);
    }

    #[test]
    fn frame_cache_drops_entries_idle_for_too_many_frames() {
        let mut cache = FrameCache::new(SMALL);
        assert!(cache.insert(frame(1), 1, 1, 100, NO_SOURCE));
        assert!(cache.insert(frame(1), 2, 2, 100, NO_SOURCE));
        // Key 2 keeps being drawn, key 1 does not.
        for tick in 2..=(1 + SMALL.idle_frames) {
            assert!(lookup(&mut cache, frame(tick), 2));
        }
        assert_eq!(cache.len(), 2, "still within the idle allowance");
        assert!(lookup(&mut cache, frame(2 + SMALL.idle_frames), 2));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.weight(), 100);
        assert!(!lookup(&mut cache, frame(2 + SMALL.idle_frames), 1));
    }

    #[test]
    fn frame_cache_clear_releases_everything() {
        let mut cache = FrameCache::new(SMALL);
        for key in 0..8 {
            assert!(cache.insert(frame(1), key, key, 10, NO_SOURCE));
        }
        cache.clear();
        assert_eq!((cache.len(), cache.weight()), (0, 0));
        assert!(!lookup(&mut cache, frame(1), 3));
        assert!(cache.insert(frame(1), 3, 3, 10, NO_SOURCE));
    }

    #[test]
    fn frame_cache_source_hint_is_dropped_when_the_buffer_changed() {
        let mut cache = FrameCache::new(SMALL);
        assert!(cache.insert(frame(1), 1usize, 10usize, 1, 0xbeef));
        // Same address, other content: no hit, and the hint is forgotten.
        assert!(
            cache
                .get_by_source(frame(2), 0xbeef, |_, _| false)
                .is_none()
        );
        let mut asked = false;
        assert!(
            cache
                .get_by_source(frame(2), 0xbeef, |_, _| {
                    asked = true;
                    true
                })
                .is_none()
        );
        assert!(!asked, "a dropped hint is not consulted again");
        // A lookup by key restores it.
        assert!(cache.get(frame(2), &1, 0xbeef, |_| true).is_some());
        assert!(cache.get_by_source(frame(3), 0xbeef, |_, _| true).is_some());
    }

    #[test]
    fn frame_cache_take_best_skips_entries_of_the_current_frame() {
        let mut cache = FrameCache::new(SMALL);
        assert!(cache.insert(frame(1), 1usize, 10usize, 5, NO_SOURCE));
        assert!(cache.insert(frame(1), 2, 20, 5, NO_SOURCE));
        assert!(cache.insert(frame(2), 3, 30, 5, NO_SOURCE));
        // Entry 3 scores highest but belongs to the frame being built.
        let taken = cache.take_best(frame(2), |_, value| Some(*value));
        assert_eq!(taken, Some((2, 20)));
        assert_eq!((cache.len(), cache.weight()), (2, 10));
        assert!(cache.take_best(frame(2), |_, _| None).is_none());
    }
}
