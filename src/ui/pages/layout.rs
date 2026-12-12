//! Layers: the layout as a folding tree of rows, columns and widgets, with drag-and-drop, a filter
//! for big layouts, and the actions the inspector and stage also use.

use std::collections::HashSet;

use egui::{Frame, Id, Margin, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use super::{BLUE, DANGER, MUTED, PANEL_2, TEXT, muted};
use crate::ui::schema::{Forms, humanize};
use crate::ui::tree::{self, Kind};

/// Past this many items the tree gets a filter.
const FILTER_FROM: usize = 15;
const ROW_H: f32 = 24.0;
const INDENT: f32 = 14.0;

#[derive(Default)]
pub struct LayoutState {
    /// Selected node: the inspector shows it, and adding puts things there.
    selected: Option<Vec<usize>>,
    /// Folded rows and columns.
    folded: HashSet<Vec<usize>>,
    filter: String,
    /// Scroll the selected row into view on the next frame.
    scroll_to: bool,
}

/// What is being dragged: a node already in the tree.
#[derive(Clone)]
enum Drag {
    Existing(Vec<usize>),
}

/// Where a drop would land, and how to show it.
struct Target {
    parent: Vec<usize>,
    index: usize,
    mark: Mark,
}

enum Mark {
    /// Insertion line at this height, starting at this x.
    Line(f32, f32),
    /// Into this group.
    Into(egui::Rect),
}

pub enum Action {
    Select(Option<Vec<usize>>),
    Fold(Vec<usize>),
    Drop {
        from: Vec<usize>,
        parent: Vec<usize>,
        index: usize,
    },
    Shift(Vec<usize>, isize),
    Remove(Vec<usize>),
    SetKind(Vec<usize>, Kind),
    SetAlign(Vec<usize>, Option<&'static str>),
    Add(Value),
    Start,
}

impl LayoutState {
    pub fn selected(&self) -> Option<&[usize]> {
        self.selected.as_deref()
    }

    #[cfg(test)]
    pub fn select(&mut self, path: &[usize]) {
        self.selected = Some(path.to_vec());
    }

    /// Selects `path` and opens every folded group on the way to it.
    pub fn reveal(&mut self, path: Option<Vec<usize>>) {
        if let Some(p) = &path {
            self.folded.retain(|f| !p.starts_with(f) || f == p);
        }
        self.selected = path;
        self.scroll_to = true;
    }

    /// The tree, for the left column.
    pub fn tree(&mut self, ui: &mut Ui, profile: &mut Value, forms: &Forms) {
        if let (Some(root), Some(sel)) = (profile.get("layout"), &self.selected)
            && tree::get(root, sel).is_none()
        {
            self.selected = None;
        }
        let mut actions = Vec::new();
        let count = profile.get("layout").map_or(0, count_nodes);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Layers").strong());
            ui.label(muted(count.to_string()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("+", |ui| {
                    if let Some(a) = add_menu(ui, forms) {
                        actions.push(a);
                    }
                })
                .response
                .on_hover_text("Add a widget, row or column");
                if self.filter.is_empty()
                    && ui
                        .small_button("⊟")
                        .on_hover_text("Fold all groups")
                        .clicked()
                {
                    self.fold_all(profile.get("layout"));
                }
            });
        });
        if count > FILTER_FROM || !self.filter.is_empty() {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter widgets…")
                    .desired_width(f32::INFINITY),
            );
        }
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let Some(root) = profile.get("layout") else {
                    if ui.button("Start a layout").clicked() {
                        actions.push(Action::Start);
                    }
                    return;
                };
                let dragged = egui::DragAndDrop::payload::<Drag>(ui.ctx()).map(|d| {
                    let Drag::Existing(p) = &*d;
                    p.clone()
                });
                if !self.filter.trim().is_empty() {
                    self.filtered(ui, root, &mut actions);
                    return;
                }
                if tree::widget_count(root) == 0 {
                    ui.label(
                        RichText::new(
                            "Add at least one widget: an empty layout can't be shown or saved.",
                        )
                        .color(DANGER),
                    );
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut target = None;
                self.rows(ui, root, &[], dragged.as_deref(), &mut target, &mut actions);
                let Some(from) = &dragged else {
                    return;
                };
                // Below the last row: the end of the outer group.
                let rest = ui
                    .allocate_exact_size(
                        vec2(ui.available_width(), ui.available_height().max(ROW_H)),
                        Sense::hover(),
                    )
                    .0;
                if target.is_none()
                    && hovering(ui, rest)
                    && let Some(len) = tree::children(root).map(Vec::len)
                {
                    target = Some(Target {
                        parent: Vec::new(),
                        index: len,
                        mark: Mark::Line(rest.top(), rest.left() + INDENT + 4.0),
                    });
                }
                drop_target(ui, from, target, &mut actions);
            });
        ui.add_space(4.0);
        ui.label(muted("Drag a row to move it. Click empty stage for placement.").small());
        drag_ghost(ui, profile.get("layout"));
        self.scroll_to = false;
        for action in actions {
            self.apply(profile, action);
        }
    }

    fn fold_all(&mut self, root: Option<&Value>) {
        if !self.folded.is_empty() {
            self.folded.clear();
            return;
        }
        fn walk(node: &Value, path: Vec<usize>, out: &mut HashSet<Vec<usize>>) {
            if let Some(children) = tree::children(node) {
                if !path.is_empty() {
                    out.insert(path.clone());
                }
                for (i, c) in children.iter().enumerate() {
                    walk(c, [path.as_slice(), &[i]].concat(), out);
                }
            }
        }
        if let Some(root) = root {
            walk(root, Vec::new(), &mut self.folded);
        }
    }

    fn rows(
        &self,
        ui: &mut Ui,
        node: &Value,
        path: &[usize],
        dragged: Option<&[usize]>,
        target: &mut Option<Target>,
        actions: &mut Vec<Action>,
    ) {
        let kind = tree::kind(node);
        let folded = self.folded.contains(path);
        let selected = self.selected.as_deref() == Some(path);
        let label = match kind {
            Some(Kind::Widget) => humanize(node["widget"].as_str().unwrap_or("")),
            Some(Kind::Row) => "⇢ Row".into(),
            Some(Kind::Column) => "⇣ Column".into(),
            None => {
                ui.label(RichText::new(format!("Unrecognized layout item: {node}")).color(DANGER));
                return;
            }
        };
        let meta = match kind {
            Some(Kind::Widget) => node["theme"].as_str().unwrap_or("").to_owned(),
            Some(k) => {
                let align = node["align"].as_str().unwrap_or("start");
                let words = if k == Kind::Row {
                    ["top", "middle", "bottom"]
                } else {
                    ["left", "center", "right"]
                };
                match align {
                    "center" => words[1],
                    "end" => words[2],
                    _ => words[0],
                }
                .to_owned()
            }
            None => String::new(),
        };
        let edited = kind == Some(Kind::Widget) && node.as_object().is_some_and(|m| m.len() > 1);

        let children = tree::children(node);
        let movable = !path.is_empty();
        let sense = if movable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), sense);
        let is_dragged = dragged.is_some_and(|d| path.starts_with(d));
        let fill = if selected {
            BLUE.gamma_multiply(0.16)
        } else if row.hovered() && dragged.is_none() {
            PANEL_2
        } else {
            egui::Color32::TRANSPARENT
        };
        let stroke = if selected {
            Stroke::new(1.0, BLUE)
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, 6, fill, stroke, egui::StrokeKind::Inside);
        if movable && dragged.is_none() && row.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if movable && row.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), Drag::Existing(path.to_vec()));
        }
        if row.clicked() {
            actions.push(Action::Select(Some(path.to_vec())));
        }
        if selected && self.scroll_to {
            row.scroll_to_me(None);
        }

        let indent = rect.left() + 4.0 + path.len() as f32 * INDENT;
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_x_y_ranges(
                    indent..=rect.right() - 6.0,
                    rect.y_range(),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if is_dragged {
            inner.multiply_opacity(0.4);
        }
        if movable {
            inner.label(RichText::new("⠿").color(MUTED));
        }
        if children.is_some() {
            let arrow = if folded { "▸" } else { "▾" };
            if inner
                .add(egui::Label::new(RichText::new(arrow).color(MUTED)).sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if folded { "Open" } else { "Fold" })
                .clicked()
            {
                actions.push(Action::Fold(path.to_vec()));
            }
        }
        let text = RichText::new(&label).color(TEXT);
        inner.label(if children.is_none() {
            text
        } else {
            text.strong()
        });
        if edited {
            inner
                .label(RichText::new("●").color(BLUE).small())
                .on_hover_text("Has edited options");
        }
        if folded && let Some(c) = children {
            inner.label(muted(format!("{} inside", c.len())).small());
        }
        inner.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(muted(&meta).small());
        });

        let open = children.filter(|_| !folded);
        if dragged.is_some() && hovering(ui, rect) {
            let len = children.map(Vec::len);
            *target = Some(row_target(ui, path, rect, indent, len, open.is_some()));
        }
        let Some(children) = open else {
            return;
        };
        if children.is_empty() {
            let (hint, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
            ui.painter().text(
                egui::pos2(indent + INDENT + 4.0, hint.center().y),
                egui::Align2::LEFT_CENTER,
                "Empty: drag widgets here",
                egui::FontId::proportional(12.0),
                MUTED,
            );
            if dragged.is_some() && hovering(ui, hint) {
                *target = Some(Target {
                    parent: path.to_vec(),
                    index: 0,
                    mark: Mark::Into(rect.union(hint)),
                });
            }
            return;
        }
        for (i, child) in children.iter().enumerate() {
            let child_path = [path, &[i]].concat();
            self.rows(ui, child, &child_path, dragged, target, actions);
        }
    }

    /// With a filter: matching widgets as a flat list, each with where it sits.
    fn filtered(&self, ui: &mut Ui, root: &Value, actions: &mut Vec<Action>) {
        let needle = self.filter.trim().to_lowercase();
        let mut found = 0;
        for (path, node) in widgets_with_paths(root) {
            let name = humanize(node["widget"].as_str().unwrap_or(""));
            let theme = node["theme"].as_str().unwrap_or("");
            if !format!("{name} {theme}").to_lowercase().contains(&needle) {
                continue;
            }
            found += 1;
            let selected = self.selected.as_deref() == Some(path.as_slice());
            let trail: Vec<String> = (0..path.len())
                .filter_map(|n| tree::get(root, &path[..n]))
                .map(|n| match tree::kind(n) {
                    Some(Kind::Row) => "Row",
                    _ => "Column",
                })
                .map(str::to_owned)
                .collect();
            let text = format!("{name}   {}", trail.join(" › "));
            if ui.selectable_label(selected, text).clicked() {
                actions.push(Action::Select(Some(path.clone())));
            }
        }
        if found == 0 {
            ui.label(muted("No widget matches."));
        }
    }

    pub fn apply(&mut self, profile: &mut Value, action: Action) {
        let Some(map) = profile.as_object_mut() else {
            return;
        };
        if let Action::Fold(path) = &action {
            if !self.folded.remove(path) {
                self.folded.insert(path.clone());
            }
            return;
        }
        if let Action::Start = action {
            map.insert("layout".into(), json!({ "column": [] }));
            self.selected = Some(Vec::new());
            return;
        }
        let Some(root) = map.get_mut("layout") else {
            return;
        };
        self.scroll_to = true;
        match action {
            Action::Select(path) => self.reveal(path),
            Action::Drop {
                from,
                parent,
                index,
            } => {
                if let Some(placed) = tree::move_node(root, &from, &parent, index) {
                    self.selected = Some(placed);
                }
            }
            Action::Shift(path, delta) => {
                let (Some((&i, parent)), true) = (path.split_last(), delta != 0) else {
                    return;
                };
                let Some(list) = tree::get_mut(root, parent).and_then(tree::children_mut) else {
                    return;
                };
                let j = i as isize + delta;
                if j < 0 || j as usize >= list.len() {
                    return;
                }
                list.swap(i, j as usize);
                self.selected = Some([parent, &[j as usize]].concat());
            }
            Action::Remove(path) => {
                tree::remove(root, &path);
                if self
                    .selected
                    .as_deref()
                    .is_some_and(|s| tree::is_within(s, &path))
                {
                    self.selected = None;
                }
                self.folded.clear();
            }
            Action::SetKind(path, kind) => {
                if let Some(node) = tree::get_mut(root, &path) {
                    tree::set_container_kind(node, kind);
                }
            }
            Action::SetAlign(path, align) => {
                if let Some(node) = tree::get_mut(root, &path).and_then(Value::as_object_mut) {
                    match align {
                        Some(a) => node.insert("align".into(), a.into()),
                        None => node.remove("align"),
                    };
                }
            }
            Action::Add(new) => {
                let path = self.selected.clone().unwrap_or_default();
                let path = if tree::get(root, &path).is_some() {
                    path
                } else {
                    Vec::new()
                };
                if path.is_empty() && tree::kind(root) == Some(Kind::Widget) {
                    let old = root.take();
                    *root = json!({ "column": [old, new] });
                    self.selected = Some(vec![1]);
                } else if tree::kind(tree::get(root, &path).unwrap_or(root)) == Some(Kind::Widget) {
                    let (&i, parent) = path.split_last().expect("non-root widget");
                    self.selected = tree::insert(root, parent, i + 1, new);
                } else {
                    let len = tree::get(root, &path)
                        .and_then(tree::children)
                        .map_or(0, Vec::len);
                    self.selected = tree::insert(root, &path, len, new);
                }
            }
            Action::Start | Action::Fold(_) => unreachable!("handled above"),
        }
    }
}

/// Widget types, then a row and a column.
pub fn add_menu(ui: &mut Ui, forms: &Forms) -> Option<Action> {
    let mut action = None;
    for (name, _) in &forms.widgets {
        if ui.button(humanize(name)).clicked() {
            action = Some(Action::Add(tree::new_node(Kind::Widget, Some(name))));
            ui.close();
        }
    }
    ui.separator();
    if ui.button("⇢ Row").clicked() {
        action = Some(Action::Add(tree::new_node(Kind::Row, None)));
        ui.close();
    }
    if ui.button("⇣ Column").clicked() {
        action = Some(Action::Add(tree::new_node(Kind::Column, None)));
        ui.close();
    }
    action
}

pub fn count_nodes(node: &Value) -> usize {
    1 + tree::children(node).map_or(0, |c| c.iter().map(count_nodes).sum())
}

/// Every widget with its path, in layout order (the order the overlay builds them in).
pub fn widgets_with_paths(root: &Value) -> Vec<(Vec<usize>, &Value)> {
    fn walk<'a>(node: &'a Value, path: Vec<usize>, out: &mut Vec<(Vec<usize>, &'a Value)>) {
        match tree::kind(node) {
            Some(Kind::Widget) => out.push((path, node)),
            Some(_) => {
                for (i, c) in tree::children(node).into_iter().flatten().enumerate() {
                    walk(c, [path.as_slice(), &[i]].concat(), out);
                }
            }
            None => {}
        }
    }
    let mut out = Vec::new();
    walk(root, Vec::new(), &mut out);
    out
}

/// The dragged item's name next to the pointer.
fn drag_ghost(ui: &Ui, root: Option<&Value>) {
    let Some(drag) = egui::DragAndDrop::payload::<Drag>(ui.ctx()) else {
        return;
    };
    let Some(pointer) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    let Drag::Existing(path) = &*drag;
    let node = root.and_then(|r| tree::get(r, path));
    let label = match node.and_then(tree::kind) {
        Some(Kind::Widget) => humanize(node.and_then(|n| n["widget"].as_str()).unwrap_or("")),
        Some(Kind::Row) => "⇢ Row".into(),
        Some(_) => "⇣ Column".into(),
        None => return,
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    egui::Area::new(Id::unique("drag-ghost"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pointer + vec2(14.0, 10.0))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(PANEL_2)
                .stroke(Stroke::new(1.0, BLUE))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| ui.label(RichText::new(label).strong()));
        });
}

/// Is the pointer over this rect (and not scrolled out of view)?
fn hovering(ui: &Ui, rect: egui::Rect) -> bool {
    ui.ctx()
        .pointer_hover_pos()
        .is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p))
}

/// Where on a row the pointer would drop.
#[derive(Debug, PartialEq)]
enum Spot {
    Before,
    After,
    FirstInside,
    Into,
}

/// The drop spot for a pointer `frac` of the way down a row; `len` is the group's size, if a group.
fn spot(path: &[usize], frac: f32, len: Option<usize>, open: bool) -> Spot {
    match len {
        _ if path.is_empty() => Spot::Into,
        None if frac < 0.5 => Spot::Before,
        None => Spot::After,
        Some(_) if frac < 0.3 => Spot::Before,
        Some(n) if frac > 0.7 && open && n > 0 => Spot::FirstInside,
        Some(_) if frac > 0.7 => Spot::After,
        Some(_) => Spot::Into,
    }
}

fn row_target(
    ui: &Ui,
    path: &[usize],
    rect: egui::Rect,
    indent: f32,
    len: Option<usize>,
    open: bool,
) -> Target {
    let y = ui
        .ctx()
        .pointer_hover_pos()
        .map_or(rect.center().y, |p| p.y);
    let frac = (y - rect.top()) / rect.height();
    let (parent, i) = path.split_last().map_or((&[][..], 0), |(&i, p)| (p, i));
    let (parent, index, mark) = match spot(path, frac, len, open) {
        Spot::Before => (parent.to_vec(), i, Mark::Line(rect.top(), indent)),
        Spot::After => (parent.to_vec(), i + 1, Mark::Line(rect.bottom(), indent)),
        Spot::FirstInside => (path.to_vec(), 0, Mark::Line(rect.bottom(), indent + INDENT)),
        Spot::Into => (path.to_vec(), len.unwrap_or(0), Mark::Into(rect)),
    };
    Target {
        parent,
        index,
        mark,
    }
}

/// Shows where the dragged row would land, and moves it there on release.
fn drop_target(ui: &Ui, from: &[usize], target: Option<Target>, actions: &mut Vec<Action>) {
    let Some(t) = target.filter(|t| !t.parent.starts_with(from)) else {
        return;
    };
    let painter = ui.painter();
    match t.mark {
        Mark::Line(y, x) => {
            let right = ui.clip_rect().right() - 6.0;
            painter.hline(x..=right, y, Stroke::new(2.0, BLUE));
            painter.circle_stroke(egui::pos2(x, y), 3.0, Stroke::new(2.0, BLUE));
        }
        Mark::Into(rect) => {
            painter.rect(
                rect,
                6,
                BLUE.gamma_multiply(0.12),
                Stroke::new(1.5, BLUE),
                egui::StrokeKind::Inside,
            );
        }
    }
    if ui.input(|i| i.pointer.any_released()) {
        actions.push(Action::Drop {
            from: from.to_vec(),
            parent: t.parent,
            index: t.index,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widgets_come_in_build_order_with_paths() {
        let root = json!({ "column": [
            { "widget": "mouse-movement" },
            { "row": [ { "widget": "keyboard" }, { "widget": "mouse" } ] },
        ]});
        let found: Vec<(Vec<usize>, String)> = widgets_with_paths(&root)
            .into_iter()
            .map(|(p, n)| (p, n["widget"].as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(
            found,
            [
                (vec![0], "mouse-movement".into()),
                (vec![1, 0], "keyboard".into()),
                (vec![1, 1], "mouse".into())
            ]
        );
        assert_eq!(count_nodes(&root), 5);
        assert_eq!(
            widgets_with_paths(&json!({ "widget": "mouse" }))[0].0,
            Vec::<usize>::new()
        );
    }

    #[test]
    fn drop_spots_follow_the_pointer() {
        assert_eq!(spot(&[0], 0.2, None, false), Spot::Before);
        assert_eq!(spot(&[0], 0.8, None, false), Spot::After);
        assert_eq!(spot(&[1], 0.1, Some(2), true), Spot::Before);
        assert_eq!(spot(&[1], 0.5, Some(2), true), Spot::Into);
        assert_eq!(spot(&[1], 0.9, Some(2), true), Spot::FirstInside);
        assert_eq!(spot(&[1], 0.9, Some(2), false), Spot::After);
        assert_eq!(spot(&[1], 0.9, Some(0), true), Spot::After);
        assert_eq!(spot(&[], 0.9, Some(2), true), Spot::Into);
    }

    /// One headless frame of the layers tree with these pointer events; returns the cursor.
    fn tree_frame(
        ctx: &egui::Context,
        state: &mut LayoutState,
        profile: &mut Value,
        forms: &Forms,
        events: Vec<egui::Event>,
    ) -> egui::CursorIcon {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(250.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| state.tree(ui, profile, forms));
        output.textures_delta.clear();
        output.platform_output.cursor_icon
    }

    #[test]
    fn dragging_a_row_moves_it_and_labels_do_not_select() {
        let ctx = egui::Context::default();
        super::super::style(&ctx);
        let forms = Forms::build();
        let mut state = LayoutState::default();
        let mut profile = json!({ "layout": { "column": [
            { "widget": "keyboard" }, { "widget": "mouse" }, { "widget": "gamepad" },
        ]}});
        let names = |p: &Value| -> Vec<String> {
            tree::children(&p["layout"])
                .unwrap()
                .iter()
                .map(|n| n["widget"].as_str().unwrap().to_owned())
                .collect()
        };
        let moved = |pos| vec![egui::Event::PointerMoved(pos)];
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        tree_frame(&ctx, &mut state, &mut profile, &forms, Vec::new());

        // Movable rows show a grab hand anywhere on them, label text included.
        let grab: Vec<f32> = (0..300)
            .step_by(2)
            .map(|y| y as f32)
            .filter(|&y| {
                let pos = egui::pos2(120.0, y);
                tree_frame(&ctx, &mut state, &mut profile, &forms, moved(pos))
                    == egui::CursorIcon::Grab
            })
            .collect();
        let (top, bottom) = (grab[0], grab[grab.len() - 1] + 2.0);
        assert_eq!(((bottom - top) / ROW_H).round(), 3.0, "three movable rows");
        let rows: Vec<f32> = (0..3).map(|i| top + i as f32 * ROW_H).collect();

        let from = egui::pos2(60.0, rows[0] + ROW_H / 2.0);
        let to = egui::pos2(60.0, rows[2] + ROW_H * 0.8);
        for events in [
            moved(from),
            vec![button(from, true)],
            moved(from + vec2(0.0, 12.0)),
            moved(to),
            moved(to),
            vec![button(to, false)],
            Vec::new(),
        ] {
            tree_frame(&ctx, &mut state, &mut profile, &forms, events);
        }
        assert_eq!(names(&profile), ["mouse", "gamepad", "keyboard"]);
        assert_eq!(state.selected(), Some(&[2][..]));
    }

    #[test]
    fn revealing_opens_folded_parents() {
        let mut state = LayoutState::default();
        state.folded.insert(vec![1]);
        state.folded.insert(vec![2]);
        state.reveal(Some(vec![1, 0]));
        assert!(!state.folded.contains(&vec![1]), "parent opened");
        assert!(state.folded.contains(&vec![2]), "others stay folded");
        assert_eq!(state.selected(), Some(&[1, 0][..]));
    }
}
