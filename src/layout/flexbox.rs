//! Flexbox layout: main-axis sizing with grow / shrink / basis, gaps, wrap,
//! justify and align for rows and columns.

use super::*;

/// Inline capacity for per-call layout scratch buffers.
///
/// Most flex containers have a small number of children. When the child count
/// is `<= INLINE_CAP`, the scratch values live in the stack-allocated array
/// and no heap allocation occurs. Larger containers fall back to a `Vec` on
/// the overflow path, which keeps worst-case behavior identical to the old
/// `Vec::with_capacity(n)` path.
const INLINE_CAP: usize = 16;

#[inline]
fn clamp_i128_to_u32(value: i128) -> u32 {
    value.clamp(0, i128::from(u32::MAX)) as u32
}

/// Small-vec–style `u32` scratch used by `layout_row` / `layout_column`.
///
/// Each call to these functions creates four of these on the stack (min sizes
/// and allocated sizes for the main axis — plus an extra pair when a column
/// is scrollable). When a container has `<= INLINE_CAP` children the entire
/// scratch lives on the stack; otherwise the overflow spills to a heap `Vec`
/// borrowed from a per-thread pool and returned on drop (#488), so a wide
/// container (a dashboard column with 20+ rows) allocates nothing per frame
/// in steady state.
///
/// Because every buffer is created inside a single function body and read
/// within that same body (before any recursive `compute` call for child nodes
/// happens on a *child*, not a peer), recursion does not reuse scratch
/// storage — each recursion frame has its own independent `U32Stack` values.
pub(super) struct U32Stack {
    inline: [u32; INLINE_CAP],
    len: usize,
    overflow: Option<Vec<u32>>,
}

/// Most overflow vectors kept in the per-thread pool.
const SCRATCH_POOL_MAX: usize = 32;

/// Overflow vectors above this capacity are freed instead of pooled, so one
/// huge container does not pin its scratch for the rest of the session.
const SCRATCH_RETAIN_MAX_CAPACITY: usize = 1 << 16;

thread_local! {
    static SCRATCH_POOL: std::cell::RefCell<Vec<Vec<u32>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// An empty overflow vector with room for `n` values, pooled when possible.
fn take_scratch(n: usize) -> Vec<u32> {
    let pooled = SCRATCH_POOL
        .try_with(|pool| pool.try_borrow_mut().ok().and_then(|mut pool| pool.pop()))
        .ok()
        .flatten();
    match pooled {
        Some(mut scratch) => {
            scratch.clear();
            scratch.reserve(n);
            scratch
        }
        None => Vec::with_capacity(n),
    }
}

impl Drop for U32Stack {
    fn drop(&mut self) {
        let Some(scratch) = self.overflow.take() else {
            return;
        };
        if scratch.capacity() > SCRATCH_RETAIN_MAX_CAPACITY {
            return;
        }
        // During thread teardown the pool may already be gone; dropping the
        // vector is the correct fallback.
        let _ = SCRATCH_POOL.try_with(|pool| {
            if let Ok(mut pool) = pool.try_borrow_mut()
                && pool.len() < SCRATCH_POOL_MAX
            {
                pool.push(scratch);
            }
        });
    }
}

impl U32Stack {
    #[inline]
    fn with_capacity(n: usize) -> Self {
        Self {
            inline: [0; INLINE_CAP],
            len: 0,
            overflow: if n > INLINE_CAP {
                Some(take_scratch(n))
            } else {
                None
            },
        }
    }

    #[inline]
    fn push(&mut self, v: u32) {
        match &mut self.overflow {
            Some(over) => over.push(v),
            None => {
                if self.len < INLINE_CAP {
                    self.inline[self.len] = v;
                    self.len += 1;
                } else {
                    // Promotion: spill inline values + this one into a Vec.
                    let mut heap = take_scratch(self.len + 1);
                    heap.extend_from_slice(&self.inline[..self.len]);
                    heap.push(v);
                    self.overflow = Some(heap);
                }
            }
        }
    }

    #[inline]
    fn get(&self, i: usize) -> u32 {
        match &self.overflow {
            Some(over) => over[i],
            None => self.inline[i],
        }
    }

    #[inline]
    pub(super) fn iter(&self) -> U32StackIter<'_> {
        U32StackIter {
            stack: self,
            idx: 0,
            len: match &self.overflow {
                Some(over) => over.len(),
                None => self.len,
            },
        }
    }
}

pub(super) struct U32StackIter<'a> {
    stack: &'a U32Stack,
    idx: usize,
    len: usize,
}

impl Iterator for U32StackIter<'_> {
    type Item = u32;
    #[inline]
    fn next(&mut self) -> Option<u32> {
        if self.idx >= self.len {
            return None;
        }
        let v = self.stack.get(self.idx);
        self.idx += 1;
        Some(v)
    }
}

/// Resolve `Pct` and `Ratio` width/height variants against a parent area
/// into concrete `Fixed` widths/heights.
///
/// Single match per axis. [`WidthSpec::Auto`] / [`WidthSpec::Fixed`] /
/// [`WidthSpec::MinMax`] pass through unchanged. A `Ratio` with `den == 0`
/// is treated as no constraint (`Auto`).
#[inline]
pub(crate) fn resolve_axis_specs(c: &mut Constraints, area: Rect) {
    match c.width {
        WidthSpec::Pct(pct) => {
            let resolved = (area.width as u64 * pct.min(100) as u64 / 100) as u32;
            c.width = WidthSpec::Fixed(resolved);
        }
        WidthSpec::Ratio(num, den) => {
            let resolved = if den == 0 {
                area.width
            } else {
                (area.width as u64 * num as u64 / den as u64) as u32
            };
            c.width = WidthSpec::Fixed(resolved);
        }
        WidthSpec::Auto | WidthSpec::Fixed(_) | WidthSpec::MinMax { .. } => {}
    }
    match c.height {
        HeightSpec::Pct(pct) => {
            let resolved = (area.height as u64 * pct.min(100) as u64 / 100) as u32;
            c.height = HeightSpec::Fixed(resolved);
        }
        HeightSpec::Ratio(num, den) => {
            let resolved = if den == 0 {
                area.height
            } else {
                (area.height as u64 * num as u64 / den as u64) as u32
            };
            c.height = HeightSpec::Fixed(resolved);
        }
        HeightSpec::Auto | HeightSpec::Fixed(_) | HeightSpec::MinMax { .. } => {}
    }
}

pub(crate) fn compute(node: &mut LayoutNode, area: Rect) {
    compute_inner(node, area, 0);
}

fn translate_subtree(node: &mut LayoutNode, dx: u32, dy: u32) {
    node.pos.0 = node.pos.0.saturating_add(dx);
    node.pos.1 = node.pos.1.saturating_add(dy);
    for child in &mut node.children {
        translate_subtree(child, dx, dy);
    }
    for overlay in &mut node.overlays {
        translate_subtree(&mut overlay.node, dx, dy);
    }
}

fn compute_inner(node: &mut LayoutNode, area: Rect, depth: usize) {
    // Hard upper bound — see `tree::MAX_LAYOUT_DEPTH`. `build_children`
    // already enforces this at construction; this guard catches synthetic
    // trees built directly in tests or via future programmatic paths so we
    // panic with a diagnostic instead of overflowing the stack.
    if depth > super::tree::MAX_LAYOUT_DEPTH {
        panic!(
            "layout tree depth exceeds {}: check for recursive container nesting",
            super::tree::MAX_LAYOUT_DEPTH
        );
    }
    compute_body(node, area, depth);
}

fn compute_body(node: &mut LayoutNode, area: Rect, depth: usize) {
    resolve_axis_specs(&mut node.constraints, area);

    let (min_w, max_w) = (
        node.constraints.min_width().unwrap_or(0),
        node.constraints.max_width().unwrap_or(u32::MAX),
    );
    let (min_h, max_h) = (
        node.constraints.min_height().unwrap_or(0),
        node.constraints.max_height().unwrap_or(u32::MAX),
    );
    node.pos = (area.x, area.y);
    node.size = (
        clamp_constrained(area.width, min_w, max_w),
        clamp_constrained(area.height, min_h, max_h),
    );

    if matches!(node.kind, NodeKind::Text) && node.wrap {
        let lines = node.ensure_wrapped_for_width(node.size.0);
        node.size.1 = clamp_constrained(lines, min_h, max_h);
    } else if let Some(td) = node.text_data.as_deref_mut() {
        // Only text nodes carry the wrap cache. Non-text variants have
        // `text_data = None` and have nothing to invalidate here.
        td.cached_wrap_width = None;
        td.cached_wrapped = None;
        td.cached_wrapped_segments = None;
    }

    match node.kind {
        NodeKind::Text | NodeKind::Spacer | NodeKind::RawDraw(_) => {}
        NodeKind::Container(Direction::Row) => {
            let viewport_area = inner_area(
                node,
                Rect::new(node.pos.0, node.pos.1, node.size.0, node.size.1),
            );
            if node.is_scrollable {
                // Extracted to keep `compute_body`'s stack frame small: the
                // grow save-buffer lives in the callee, not in
                // every recursion frame (matters for deep non-scrollable trees,
                // see `tree::MAX_LAYOUT_DEPTH`).
                layout_scrollable_row(node, viewport_area, depth);
            } else {
                layout_row(node, viewport_area, depth);
                node.content_width = 0;
            }
            node.content_height = 0;
        }
        NodeKind::Container(Direction::Column) => {
            let viewport_area = inner_area(
                node,
                Rect::new(node.pos.0, node.pos.1, node.size.0, node.size.1),
            );
            if node.is_scrollable {
                // Extracted (see `layout_scrollable_row`): the per-child grow
                // save-buffer stays out of `compute_body`'s recursion frame.
                layout_scrollable_column(node, viewport_area, depth);
            } else {
                layout_column(node, viewport_area, depth);
                node.content_height = 0;
            }
            // A scrollable column scrolls vertically only — its x-axis content
            // width stays 0 so `ScrollState` never reports horizontal overflow
            // for it (#247).
            node.content_width = 0;
        }
    }

    for overlay in &mut node.overlays {
        // Issue #200 / #201: When the user's overlay content uses `.grow(>=1)`
        // (or sets explicit `.w(area_w).h(area_h)` via constraints producing a
        // child whose min size already equals the area), the wrapper must
        // take the full area so flexbox `justify` / `align` inside the inner
        // container has space to push against. A wrapper shrunk to content
        // min-size and centered would break both of these:
        //   - `overlay(|ui| ui.container().grow(1).align(End).justify(End)…)`
        //     would never reach the bottom-right (no slack to push into).
        //   - `overlay(|ui| ui.container().grow(1).draw(…))` would render
        //     nothing (raw_draw with no constraints has min-size 0×0, so the
        //     wrapper would be 0×0 and the empty-rect callback skipped).
        //
        // Heuristic: if any direct child requests grow, fill the full area.
        // Otherwise preserve the historic shrink-and-center behavior so plain
        // `overlay(|ui| ui.bordered(...).p(1).col(...))` still floats in the
        // middle.
        let any_grow = overlay.node.children.iter().any(|c| c.grow > 0);
        let (x, y, width, height) = if any_grow {
            (area.x, area.y, area.width, area.height)
        } else {
            let width = overlay.node.min_width().min(area.width);
            let height = overlay.node.min_height_for_width(width).min(area.height);
            let x = area.x.saturating_add(area.width.saturating_sub(width) / 2);
            let y = area
                .y
                .saturating_add(area.height.saturating_sub(height) / 2);
            (x, y, width, height)
        };
        compute_inner(&mut overlay.node, Rect::new(x, y, width, height), depth + 1);
    }
}

/// Lay out a scrollable `Direction::Column` into `viewport_area`.
///
/// Extracted from `compute_body` so its grow-save [`U32Stack`] does not
/// inflate the recursion frame for deep non-scrollable trees. The
/// body is byte-identical to the pre-extraction inline branch: zero children's
/// `grow`, measure the natural content height, lay out into an over-tall
/// virtual area on overflow (else restore `grow` and lay out into the
/// viewport), then record `content_height`.
#[inline(never)]
fn layout_scrollable_column(node: &mut LayoutNode, viewport_area: Rect, depth: usize) {
    // Inline-first scratch for saving `grow` values per child. Most scrollable
    // containers have few children; wide ones borrow a pooled overflow Vec.
    let mut saved_grow = U32Stack::with_capacity(node.children.len());
    for c in &node.children {
        saved_grow.push(u32::from(c.grow));
    }
    for child in &mut node.children {
        child.grow = 0;
    }
    let total_gaps: i64 = if node.children.is_empty() {
        0
    } else {
        (node.children.len() as i64 - 1) * node.gap as i64
    };
    let children_height = node.children.iter_mut().fold(0u64, |total, child| {
        let width = child.column_outer_width(viewport_area.width, node.align);
        total.saturating_add(u64::from(child.min_height_for_width(width)))
    });
    // `total_gaps` may be negative for overlap (#222); clamp at 0.
    let natural_height = clamp_i128_to_u32(i128::from(children_height) + i128::from(total_gaps));

    if natural_height > viewport_area.height {
        let virtual_area = Rect::new(
            viewport_area.x,
            viewport_area.y,
            viewport_area.width,
            natural_height,
        );
        layout_column(node, virtual_area, depth);
    } else {
        for (child, grow) in node.children.iter_mut().zip(saved_grow.iter()) {
            child.grow = u16::try_from(grow).unwrap_or(u16::MAX);
        }
        layout_column(node, viewport_area, depth);
    }
    node.content_height = scroll_content_height(node, viewport_area.y);
}

/// Lay out a scrollable `Direction::Row` into `viewport_area` — the x-axis
/// mirror of [`layout_scrollable_column`] (#247).
///
/// Zeroes children's `grow` (so they keep their natural width rather than
/// fighting the overflow measurement), sums child `min_width` + gaps into the
/// natural content width, lays out into an over-wide virtual area when it
/// overflows the viewport (else restores `grow` and lays out into the
/// viewport), then records `content_width`. Extracted for the same stack-frame
/// reason as the column path.
#[inline(never)]
fn layout_scrollable_row(node: &mut LayoutNode, viewport_area: Rect, depth: usize) {
    let mut saved_grow = U32Stack::with_capacity(node.children.len());
    for c in &node.children {
        saved_grow.push(u32::from(c.grow));
    }
    for child in &mut node.children {
        child.grow = 0;
    }
    let total_gaps: i64 = if node.children.is_empty() {
        0
    } else {
        (node.children.len() as i64 - 1) * node.gap as i64
    };
    let children_width = node.children.iter().fold(0u64, |total, child| {
        total.saturating_add(u64::from(child.min_width()))
    });
    // `total_gaps` may be negative for overlap (#222); clamp at 0.
    let natural_width = clamp_i128_to_u32(i128::from(children_width) + i128::from(total_gaps));

    if natural_width > viewport_area.width {
        let virtual_area = Rect::new(
            viewport_area.x,
            viewport_area.y,
            natural_width,
            viewport_area.height,
        );
        layout_row(node, virtual_area, depth);
    } else {
        for (child, grow) in node.children.iter_mut().zip(saved_grow.iter()) {
            child.grow = u16::try_from(grow).unwrap_or(u16::MAX);
        }
        layout_row(node, viewport_area, depth);
    }
    node.content_width = scroll_content_width(node, viewport_area.x);
}

fn scroll_content_height(node: &LayoutNode, inner_y: u32) -> u32 {
    let Some(max_bottom) = node
        .children
        .iter()
        .map(|child| {
            child
                .pos
                .1
                .saturating_add(child.size.1)
                .saturating_add(child.margin.bottom)
        })
        .max()
    else {
        return 0;
    };

    max_bottom.saturating_sub(inner_y)
}

/// X-axis mirror of [`scroll_content_height`] (#247).
///
/// Returns the rightmost child edge (position + width + right margin) relative
/// to the scrollable row's inner-x origin, i.e. the total content width the
/// viewport scrolls across. `0` when the row has no children.
fn scroll_content_width(node: &LayoutNode, inner_x: u32) -> u32 {
    let Some(max_right) = node
        .children
        .iter()
        .map(|child| {
            child
                .pos
                .0
                .saturating_add(child.size.0)
                .saturating_add(child.margin.right)
        })
        .max()
    else {
        return 0;
    };

    max_right.saturating_sub(inner_x)
}

/// Compute the leading offset and inter-child gap for a flex line.
///
/// `gap` is signed (#222): a negative value overlaps adjacent children.
/// The returned start offset is unsigned (clamped at 0); the returned
/// inter-child gap stays signed so the caller advances positions with
/// `saturating_add_signed`.
fn justify_offsets(justify: Justify, remaining: u32, n: u32, gap: i32) -> (u32, i32) {
    if n <= 1 {
        let start = match justify {
            Justify::Center => remaining / 2,
            Justify::End => remaining,
            _ => 0,
        };
        return (start, gap);
    }

    // For Center/End, `(n - 1) * gap` may be negative when children overlap;
    // clamp the consumed gap span at 0 so the unsigned `remaining` math holds.
    let total_gap_span = clamp_i128_to_u32(i128::from(n - 1) * i128::from(gap));
    match justify {
        Justify::Start => (0, gap),
        Justify::Center => (remaining.saturating_sub(total_gap_span) / 2, gap),
        Justify::End => (remaining.saturating_sub(total_gap_span), gap),
        Justify::SpaceBetween => (0, (remaining / (n - 1)) as i32),
        Justify::SpaceAround => {
            let slot = remaining / n;
            (slot / 2, slot as i32)
        }
        Justify::SpaceEvenly => {
            let slot = remaining / n.saturating_add(1);
            (slot, slot as i32)
        }
    }
}

pub(super) fn inner_area(node: &LayoutNode, area: Rect) -> Rect {
    let x = area
        .x
        .saturating_add(node.border_left_inset())
        .saturating_add(node.padding.left);
    let y = area
        .y
        .saturating_add(node.border_top_inset())
        .saturating_add(node.padding.top);
    let width = area
        .width
        .saturating_sub(
            node.border_left_inset()
                .saturating_add(node.border_right_inset()),
        )
        .saturating_sub(node.padding.left.saturating_add(node.padding.right));
    let height = area
        .height
        .saturating_sub(
            node.border_top_inset()
                .saturating_add(node.border_bottom_inset()),
        )
        .saturating_sub(node.padding.top.saturating_add(node.padding.bottom));

    Rect::new(x, y, width, height)
}

fn layout_row(node: &mut LayoutNode, area: Rect, depth: usize) {
    if node.children.is_empty() {
        return;
    }

    // Opt-in flex-wrap (#258): a row whose children overflow `area.width`
    // flows the overflow onto subsequent lines. Default-off rows take the
    // single-line path below, byte-identical to pre-#258 behavior.
    if node.wrap_children {
        layout_row_wrapped(node, area, depth);
    } else {
        layout_row_line(
            &mut node.children,
            area,
            node.gap,
            node.justify,
            node.align,
            depth,
        );
    }
}

/// Lay out one horizontal line of children within `area`.
///
/// This is the single-line row body extracted from `layout_row` (#258) so
/// both the non-wrapping path and each line of the wrapping path share the
/// same basis → grow → shrink → justify → align math. `flex_basis` (#258)
/// feeds the resolution as the per-child base size in place of `min_width`
/// when set; `shrink` (#161) and the signed `gap` (#222) are preserved.
fn layout_row_line(
    children: &mut [LayoutNode],
    area: Rect,
    gap: i32,
    justify: Justify,
    align: Align,
    depth: usize,
) {
    if children.is_empty() {
        return;
    }

    for child in children.iter_mut() {
        let previous = child.constraints;
        resolve_axis_specs(&mut child.constraints, area);
        // Resolving `Pct`/`Ratio` -> `Fixed` is the only mid-frame mutation
        // that can change a child's intrinsic min sizes, so drop any value
        // memoized during an ancestor's measurement pass (which saw the
        // pre-resolution constraint). Keep unchanged memos so recursive
        // width-aware measurement stays linear for a settled subtree width.
        if child.constraints != previous {
            child.invalidate_size_cache();
        }
    }

    let n = u32::try_from(children.len()).unwrap_or(u32::MAX);
    let child_widths = row_widths(children, area.width, gap);
    let total_children_width = child_widths.iter().fold(0u32, u32::saturating_add);
    let remaining = area.width.saturating_sub(total_children_width);
    let (start_offset, inter_gap) = justify_offsets(justify, remaining, n, gap);

    let mut x = area.x.saturating_add(start_offset);
    for (i, child) in children.iter_mut().enumerate() {
        let w = child_widths.get(i);
        let child_cross_align = child.align_self.unwrap_or(align);
        let child_outer_h = match child_cross_align {
            Align::Start => area.height,
            _ => child.min_height_for_width(w).min(area.height),
        };
        let child_x = x.saturating_add(child.margin.left);
        let child_y = area.y.saturating_add(child.margin.top);
        let child_w = w.saturating_sub(child.margin_horizontal());
        let child_h = child_outer_h.saturating_sub(child.margin_vertical());
        compute_inner(
            child,
            Rect::new(child_x, child_y, child_w, child_h),
            depth + 1,
        );
        let child_total_h = child.size.1.saturating_add(child.margin_vertical());
        let y_offset = match child_cross_align {
            Align::Start => 0,
            Align::Center => area.height.saturating_sub(child_total_h) / 2,
            Align::End => area.height.saturating_sub(child_total_h),
        };
        if y_offset > 0 {
            translate_subtree(child, 0, y_offset);
        }
        let effective_w = child.size.0.saturating_add(child.margin_horizontal());
        x = x
            .saturating_add(effective_w)
            .saturating_add_signed(inter_gap);
    }
}

/// Share main-axis allocation between intrinsic measurement and final layout.
pub(super) fn row_widths(children: &[LayoutNode], width: u32, gap: i32) -> U32Stack {
    let n = u32::try_from(children.len()).unwrap_or(u32::MAX);
    // Signed gap (#222): `total_gaps` may be negative when children overlap,
    // which gives them *more* available space. `i64` intermediate avoids any
    // overflow before clamping the result back into the `u32` width budget.
    let total_gaps = i64::from(n.saturating_sub(1)) * i64::from(gap);
    let available = clamp_i128_to_u32(i128::from(width) - i128::from(total_gaps));
    let child_count = children.len();
    // Base main-axis size feeding the resolution: `flex_basis` when set
    // (#258), else the child's intrinsic `min_width` (historic behavior).
    let mut base_widths = U32Stack::with_capacity(child_count);
    for child in children.iter() {
        base_widths.push(
            child
                .flex_basis()
                .unwrap_or_else(|| child.min_width_for_parent(width)),
        );
    }

    let mut total_grow: u32 = 0;
    let mut fixed_width: u32 = 0;
    // Sum of grow children's *explicit* flex-basis (#258). Grow children with
    // no explicit basis reserve nothing and keep the historic pure-share
    // behavior (they do not floor at their min_width). Children with an
    // explicit basis reserve it as a floor: `grow` then distributes the space
    // *above* the summed bases, matching CSS `flex: <grow> 0 <basis>`.
    let mut grow_basis_total: u32 = 0;
    for (child, base_width) in children.iter().zip(base_widths.iter()) {
        if child.grow > 0 {
            total_grow = total_grow.saturating_add(u32::from(child.grow));
            grow_basis_total = grow_basis_total.saturating_add(child.flex_basis().unwrap_or(0));
        } else {
            fixed_width = fixed_width.saturating_add(base_width);
        }
    }

    // Opt-in proportional flex-shrink (#161). When the row's fixed children
    // overflow the available width, scale shrink-flagged children by
    // `available / fixed_width` so the row no longer overflows. Children
    // without `.shrink()` keep the historic overflow-by-design behavior.
    //
    // Only `grow == 0` children participate (grow children consume
    // leftover, not fixed). The scale factor follows the spec in #161:
    // `min(available, shrink_total) / fixed_width`. With #258 the shrink base
    // is the flex-basis (else min_width), so shrink scales from `basis`.
    let shrink_scale: Option<f64> = if fixed_width > available && available > 0 {
        let shrink_total: u32 = children
            .iter()
            .zip(base_widths.iter())
            .filter(|(c, _)| c.shrink && c.grow == 0)
            .map(|(_, bw)| bw)
            .fold(0u32, u32::saturating_add);
        if shrink_total > 0 {
            let numerator = (available as f64).min(shrink_total as f64);
            Some(numerator / fixed_width as f64)
        } else {
            None
        }
    } else {
        None
    };

    // Free space distributed by `grow` is what remains after both the fixed
    // children's bases *and* the grow children's explicit bases are reserved.
    let mut flex_space = available
        .saturating_sub(fixed_width)
        .saturating_sub(grow_basis_total);
    let mut remaining_grow = total_grow;

    let mut child_widths = U32Stack::with_capacity(child_count);
    for (i, child) in children.iter().enumerate() {
        let w = if child.grow > 0 && total_grow > 0 {
            let share = u32::try_from(
                (u64::from(flex_space) * u64::from(child.grow)) / u64::from(remaining_grow),
            )
            .unwrap_or(u32::MAX);
            flex_space = flex_space.saturating_sub(share);
            remaining_grow = remaining_grow.saturating_sub(child.grow as u32);
            // Grow children grow *from* their explicit basis (#258); with no
            // explicit basis this adds 0, preserving the historic pure-share.
            child.flex_basis().unwrap_or(0).saturating_add(share)
        } else {
            let raw = base_widths.get(i).min(available);
            match shrink_scale {
                Some(scale) if child.shrink => ((raw as f64) * scale).floor() as u32,
                _ => raw,
            }
        };
        child_widths.push(w);
    }

    child_widths
}

pub(super) fn row_line_height(children: &mut [LayoutNode], width: u32, gap: i32) -> u32 {
    let widths = row_widths(children, width, gap);
    children
        .iter_mut()
        .zip(widths.iter())
        .map(|(child, width)| child.min_height_for_width(width))
        .max()
        .unwrap_or(0)
}

pub(super) fn row_ranges(children: &[LayoutNode], width: u32, gap: i32) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut used = 0i64;
    for (i, child) in children.iter().enumerate() {
        let base = i64::from(
            child
                .flex_basis()
                .unwrap_or_else(|| child.min_width_for_parent(width)),
        );
        if i > start && used + i64::from(gap) + base > i64::from(width) {
            lines.push((start, i));
            start = i;
            used = base;
        } else if i > start {
            used += i64::from(gap) + base;
        } else {
            used = base;
        }
    }
    if start < children.len() {
        lines.push((start, children.len()));
    }
    lines
}

/// Lay out a wrapping row (#258): partition children into lines that each
/// fit `area.width`, then lay out each line with [`layout_row_line`] while
/// advancing a cross-axis cursor.
///
/// Partitioning is greedy on the main-axis base size (`flex_basis` else
/// `min_width`) plus the within-line `gap`. A child wider than `area.width`
/// occupies its own line (clipped, as a single-line row would clip). Lines
/// stack top-to-bottom; the between-line gap is `cross_gap` (resolves to
/// `row_gap` else `gap` at builder time). Each line's height is the tallest
/// child in that line; lines are laid out against a one-line-tall band so
/// per-line grow children fill the line height, not the whole row.
fn layout_row_wrapped(node: &mut LayoutNode, area: Rect, depth: usize) {
    let gap = node.gap;
    let cross_gap = node.cross_gap;
    let justify = node.justify;
    let align = node.align;

    // Partition by base width, then measure each line at its allocated widths.
    let lines = row_ranges(&node.children, area.width, gap);

    // Lay out each line in its own one-line-tall band, advancing `y` by the
    // line's height plus the cross-axis gap. The cross-axis gap is signed
    // (#222 overlap semantics carry over); a saturating signed advance keeps
    // an overlap from wrapping `u32`.
    let mut y = area.y;
    for (start, end) in lines {
        let line_height = row_line_height(&mut node.children[start..end], area.width, gap);
        let line_area = Rect::new(area.x, y, area.width, line_height);
        layout_row_line(
            &mut node.children[start..end],
            line_area,
            gap,
            justify,
            align,
            depth,
        );
        y = y
            .saturating_add(line_height)
            .saturating_add_signed(cross_gap);
    }
}

fn layout_column(node: &mut LayoutNode, area: Rect, depth: usize) {
    if node.children.is_empty() {
        return;
    }

    for child in &mut node.children {
        let previous = child.constraints;
        resolve_axis_specs(&mut child.constraints, area);
        // See `layout_row_line`: discard any intrinsic-size memo cached before
        // this child's `Pct`/`Ratio` constraints were resolved.
        if child.constraints != previous {
            child.invalidate_size_cache();
        }
    }

    let n = u32::try_from(node.children.len()).unwrap_or(u32::MAX);
    // Signed gap (#222) — see `layout_row` for the `i64`-clamp rationale.
    let total_gaps = ((n - 1) as i64) * node.gap as i64;
    let available = clamp_i128_to_u32(i128::from(area.height) - i128::from(total_gaps));
    let child_count = node.children.len();
    let mut min_heights = U32Stack::with_capacity(child_count);
    for child in &mut node.children {
        let width = child.column_outer_width(area.width, node.align);
        min_heights.push(child.min_height_for_width(width));
    }

    let mut total_grow: u32 = 0;
    let mut fixed_height: u32 = 0;
    for (child, min_height) in node.children.iter().zip(min_heights.iter()) {
        if child.grow > 0 {
            total_grow = total_grow.saturating_add(u32::from(child.grow));
        } else {
            fixed_height = fixed_height.saturating_add(min_height);
        }
    }

    // Opt-in proportional flex-shrink (#161). Cross-axis sibling of the
    // `layout_row` block above — same scale formula on the height axis.
    let shrink_scale: Option<f64> = if fixed_height > available && available > 0 {
        let shrink_total: u32 = node
            .children
            .iter()
            .zip(min_heights.iter())
            .filter(|(c, _)| c.shrink && c.grow == 0)
            .map(|(_, mh)| mh)
            .fold(0u32, u32::saturating_add);
        if shrink_total > 0 {
            let numerator = (available as f64).min(shrink_total as f64);
            Some(numerator / fixed_height as f64)
        } else {
            None
        }
    } else {
        None
    };

    let mut flex_space = available.saturating_sub(fixed_height);
    let mut remaining_grow = total_grow;

    let mut child_heights = U32Stack::with_capacity(child_count);
    for (i, child) in node.children.iter().enumerate() {
        let h = if child.grow > 0 && total_grow > 0 {
            let share = u32::try_from(
                (u64::from(flex_space) * u64::from(child.grow)) / u64::from(remaining_grow),
            )
            .unwrap_or(u32::MAX);
            flex_space = flex_space.saturating_sub(share);
            remaining_grow = remaining_grow.saturating_sub(child.grow as u32);
            share
        } else {
            let raw = min_heights.get(i).min(available);
            match shrink_scale {
                Some(scale) if child.shrink => ((raw as f64) * scale).floor() as u32,
                _ => raw,
            }
        };
        child_heights.push(h);
    }

    let total_children_height = child_heights.iter().fold(0u32, u32::saturating_add);
    let remaining = area.height.saturating_sub(total_children_height);
    let (start_offset, inter_gap) = justify_offsets(node.justify, remaining, n, node.gap);

    let mut y = area.y.saturating_add(start_offset);
    for (i, child) in node.children.iter_mut().enumerate() {
        let h = child_heights.get(i);
        let child_cross_align = child.align_self.unwrap_or(node.align);
        let child_outer_w = child.column_outer_width(area.width, node.align);
        let child_x = area.x.saturating_add(child.margin.left);
        let child_y = y.saturating_add(child.margin.top);
        let child_w = child_outer_w.saturating_sub(child.margin_horizontal());
        let child_h = h.saturating_sub(child.margin_vertical());
        compute_inner(
            child,
            Rect::new(child_x, child_y, child_w, child_h),
            depth + 1,
        );
        let child_total_w = child.size.0.saturating_add(child.margin_horizontal());
        let x_offset = match child_cross_align {
            Align::Start => 0,
            Align::Center => area.width.saturating_sub(child_total_w) / 2,
            Align::End => area.width.saturating_sub(child_total_w),
        };
        if x_offset > 0 {
            translate_subtree(child, x_offset, 0);
        }
        let effective_h = child.size.1.saturating_add(child.margin_vertical());
        // Signed `inter_gap` (#222) — saturating signed advance, see `layout_row`.
        y = y
            .saturating_add(effective_h)
            .saturating_add_signed(inter_gap);
    }
}
