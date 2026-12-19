//! Grid layout: `grid`, `grid_with` and `grid_columns` place children in
//! fixed or specified columns.

use super::*;

impl Context {
    /// Render children in a fixed grid with the given number of columns.
    ///
    /// Children are placed left-to-right, top-to-bottom. Each cell has equal
    /// width (`area_width / cols`). Rows wrap automatically, and a last row
    /// with fewer children keeps its cells on the same columns.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # slt::run(|ui: &mut slt::Context| {
    /// ui.grid(3, |ui| {
    ///     for i in 0..9 {
    ///         ui.text(format!("Cell {i}"));
    ///     }
    /// });
    /// # });
    /// ```
    pub fn grid(&mut self, cols: u32, f: impl FnOnce(&mut Context)) -> Response {
        slt_assert(cols > 0, "grid() requires at least 1 column");
        // No terminal is `u16::MAX` cells wide. The bound keeps the empty
        // cells that complete a short last row from following an absurd
        // column count.
        let cols = cols.clamp(1, u32::from(u16::MAX)) as usize;
        self.grid_impl(cols, |_| (1, Constraints::default()), f)
    }

    /// Render children in a grid with per-column width specifications.
    #[deprecated(since = "0.26.0", note = "renamed to `grid_columns(columns, f)`")]
    pub fn grid_with(&mut self, columns: &[GridColumn], f: impl FnOnce(&mut Context)) -> Response {
        self.grid_columns(columns, f)
    }

    /// Render children in a grid with per-column width specifications (CSS
    /// `grid-template-columns`).
    ///
    /// The number of columns is determined by the length of `columns`. Children
    /// are placed left-to-right, top-to-bottom, wrapping into rows
    /// automatically.
    ///
    /// # Column specifications
    ///
    /// - [`GridColumn::Auto`] — equal-width flex column (same as `grid()`)
    /// - [`GridColumn::Fixed(n)`](GridColumn::Fixed) — exactly `n` character cells wide
    /// - [`GridColumn::Grow(w)`](GridColumn::Grow) — flexible with grow weight `w`
    /// - [`GridColumn::Percent(p)`](GridColumn::Percent) — `p`% of the grid width
    ///
    /// # Example
    ///
    /// ```no_run
    /// use slt::GridColumn;
    /// # slt::run(|ui: &mut slt::Context| {
    /// ui.grid_columns(&[
    ///     GridColumn::Fixed(8),
    ///     GridColumn::Grow(1),
    ///     GridColumn::Grow(1),
    ///     GridColumn::Fixed(4),
    /// ], |ui| {
    ///     for i in 0..8 {
    ///         ui.text(format!("Cell {i}"));
    ///     }
    /// });
    /// # });
    /// ```
    pub fn grid_columns(
        &mut self,
        columns: &[GridColumn],
        f: impl FnOnce(&mut Context),
    ) -> Response {
        self.grid_impl(
            columns.len().max(1),
            |column| match columns.get(column).copied().unwrap_or(GridColumn::Auto) {
                GridColumn::Auto => (1, Constraints::default()),
                GridColumn::Fixed(w) => (0, Constraints::default().w(w)),
                GridColumn::Grow(g) => (g, Constraints::default()),
                GridColumn::Percent(p) => (0, Constraints::default().w_pct(p)),
            },
            f,
        )
    }

    /// Shared body of [`Context::grid`] and [`Context::grid_columns`]:
    /// record the children, then wrap them into rows of `cols` cells.
    /// `cell_spec` gives the grow weight and constraints of a column's cells.
    fn grid_impl(
        &mut self,
        cols: usize,
        cell_spec: impl Fn(usize) -> (u16, Constraints),
        f: impl FnOnce(&mut Context),
    ) -> Response {
        let interaction_id = self.next_interaction_id();
        self.begin_grid_container(Direction::Column, 0, Constraints::default());

        let children_start = self.commands.len();
        f(self);
        let child_commands: Vec<Command> = self.commands.drain(children_start..).collect();
        self.invalidate_geometry_cache_from(children_start);

        let mut column = 0;
        for element in collect_grid_elements(child_commands) {
            if column == 0 {
                self.skip_interaction_slot();
                self.begin_grid_container(Direction::Row, 0, Constraints::default());
            }
            let (grow, constraints) = cell_spec(column);
            self.skip_interaction_slot();
            self.begin_grid_container(Direction::Column, grow, constraints);
            // The recorded commands move into their cell; nothing is cloned.
            self.commands.extend(element);
            self.commands.push(Command::EndContainer);
            column += 1;
            if column == cols {
                self.commands.push(Command::EndContainer);
                column = 0;
            }
        }
        if column > 0 {
            // A short last row still gets every column: without the empty
            // cells its children would share the row among themselves and
            // drift off the columns of the rows above.
            for column in column..cols {
                let (grow, constraints) = cell_spec(column);
                self.skip_interaction_slot();
                self.begin_grid_container(Direction::Column, grow, constraints);
                self.commands.push(Command::EndContainer);
            }
            self.commands.push(Command::EndContainer);
        }

        self.commands.push(Command::EndContainer);
        self.rollback.last_text_idx = None;

        self.response_for(interaction_id)
    }

    /// Open one of the grid's plain containers (the grid itself, a row or a
    /// cell): no gap, border, padding or background.
    fn begin_grid_container(&mut self, direction: Direction, grow: u16, constraints: Constraints) {
        let border = self.theme.border;
        self.commands
            .push(Command::BeginContainer(BeginContainerArgs {
                direction,
                gap: 0,
                align: Align::Start,
                align_self: None,
                justify: Justify::Start,
                border: None,
                border_sides: BorderSides::all(),
                border_style: Style::new().fg(border),
                bg_color: None,
                padding: Padding::default(),
                margin: Margin::default(),
                constraints,
                title: None,
                grow,
                group_name: None,
            }));
    }
}

/// Group `child_commands` into per-cell command vectors for `grid()` / `grid_columns()`.
///
/// Each container subtree (`BeginContainer`/`BeginScrollable` … matching
/// `EndContainer`) and each leaf command becomes one element.
///
/// Commands that take no cell of their own are carried onto the next element:
/// - Marker commands describe the node that follows them (its focus slot, its
///   hit-testing slot, its flex settings). A marker split from its node would
///   add an empty cell and lose what it marks.
/// - An overlay (`BeginOverlay` … `EndOverlay`) floats above the layout. Kept
///   whole, it stays an overlay; split at its boundaries it would unbalance
///   the cells around it.
///
/// A trailing carry with no following command forms its own (empty-content)
/// element.
fn collect_grid_elements(child_commands: Vec<Command>) -> Vec<Vec<Command>> {
    let mut elements: Vec<Vec<Command>> = Vec::new();
    let mut iter = child_commands.into_iter();
    let mut carried: Vec<Command> = Vec::new();
    while let Some(cmd) = iter.next() {
        match cmd {
            Command::FocusMarker(_)
            | Command::InteractionMarker(_)
            | Command::ShrinkMarker
            | Command::WrapMarker(_)
            | Command::BasisMarker(_) => {
                carried.push(cmd);
            }
            Command::BeginOverlay { .. } => {
                carried.push(cmd);
                take_subtree(&mut iter, &mut carried);
            }
            Command::BeginContainer(_) | Command::BeginScrollable(_) => {
                let mut element: Vec<Command> = std::mem::take(&mut carried);
                element.push(cmd);
                take_subtree(&mut iter, &mut element);
                elements.push(element);
            }
            Command::EndContainer | Command::EndOverlay => {}
            _ => {
                let mut element = std::mem::take(&mut carried);
                element.push(cmd);
                elements.push(element);
            }
        }
    }
    // Flush a trailing carry (edge case: marker with no following command)
    if !carried.is_empty() {
        elements.push(carried);
    }
    elements
}

/// Move the rest of a subtree whose opening command was just taken from
/// `commands` into `out`, up to and including its matching end.
fn take_subtree(commands: &mut impl Iterator<Item = Command>, out: &mut Vec<Command>) {
    let mut depth = 1_u32;
    for command in commands {
        match command {
            Command::BeginContainer(_)
            | Command::BeginScrollable(_)
            | Command::BeginOverlay { .. } => depth += 1,
            Command::EndContainer | Command::EndOverlay => depth -= 1,
            _ => {}
        }
        out.push(command);
        if depth == 0 {
            break;
        }
    }
}
