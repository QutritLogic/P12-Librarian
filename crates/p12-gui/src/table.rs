//! The patch list of each pane: selection, the keyboard cursor, sorting by a
//! column, favourites, tags, search highlights and drag and drop.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    text::{LayoutJob, TextFormat},
};

use crate::plan::{self, Query};
use crate::style;
use crate::themes::Palette;

/// Height of a row: 13px text, line height 1.4, 4px padding above and below.
pub const ROW_HEIGHT: f32 = 26.0;
const HEADER_HEIGHT: f32 = 30.0;
const PAD: f32 = 10.0;

/// How a row compares with the other pane, shown when comparing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareKind {
    /// Identical.
    Same,
    /// The same sound under another name.
    Renamed,
    /// Another sound in that slot.
    Differs,
    /// Found in another slot.
    Elsewhere,
    /// Not found.
    Missing,
    /// Can't tell.
    Unknown,
}

impl CompareKind {
    /// Differences first, when sorting by the Compare column.
    fn order(kind: Option<Self>) -> usize {
        match kind {
            Some(Self::Differs) => 0,
            Some(Self::Missing) => 1,
            Some(Self::Elsewhere) => 2,
            Some(Self::Renamed) => 3,
            Some(Self::Same) => 4,
            Some(Self::Unknown) => 5,
            None => 6,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub location: String,
    pub name: String,
    pub layer_b: String,
    /// None for a slot that hasn't been read.
    pub id: Option<u32>,
    pub tags: Vec<String>,
    pub favourite: bool,
    /// How the row compares with the other pane, shown when comparing.
    pub compare: Option<(String, CompareKind)>,
    /// Other places in this pane with the same sound.
    pub duplicates: Vec<String>,
}

/// Where on a row something is dropped: the whole slot, or just its Layer B.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropZone {
    Row,
    LayerB,
}

/// Where a drag would land if let go now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropTarget {
    /// A row, by its index in the rows given to the table.
    Row(usize, DropZone),
    /// Below the last row, or into an empty table.
    End,
}

/// A column the list can be sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Favourite,
    Location,
    Name,
    LayerB,
    Compare,
}

/// Where the keyboard cursor moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    By(isize),
    First,
    Last,
    PageUp,
    PageDown,
}

/// What happened in the table this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum TableEvent {
    /// Any press in the table, so the app knows which pane is active.
    Focus,
    /// A click on a row's star, by row index.
    ToggleFavourite(usize),
    /// A click on one of a row's tags.
    TagClicked(String),
    /// A plain click on a row, which is now the only one selected.
    Pick(usize),
    /// A double click on a row.
    Activate(usize),
    /// A right click; the row is selected first if it wasn't.
    ContextMenu(Pos2),
    /// A drag of the selected rows began; their ids in the order shown.
    DragStart(Vec<u32>),
}

/// A drag in progress, as the table needs to know it.
pub struct Dragging {
    /// How many patches are dragged, for the size of the drop outline.
    pub count: usize,
    /// The drag started in this table.
    pub from_here: bool,
}

/// A table's selection, cursor, sorting and scrolling, kept between frames.
#[derive(Default)]
pub struct TableState {
    /// Keys of the selected rows.
    pub selected: Vec<String>,
    /// Where a Shift selection starts, as an index in the order shown.
    anchor: Option<usize>,
    /// The keyboard cursor: the key of the row last clicked or moved to.
    cursor: Option<String>,
    /// Sorting changes only how the list is shown.
    sort: Option<(SortColumn, bool)>,
    /// Scroll to show this row (index in the order shown) next frame.
    scroll_to: Option<usize>,
    /// The first row's key last frame: a different list starts at the top.
    first_key: Option<String>,
    /// The visible height of the list last frame, for Page Up and Down.
    viewport: f32,
    offset: f32,
}

fn sort_rows(rows: &[Row], column: SortColumn, descending: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    let by = |a: &Row, b: &Row| match column {
        SortColumn::Favourite => b.favourite.cmp(&a.favourite),
        SortColumn::Location => {
            plan::slot_sort_key(&a.location).cmp(&plan::slot_sort_key(&b.location))
        }
        SortColumn::Name => plan::natural_cmp(&a.name, &b.name),
        SortColumn::LayerB => plan::natural_cmp(&a.layer_b, &b.layer_b),
        SortColumn::Compare => CompareKind::order(a.compare.as_ref().map(|c| c.1))
            .cmp(&CompareKind::order(b.compare.as_ref().map(|c| c.1))),
    };
    // Slots not read stay at the end; ties keep the list's own order (the sort is stable).
    order.sort_by(|&a, &b| {
        let (a, b) = (&rows[a], &rows[b]);
        a.id.is_none().cmp(&b.id.is_none()).then_with(|| {
            let o = by(a, b);
            if descending { o.reverse() } else { o }
        })
    });
    order
}

impl TableState {
    /// The rows' indices in the order shown, which a sorted column changes.
    pub fn order(&self, rows: &[Row]) -> Vec<usize> {
        match self.sort {
            Some((column, descending)) => sort_rows(rows, column, descending),
            None => (0..rows.len()).collect(),
        }
    }

    /// True while the list is shown in another order than its own.
    pub fn is_sorted(&self) -> bool {
        self.sort.is_some()
    }

    /// Stops sorting by the Compare column when it is hidden.
    pub fn compare_hidden(&mut self) {
        if matches!(self.sort, Some((SortColumn::Compare, _))) {
            self.sort = None;
        }
    }

    fn sort_by(&mut self, column: SortColumn) {
        self.sort = match self.sort {
            Some((c, false)) if c == column => Some((column, true)),
            Some((c, true)) if c == column => None,
            _ => Some((column, false)),
        };
    }

    pub fn select_all(&mut self, rows: &[Row]) {
        self.selected = rows
            .iter()
            .filter(|r| r.id.is_some())
            .map(|r| r.key.clone())
            .collect();
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    /// Selects only `keys`, e.g. patches just added to the list.
    pub fn select(&mut self, keys: Vec<String>) {
        self.selected = keys;
    }

    fn select_range(&mut self, rows: &[Row], order: &[usize], a: usize, b: usize) {
        let (from, to) = if a < b { (a, b) } else { (b, a) };
        self.selected = order[from..=to.min(order.len().saturating_sub(1))]
            .iter()
            .map(|&i| &rows[i])
            .filter(|r| r.id.is_some())
            .map(|r| r.key.clone())
            .collect();
    }

    fn page_size(&self) -> isize {
        ((self.viewport / ROW_HEIGHT).floor() as isize - 2).max(1)
    }

    /// Moves the keyboard cursor, skipping slots that haven't been read, and
    /// selects the row it lands on (or the range from the anchor with `extend`).
    /// Returns false if there was nowhere to move.
    pub fn move_cursor(&mut self, rows: &[Row], by: Move, extend: bool) -> bool {
        let order = self.order(rows);
        let readable: Vec<usize> = (0..order.len())
            .filter(|&i| rows[order[i]].id.is_some())
            .collect();
        if readable.is_empty() {
            return false;
        }
        let last = readable.len() as isize - 1;
        let cursor_at = order
            .iter()
            .position(|&i| Some(&rows[i].key) == self.cursor.as_ref());
        // Position of the cursor among the readable rows, -1 if it isn't on one.
        let position = cursor_at
            .and_then(|c| readable.iter().position(|&r| r == c))
            .map_or(-1, |p| p as isize);
        let step = match by {
            Move::PageUp => Move::By(-self.page_size()),
            Move::PageDown => Move::By(self.page_size()),
            other => other,
        };
        let next = match step {
            Move::First => 0,
            Move::Last => last,
            Move::By(n) if position == -1 => {
                if n > 0 {
                    0
                } else {
                    last
                }
            }
            Move::By(n) => (position + n).clamp(0, last),
            Move::PageUp | Move::PageDown => unreachable!(),
        };
        let target = readable[next as usize];
        let key = rows[order[target]].key.clone();
        // Already there (at either end): nothing changes, so nothing to audition.
        if !extend && next == position && self.selected.len() == 1 && self.selected[0] == key {
            return false;
        }
        match self.anchor {
            Some(anchor) if extend => self.select_range(rows, &order, anchor, target),
            _ => {
                self.selected = vec![key.clone()];
                self.anchor = Some(target);
            }
        }
        self.cursor = Some(key);
        self.scroll_to = Some(target);
        true
    }

    /// Selects only the row `key`, read or not, and scrolls to show it. A row
    /// that isn't listed is selected too, for when the list shows it again.
    pub fn go_to(&mut self, rows: &[Row], key: &str) {
        let order = self.order(rows);
        let position = order.iter().position(|&i| rows[i].key == key);
        self.selected = vec![key.to_string()];
        self.cursor = Some(key.to_string());
        self.anchor = position;
        self.scroll_to = position;
    }

    /// Selection after a click on the row at `position` in the order shown.
    fn click(
        &mut self,
        rows: &[Row],
        order: &[usize],
        position: usize,
        modifiers: egui::Modifiers,
    ) {
        let row = &rows[order[position]];
        if row.id.is_none() {
            return;
        }
        match self.anchor {
            Some(anchor) if modifiers.shift => self.select_range(rows, order, anchor, position),
            _ if modifiers.command || modifiers.ctrl => {
                if let Some(i) = self.selected.iter().position(|k| *k == row.key) {
                    self.selected.remove(i);
                } else {
                    self.selected.push(row.key.clone());
                }
                self.anchor = Some(position);
            }
            _ => {
                self.selected = vec![row.key.clone()];
                self.anchor = Some(position);
            }
        }
        self.cursor = Some(row.key.clone());
    }
}

/// What the table shows and how it behaves, for one frame.
pub struct TableView<'a> {
    pub id: &'a str,
    pub rows: &'a [Row],
    /// The key of the row the synth is on, marked with a dot.
    pub on_synth: Option<&'a str>,
    /// The pane the keyboard acts on: shows the keyboard cursor.
    pub active: bool,
    pub show_compare: bool,
    /// Search words and #tags to highlight.
    pub query: &'a Query,
    pub empty_text: &'a str,
    /// A drag in progress anywhere in the app.
    pub dragging: Option<Dragging>,
    /// Whether a row (or its Layer B cell) may receive a drop.
    pub can_drop: &'a dyn Fn(&Row, DropZone) -> bool,
    /// Drops below the last row are taken (the File pane's list).
    pub drop_at_end: bool,
    pub palette: &'a Palette,
}

pub struct TableOutput {
    pub events: Vec<TableEvent>,
    /// Where the drag in progress would land.
    pub drop_target: Option<DropTarget>,
}

/// Whether a Layer B has the patch's own name, ignoring case and surrounding spaces.
fn layer_b_same(name: &str, layer_b: &str) -> bool {
    !layer_b.trim().is_empty() && name.trim().eq_ignore_ascii_case(layer_b.trim())
}

/// The dot by the slot the synth is on: how far in it is, left of the star. A
/// selected row is filled from twice that, so that the dot stays as visible.
const DOT_X: f32 = 5.5;
const DOT_RADIUS: f32 = 3.0;

/// How strongly a Layer B named as its patch is shown, of other text's.
const SAME: f32 = 0.75;

/// Column widths: star, slot, name, Layer B, compare.
fn columns(width: f32, compare: bool) -> [f32; 5] {
    let fav = 30.0;
    let loc = 66.0;
    let rest = (width - fav - loc).max(120.0);
    if compare {
        [fav, loc, rest * 0.42, rest * 0.26, rest * 0.32]
    } else {
        [fav, loc, rest * 0.6, rest * 0.4, 0.0]
    }
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, colour: Color32) {
    let r = rect.shrink(1.0);
    let stroke = Stroke::new(2.0, colour);
    for (a, b) in [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ] {
        painter.extend(Shape::dashed_line(&[a, b], stroke, 6.0, 4.0));
    }
}

fn sort_mark(state: &TableState, column: SortColumn) -> &'static str {
    match state.sort {
        Some((c, false)) if c == column => " ▲",
        Some((c, true)) if c == column => " ▼",
        _ => "",
    }
}

/// Draws the table and handles the mouse.
pub fn show(ui: &mut Ui, state: &mut TableState, view: TableView<'_>) -> TableOutput {
    let p = view.palette;
    let mut events = Vec::new();
    let mut drop_target = None;
    if !view.show_compare {
        state.compare_hidden();
    }
    let order = state.order(view.rows);

    let frame = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(
            1.0,
            if view.active { p.accent } else { p.border },
        ))
        .corner_radius(6)
        .inner_margin(1);
    let available = ui.available_rect_before_wrap();
    let frame_response = frame.show(ui, |ui| {
        // Less the outline and the margin on each side.
        ui.set_min_size(available.size() - Vec2::splat(4.0));
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let cols = columns(width, view.show_compare);

        if view.rows.is_empty() {
            ui.add_space(42.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Label::new(style::muted(view.empty_text, p)).wrap());
            });
            return;
        }

        // The heading row, with sort buttons.
        let (head, _) = ui.allocate_exact_size(Vec2::new(width, HEADER_HEIGHT), Sense::hover());
        ui.painter().rect_filled(
            head,
            egui::CornerRadius {
                nw: 5,
                ne: 5,
                sw: 0,
                se: 0,
            },
            p.surface_2,
        );
        ui.painter().hline(
            head.x_range(),
            head.bottom() - 0.5,
            Stroke::new(1.0, p.border),
        );
        let mut x = head.left();
        let headings = [
            (SortColumn::Favourite, "★", "Favourites first."),
            (SortColumn::Location, "Slot", "Sort by slot."),
            (SortColumn::Name, "Name", "Sort by name."),
            (SortColumn::LayerB, "Layer B", "Sort by Layer B."),
            (SortColumn::Compare, "Compare", "Differences first."),
        ];
        for (i, (column, label, tip)) in headings.into_iter().enumerate() {
            if column == SortColumn::Compare && !view.show_compare {
                continue;
            }
            let cell =
                Rect::from_min_size(Pos2::new(x, head.top()), Vec2::new(cols[i], HEADER_HEIGHT));
            x += cols[i];
            let text = format!("{label}{}", sort_mark(state, column));
            let response = ui
                .interact(
                    cell,
                    ui.scope_id().with((view.id, "sort", i)),
                    Sense::click(),
                )
                .on_hover_text(format!(
                    "{tip} Click again for the other way, a third time for the list order."
                ))
                .on_hover_cursor(CursorIcon::PointingHand);
            let colour = if response.hovered() { p.accent } else { p.text };
            let pad = if i == 0 { (cols[0] - 10.0) / 2.0 } else { PAD };
            ui.painter().with_clip_rect(cell).text(
                Pos2::new(cell.left() + pad, cell.center().y),
                Align2::LEFT_CENTER,
                text,
                style::bold(style::TABLE),
                colour,
            );
            if response.clicked() {
                state.sort_by(column);
            }
        }

        // A different list (another bank, or a new search) starts at the top.
        let first = order.first().map(|&i| view.rows[i].key.clone());
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt((view.id, "rows"))
            .auto_shrink([false, false]);
        if first != state.first_key {
            state.first_key = first;
            state.offset = 0.0;
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        // A list not drawn before has no height to scroll by yet, so that waits a frame.
        if state.viewport <= 0.0 && state.scroll_to.is_some() {
            ui.ctx().request_repaint();
        } else if let Some(target) = state.scroll_to.take() {
            let top = target as f32 * ROW_HEIGHT;
            let bottom = top + ROW_HEIGHT;
            if top < state.offset {
                scroll = scroll.vertical_scroll_offset(top);
            } else if bottom > state.offset + state.viewport - ROW_HEIGHT {
                // With a row to spare, as the list's foot covers a few points of it.
                scroll = scroll.vertical_scroll_offset(bottom + ROW_HEIGHT - state.viewport);
            }
        }

        let pointer = ui.ctx().pointer_latest_pos();
        let modifiers = ui.input(|i| i.modifiers);
        let output = scroll.show_rows(ui, ROW_HEIGHT, order.len(), |ui, range| {
            for position in range {
                let index = order[position];
                let row = &view.rows[index];
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(width, ROW_HEIGHT),
                    if row.id.is_some() {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                );
                // A slot not read can be gone to, but there is nothing in it to act on.
                let marked = state.selected.contains(&row.key);
                let selected = marked && row.id.is_some();
                let hovered =
                    pointer.is_some_and(|pos| rect.contains(pos)) && ui.rect_contains_pointer(rect);
                let painter = ui.painter_at(rect);

                // Drop target under the pointer.
                let mut dropping_here = None;
                if view.dragging.is_some() && hovered {
                    let layer_b_x = rect.left() + cols[0] + cols[1] + cols[2];
                    let zone = match pointer {
                        Some(pos) if pos.x >= layer_b_x && pos.x < layer_b_x + cols[3] => {
                            DropZone::LayerB
                        }
                        _ => DropZone::Row,
                    };
                    let sorted_row_drop = state.is_sorted() && zone == DropZone::Row;
                    if (view.can_drop)(row, zone) && !sorted_row_drop {
                        dropping_here = Some(zone);
                        drop_target = Some(DropTarget::Row(index, zone));
                    }
                }

                let text_colour = if selected {
                    p.on_accent
                } else if row.id.is_none() {
                    p.muted
                } else {
                    p.text
                };
                let on_synth = view.on_synth == Some(row.key.as_str());
                let mut filled = rect;
                if on_synth && marked {
                    filled.min.x += 2.0 * DOT_X;
                }
                if selected {
                    painter.rect_filled(filled, 0.0, p.accent);
                } else if hovered {
                    painter.rect_filled(rect, 0.0, p.hover);
                }

                let y = rect.center().y;
                let mut x = rect.left();
                let cell = |x: f32, w: f32| {
                    Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, ROW_HEIGHT))
                };

                // Star.
                let star_cell = cell(x, cols[0]);
                if on_synth {
                    let dot = Pos2::new(x + DOT_X, y);
                    painter.circle_filled(dot, DOT_RADIUS, p.ok);
                    ui.interact(
                        Rect::from_center_size(dot, Vec2::new(2.0 * DOT_X, 20.0)),
                        ui.scope_id().with((view.id, "on-synth")),
                        Sense::hover(),
                    )
                    .on_hover_text("The program selected on the synth");
                }
                if row.id.is_some() {
                    let star_rect = Rect::from_center_size(
                        star_cell.center() + Vec2::new(4.0, 0.0),
                        Vec2::new(18.0, 20.0),
                    );
                    let star = ui
                        .interact(
                            star_rect,
                            ui.scope_id().with((view.id, "star", &row.key)),
                            Sense::click(),
                        )
                        .on_hover_text(if row.favourite {
                            "Favourite. Click to remove (F)."
                        } else {
                            "Click to mark as a favourite (F)"
                        })
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let (glyph, colour) = match (row.favourite, selected) {
                        (true, true) => ("★", p.on_accent),
                        (true, false) => ("★", p.accent),
                        (false, true) => ("☆", p.on_accent),
                        (false, false) if star.hovered() => ("☆", p.muted),
                        (false, false) => ("☆", p.muted.gamma_multiply(0.45)),
                    };
                    painter.text(
                        star_rect.center(),
                        Align2::CENTER_CENTER,
                        glyph,
                        style::body(style::TABLE),
                        colour,
                    );
                    if star.clicked() {
                        events.push(TableEvent::ToggleFavourite(index));
                    }
                }
                x += cols[0];

                // Slot: muted, so the names lead.
                painter.with_clip_rect(cell(x, cols[1])).text(
                    Pos2::new(x + PAD, y),
                    Align2::LEFT_CENTER,
                    &row.location,
                    style::mono(style::TABLE),
                    if selected { p.on_accent } else { p.muted },
                );
                x += cols[1];

                // Name, tags and duplicates.
                let name_cell = cell(x, cols[2]);
                let name_painter = painter.with_clip_rect(name_cell.intersect(rect));
                if row.id.is_none() {
                    name_painter.text(
                        Pos2::new(x + PAD, y),
                        Align2::LEFT_CENTER,
                        "—",
                        style::body(style::TABLE),
                        text_colour,
                    );
                } else {
                    let mut job = LayoutJob::default();
                    let mark = if selected {
                        Color32::from_white_alpha(77)
                    } else {
                        p.highlight
                    };
                    for (part, matched) in plan::highlight_parts(&row.name, &view.query.terms) {
                        job.append(
                            &part,
                            0.0,
                            TextFormat {
                                font_id: style::body(style::TABLE),
                                color: text_colour,
                                background: if matched { mark } else { Color32::TRANSPARENT },
                                ..Default::default()
                            },
                        );
                    }
                    let galley = ui.fonts_mut(|f| f.layout_job(job));
                    let text_pos = Pos2::new(x + PAD, y - galley.size().y / 2.0);
                    let mut after = text_pos.x + galley.size().x;
                    name_painter.galley(text_pos, galley, text_colour);
                    for tag in &row.tags {
                        let font = style::body(style::TINY);
                        let galley =
                            ui.fonts_mut(|f| f.layout_no_wrap(tag.clone(), font, text_colour));
                        let pill = Rect::from_min_size(
                            Pos2::new(after + 6.0, y - 9.0),
                            Vec2::new(galley.size().x + 12.0, 18.0),
                        );
                        after = pill.right();
                        if pill.left() > name_cell.right() {
                            break;
                        }
                        let tag_response = ui
                            .interact(
                                pill.intersect(name_cell),
                                ui.scope_id().with((view.id, "tag", &row.key, tag)),
                                Sense::click(),
                            )
                            .on_hover_text(format!("Show patches tagged “{tag}”"))
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let matched = view.query.highlights_tag(tag);
                        let (fill, stroke, colour) = if selected {
                            (Color32::TRANSPARENT, p.on_accent, p.on_accent)
                        } else if matched {
                            (p.highlight, p.border, p.text)
                        } else if tag_response.hovered() {
                            (p.surface_2, p.accent, p.text)
                        } else {
                            (p.surface_2, p.border, p.muted)
                        };
                        name_painter.rect(
                            pill,
                            9.0,
                            fill,
                            Stroke::new(1.0, stroke),
                            StrokeKind::Inside,
                        );
                        name_painter.text(
                            pill.center(),
                            Align2::CENTER_CENTER,
                            tag,
                            style::body(style::TINY),
                            colour,
                        );
                        if tag_response.clicked() {
                            events.push(TableEvent::TagClicked(tag.clone()));
                        }
                    }
                    if !row.duplicates.is_empty() {
                        let text = format!("×{}", row.duplicates.len() + 1);
                        let galley = ui.fonts_mut(|f| {
                            f.layout_no_wrap(text.clone(), style::body(style::TINY), p.muted)
                        });
                        let badge = Rect::from_min_size(
                            Pos2::new(after + 6.0, y - 8.0),
                            Vec2::new(galley.size().x + 10.0, 16.0),
                        );
                        if badge.left() < name_cell.right() {
                            let colour = if selected { p.on_accent } else { p.muted };
                            name_painter.rect_stroke(
                                badge,
                                4.0,
                                Stroke::new(1.0, if selected { p.on_accent } else { p.border }),
                                StrokeKind::Inside,
                            );
                            name_painter.text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                text,
                                style::body(style::TINY),
                                colour,
                            );
                            ui.interact(
                                badge.intersect(name_cell),
                                ui.scope_id().with((view.id, "dup", &row.key)),
                                Sense::hover(),
                            )
                            .on_hover_cursor(CursorIcon::Help)
                            .on_hover_text(format!(
                                "The same sound is also at {}",
                                row.duplicates.join(", ")
                            ));
                        }
                    }
                }
                x += cols[2];

                // Layer B.
                // A Layer B named as the patch is shown faintly, so the patches whose Layer B
                // is another sound stand out.
                let layer_b = cell(x, cols[3]);
                let same = layer_b_same(&row.name, &row.layer_b);
                let colour = match (selected, same) {
                    (true, false) => p.on_accent.gamma_multiply(0.8),
                    (true, true) => p.on_accent.gamma_multiply(SAME),
                    (false, false) => p.muted,
                    (false, true) => p.muted.gamma_multiply(SAME),
                };
                painter.with_clip_rect(layer_b).text(
                    Pos2::new(x + PAD, y),
                    Align2::LEFT_CENTER,
                    &row.layer_b,
                    style::body(style::TABLE),
                    if dropping_here == Some(DropZone::LayerB) {
                        p.text
                    } else {
                        colour
                    },
                );
                if dropping_here == Some(DropZone::LayerB) {
                    dashed_rect(&painter, layer_b, p.accent);
                }
                x += cols[3];

                // Compare.
                if view.show_compare
                    && let Some((text, kind)) = &row.compare
                {
                    let colour = match kind {
                        _ if selected => p.on_accent,
                        CompareKind::Same | CompareKind::Renamed => p.ok,
                        CompareKind::Differs => p.danger,
                        _ => p.muted,
                    };
                    painter.with_clip_rect(cell(x, cols[4])).text(
                        Pos2::new(x + PAD, y),
                        Align2::LEFT_CENTER,
                        text,
                        style::body(style::SMALL),
                        colour,
                    );
                }

                if marked && !selected {
                    let stroke = Stroke::new(1.0, p.accent);
                    painter.rect_stroke(filled, 0.0, stroke, StrokeKind::Inside);
                }

                // The keyboard cursor: a frame in the text colour.
                if view.active && state.cursor.as_ref() == Some(&row.key) {
                    painter.rect_stroke(
                        filled,
                        0.0,
                        Stroke::new(2.0, if selected { p.on_accent } else { p.text }),
                        StrokeKind::Inside,
                    );
                }

                // The rows a drop would fill.
                if let Some(DropTarget::Row(target, DropZone::Row)) = drop_target
                    && let Some(drag) = &view.dragging
                {
                    let start = order
                        .iter()
                        .position(|&i| i == target)
                        .unwrap_or(usize::MAX);
                    if position >= start && position < start + drag.count {
                        dashed_rect(&painter, rect, p.accent);
                    }
                }

                // Mouse.
                if response.is_pointer_button_down_on() || response.secondary_clicked() {
                    events.push(TableEvent::Focus);
                }
                if response.double_clicked() && row.id.is_some() {
                    events.push(TableEvent::Activate(index));
                } else if response.clicked() {
                    state.click(view.rows, &order, position, modifiers);
                    if row.id.is_some() && modifiers.is_none() {
                        events.push(TableEvent::Pick(index));
                    }
                }
                if response.secondary_clicked() && row.id.is_some() {
                    if !selected {
                        state.selected = vec![row.key.clone()];
                        state.anchor = Some(position);
                    }
                    state.cursor = Some(row.key.clone());
                    if let Some(pos) = response.interact_pointer_pos() {
                        events.push(TableEvent::ContextMenu(pos));
                    }
                }
                if response.drag_started() && row.id.is_some() {
                    if !selected {
                        state.selected = vec![row.key.clone()];
                        state.anchor = Some(position);
                    }
                    state.cursor = Some(row.key.clone());
                    let ids = order
                        .iter()
                        .map(|&i| &view.rows[i])
                        .filter(|r| state.selected.contains(&r.key))
                        .filter_map(|r| r.id)
                        .collect();
                    events.push(TableEvent::DragStart(ids));
                }
            }
        });
        state.viewport = output.inner_rect.height();
        state.offset = output.state.clamped_offset().y;
    });

    // Below the last row, or in an empty table: drops go to the end of the list.
    let rect = frame_response.response.rect;
    if view.drop_at_end
        && drop_target.is_none()
        && let Some(drag) = &view.dragging
        && !(state.is_sorted() && drag.from_here)
        && ui.rect_contains_pointer(rect)
    {
        let pointer_y = ui.ctx().pointer_latest_pos().map_or(0.0, |p| p.y);
        let rows_end =
            rect.top() + 1.0 + HEADER_HEIGHT + order.len() as f32 * ROW_HEIGHT - state.offset;
        if view.rows.is_empty() || pointer_y > rows_end {
            drop_target = Some(DropTarget::End);
            let line = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.bottom() - 4.0),
                Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
            );
            ui.painter().rect_filled(line, 0.0, p.accent);
        }
    }
    if ui.rect_contains_pointer(rect) && ui.input(|i| i.pointer.any_pressed()) {
        events.push(TableEvent::Focus);
    }

    TableOutput {
        events,
        drop_target,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_to_a_slot_read_or_not() {
        let rows = [
            row("U1:01", "A", true),
            row("U1:02", "", false),
            row("U1:03", "C", true),
        ];
        let mut state = TableState::default();
        state.select(vec!["U1:01".into(), "U1:03".into()]);
        state.go_to(&rows, "U1:02");
        assert_eq!(state.selected, ["U1:02"]);
        assert_eq!(state.scroll_to, Some(1));
        // The arrow keys carry on from there.
        state.go_to(&rows, "U1:03");
        assert!(state.move_cursor(&rows, Move::By(-1), false));
        assert_eq!(state.selected, ["U1:01"]);
        // A row a search hides: nothing to scroll to.
        state.go_to(&rows, "U2:05");
        assert_eq!(state.selected, ["U2:05"]);
        assert_eq!(state.scroll_to, None);
    }

    #[test]
    fn layer_b_named_as_the_patch() {
        assert!(layer_b_same("Velvet Sweep", "Velvet Sweep"));
        assert!(layer_b_same("Velvet Sweep ", " velvet sweep"));
        assert!(!layer_b_same("Velvet Sweep", "Basic Program B"));
        assert!(!layer_b_same("", ""));
    }

    fn row(key: &str, name: &str, read: bool) -> Row {
        Row {
            key: key.into(),
            location: key.into(),
            name: name.into(),
            layer_b: String::new(),
            id: read.then_some(1),
            tags: vec![],
            favourite: false,
            compare: None,
            duplicates: vec![],
        }
    }

    #[test]
    fn its_outline_fits_where_it_is_put() {
        let palette = Palette::built_in("system", true).unwrap();
        let query = Query::default();
        for rows in [vec![], vec![row("U1:01", "A", true)]] {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let space = ui.available_rect_before_wrap();
                let view = TableView {
                    id: "test",
                    rows: &rows,
                    on_synth: None,
                    active: true,
                    show_compare: false,
                    query: &query,
                    empty_text: "",
                    dragging: None,
                    can_drop: &|_, _| false,
                    drop_at_end: false,
                    palette: &palette,
                };
                show(ui, &mut TableState::default(), view);
                let used = ui.min_rect();
                assert!(space.contains_rect(used), "{used} is outside {space}");
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn a_dot_marks_the_slot_the_synth_is_on() {
        let rows = [
            row("U1:01", "A", true),
            row("U1:02", "", false),
            row("U1:03", "C", true),
        ];
        let palette = Palette::built_in("system", true).unwrap();
        let query = Query::default();
        let dots = |on_synth: Option<&str>| {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let view = TableView {
                    id: "test",
                    rows: &rows,
                    on_synth,
                    active: true,
                    show_compare: false,
                    query: &query,
                    empty_text: "",
                    dragging: None,
                    can_drop: &|_, _| false,
                    drop_at_end: false,
                    palette: &palette,
                };
                show(ui, &mut TableState::default(), view);
            });
            output.textures_delta.clear();
            let circles = output.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Circle(c) => Some(c.center.y),
                _ => None,
            });
            circles.collect::<Vec<_>>()
        };
        assert!(dots(None).is_empty());
        // In another bank.
        assert!(dots(Some("U2:01")).is_empty());
        // Read or not, and each at its own row.
        let places = ["U1:01", "U1:02", "U1:03"].map(|slot| dots(Some(slot)));
        assert!(places.iter().all(|dots| dots.len() == 1));
        assert!(places[0][0] < places[1][0] && places[1][0] < places[2][0]);
    }

    #[test]
    fn the_dot_stays_clear_of_a_selected_row() {
        let rows = [row("U1:01", "A", true), row("U1:02", "B", true)];
        let palette = Palette::built_in("system", true).unwrap();
        let query = Query::default();
        for on_synth in ["U1:01", "U1:02"] {
            let mut state = TableState::default();
            state.select(vec!["U1:01".into()]);
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let view = TableView {
                    id: "test",
                    rows: &rows,
                    on_synth: Some(on_synth),
                    active: true,
                    show_compare: false,
                    query: &query,
                    empty_text: "",
                    dragging: None,
                    can_drop: &|_, _| false,
                    drop_at_end: false,
                    palette: &palette,
                };
                show(ui, &mut state, view);
            });
            output.textures_delta.clear();
            let shapes = || output.shapes.iter().map(|s| &s.shape);
            let dot = shapes()
                .find_map(|s| match s {
                    Shape::Circle(c) => Some(*c),
                    _ => None,
                })
                .unwrap();
            let selected = shapes()
                .find_map(|s| match s {
                    Shape::Rect(r) if r.fill == palette.accent => Some(r.rect),
                    _ => None,
                })
                .unwrap();
            assert_eq!(dot.fill, palette.ok);
            assert!(
                !selected.intersects(dot.visual_bounding_rect()),
                "{on_synth}"
            );
        }
    }

    #[test]
    fn cursor_skips_unread_rows_and_stops_at_the_ends() {
        let rows = vec![
            row("U1:01", "A", true),
            row("U1:02", "", false),
            row("U1:03", "C", true),
        ];
        let mut state = TableState::default();
        assert!(state.move_cursor(&rows, Move::By(1), false));
        assert_eq!(state.selected, ["U1:01"]);
        assert!(state.move_cursor(&rows, Move::By(1), false));
        assert_eq!(state.selected, ["U1:03"]);
        assert!(!state.move_cursor(&rows, Move::By(1), false));
        assert!(state.move_cursor(&rows, Move::First, true));
        assert_eq!(state.selected, ["U1:01", "U1:03"]);
    }

    #[test]
    fn sorting_keeps_unread_rows_last_and_cycles() {
        let rows = vec![
            row("U1:01", "b", true),
            row("U1:02", "", false),
            row("U1:03", "A", true),
        ];
        let mut state = TableState::default();
        state.sort_by(SortColumn::Name);
        assert_eq!(state.order(&rows), [2, 0, 1]);
        state.sort_by(SortColumn::Name);
        assert_eq!(state.order(&rows), [0, 2, 1]);
        state.sort_by(SortColumn::Name);
        assert_eq!(state.order(&rows), [0, 1, 2]);
        assert!(!state.is_sorted());
    }
}
