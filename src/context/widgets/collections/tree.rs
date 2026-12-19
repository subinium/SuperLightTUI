//! Tree widgets: `tree` over [`TreeState`] and the filesystem-backed
//! `directory_tree`.

use super::*;
use crate::{DirectoryTreeState, TreeNode};

impl Context {
    /// Render a tree view. Left/Right to collapse/expand, Up/Down to navigate.
    pub fn tree(&mut self, state: &mut TreeState) -> Response {
        // The row count is walked once here and again only after a toggle,
        // the one thing in this call that changes it. A toggle acts on the
        // selected row and adds or removes rows below it, so the selection
        // itself stays in range.
        let mut visible = state.visible_len();
        if visible == 0 {
            return Response::none();
        }
        state.selected = state.selected.min(visible - 1);
        let old_selected = state.selected;
        let focused = self.register_focusable();
        let (_interaction_id, mut response) = self.begin_widget_interaction(focused);
        let mut changed = false;

        if focused {
            let mut consumed_indices = Vec::new();
            for (i, key) in self.available_key_presses() {
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::Down | KeyCode::Char('j') => {
                        let _ =
                            handle_vertical_nav(&mut state.selected, visible - 1, key.code.clone());
                        changed = changed || state.selected != old_selected;
                        consumed_indices.push(i);
                    }
                    KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => {
                        state.toggle_at(state.selected);
                        visible = state.visible_len();
                        changed = true;
                        consumed_indices.push(i);
                    }
                    KeyCode::Left => {
                        if state
                            .visible_node(state.selected)
                            .is_some_and(|node| node.expanded)
                        {
                            state.toggle_at(state.selected);
                            visible = state.visible_len();
                            changed = true;
                        }
                        consumed_indices.push(i);
                    }
                    _ => {}
                }
            }
            self.consume_indices(consumed_indices);
        }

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

        let selected = state.selected;
        let (selected_cursor, selected_style) = tree_selected_row(&self.theme, focused);
        let text_style = Style::new().fg(self.theme.text);
        let mut idx = 0usize;
        state.for_each_visible(|depth, node| {
            let (cursor, style) = if idx == selected {
                (selected_cursor, selected_style)
            } else {
                (" ", text_style)
            };
            let icon = tree_node_icon(node);
            let mut row =
                self.pooled_string(cursor.len() + depth * 2 + icon.len() + node.label.len());
            row.push_str(cursor);
            for _ in 0..depth {
                row.push_str("  ");
            }
            row.push_str(icon);
            row.push_str(&node.label);
            self.styled(row, style);
            idx += 1;
        });

        self.commands.push(Command::EndContainer);
        self.rollback.last_text_idx = None;
        response.changed = changed || state.selected != old_selected;
        response
    }

    /// Render a directory tree with guide lines and tree connectors.
    pub fn directory_tree(&mut self, state: &mut DirectoryTreeState) -> Response {
        // See `tree` for why the row count is refreshed only after a toggle.
        let tree = &mut state.tree;
        let mut visible = tree.visible_len();
        if visible == 0 {
            return Response::none();
        }
        tree.selected = tree.selected.min(visible - 1);
        let old_selected = tree.selected;
        let focused = self.register_focusable();
        let (_interaction_id, mut response) = self.begin_widget_interaction(focused);
        let mut changed = false;

        if focused {
            let mut consumed_indices = Vec::new();
            for (i, key) in self.available_key_presses() {
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::Down | KeyCode::Char('j') => {
                        let _ =
                            handle_vertical_nav(&mut tree.selected, visible - 1, key.code.clone());
                        changed = changed || tree.selected != old_selected;
                        consumed_indices.push(i);
                    }
                    KeyCode::Right => {
                        if tree
                            .visible_node(tree.selected)
                            .is_some_and(|node| !node.is_leaf() && !node.expanded)
                        {
                            tree.toggle_at(tree.selected);
                            visible = tree.visible_len();
                            changed = true;
                        }
                        consumed_indices.push(i);
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        tree.toggle_at(tree.selected);
                        visible = tree.visible_len();
                        changed = true;
                        consumed_indices.push(i);
                    }
                    KeyCode::Left => {
                        if tree
                            .visible_node(tree.selected)
                            .is_some_and(|node| node.expanded)
                        {
                            tree.toggle_at(tree.selected);
                            visible = tree.visible_len();
                            changed = true;
                        }
                        consumed_indices.push(i);
                    }
                    _ => {}
                }
            }
            self.consume_indices(consumed_indices);
        }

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

        let selected = tree.selected;
        let show_icons = state.show_icons;
        let (selected_cursor, selected_style) = tree_selected_row(&self.theme, focused);
        let text_style = Style::new().fg(self.theme.text);
        let mut idx = 0usize;
        let mut guides = Vec::new();
        visit_directory_rows(&tree.nodes, &mut guides, &mut |guides, node, is_last| {
            let (cursor, style) = if idx == selected {
                (selected_cursor, selected_style)
            } else {
                (" ", text_style)
            };
            let icon = if show_icons { tree_node_icon(node) } else { "" };
            let connectors = if guides.is_empty() {
                0
            } else {
                guides.len() * "│   ".len() + "└── ".len()
            };
            let mut row =
                self.pooled_string(cursor.len() + 1 + connectors + icon.len() + node.label.len());
            row.push_str(cursor);
            row.push(' ');
            if !guides.is_empty() {
                for has_more in guides {
                    row.push_str(if *has_more { "│   " } else { "    " });
                }
                row.push_str(if is_last { "└── " } else { "├── " });
            }
            row.push_str(icon);
            row.push_str(&node.label);
            self.styled(row, style);
            idx += 1;
        });

        self.commands.push(Command::EndContainer);
        self.rollback.last_text_idx = None;
        response.changed = changed || tree.selected != old_selected;
        response
    }
}

/// Cursor glyph and style of the selected row of a tree.
fn tree_selected_row(theme: &crate::Theme, focused: bool) -> (&'static str, Style) {
    if focused {
        ("▸", Style::new().bold().fg(theme.primary))
    } else {
        (" ", Style::new().fg(theme.primary))
    }
}

/// Expansion marker in front of a node label; leaves get matching padding.
fn tree_node_icon(node: &TreeNode) -> &'static str {
    if node.is_leaf() {
        "  "
    } else if node.expanded {
        "▾ "
    } else {
        "▸ "
    }
}

/// Visit every visible row of a directory tree from top to bottom as
/// `(guides, node, is_last)`.
///
/// `guides` has one entry per ancestor, `true` while that ancestor still has
/// a sibling below it (its `│` continues through this row), and `is_last`
/// tells whether the node closes its own sibling list. One guide stack is
/// shared by the whole walk, so no row owns a copy of it or of its label.
fn visit_directory_rows<'a>(
    nodes: &'a [TreeNode],
    guides: &mut Vec<bool>,
    visit: &mut impl FnMut(&[bool], &'a TreeNode, bool),
) {
    for (idx, node) in nodes.iter().enumerate() {
        let is_last = idx + 1 == nodes.len();
        visit(guides, node, is_last);
        if node.expanded && !node.children.is_empty() {
            guides.push(!is_last);
            visit_directory_rows(&node.children, guides, visit);
            guides.pop();
        }
    }
}
