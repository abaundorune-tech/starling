//! A server's dialogs bound to the game (`ClientCommonPacketListenerImpl.
//! showDialog` and `clearDialog`, `DialogScreen`, its `WarningScreen` and the
//! `WaitingForResponseScreen`): the screen over whatever is open (the
//! connecting screen in configuration), its inputs, and the actions its
//! buttons send back.
use super::Game;
use super::remote_chat::Behind;
use horizon_client::{
    Result,
    clipboard::EditShortcut,
    confirm_screen::Confirm,
    dialog::{Action, AfterAction, Body, Click, Control, Dialog, InputValue, Kind},
    dialog_screen::{BOX, Layout, Part, WARNING_SPRITES, text_height, waiting_button},
    font::Font,
    hud::{HudBatch, rgba},
    multiline_edit::MultiLineEdit,
    text::{ClickEvent, Text},
    ui,
    widgets::{self, ScreenInfo},
};
use horizon_core::nbt::Tag;
use std::time::Instant;
use winit::keyboard::KeyCode;

/// An open `DialogScreen`.
struct Open {
    dialog: Dialog,
    values: Vec<InputValue>,
    /// The box of each text input.
    fields: Vec<Option<Field>>,
    focus: Option<usize>,
    scroll: ui::Scroll,
    /// The game's own (`show_local_dialog`): no "sent by the server" warning, and its
    /// `starling:` actions stay in the game.
    local: bool,
    /// The number range input whose slider is held.
    dragging: Option<usize>,
    /// The multiline input the pointer is selecting in.
    selecting: Option<usize>,
}

/// A dialog a clicked command closed, kept for its confirmation's no.
pub(super) struct ClosedDialog(Box<Open>);

/// A text input's control: `EditBox`, or `MultiLineEditBox` for a multiline one.
enum Field {
    Line(ui::EditBox),
    Multi(Box<MultiLineEdit>),
}
impl Field {
    fn value(&self) -> String {
        match self {
            Self::Line(edit) => edit.value.clone(),
            Self::Multi(edit) => edit.value(),
        }
    }
    fn insert_text(&mut self, font: &Font, text: &str) {
        match self {
            Self::Line(edit) => edit.insert_text(text),
            Self::Multi(edit) => edit.insert_text(font, text),
        }
    }
    fn key(&mut self, font: &Font, key: KeyCode, ctrl: bool, shift: bool) -> bool {
        match self {
            Self::Line(edit) => edit.key(key, ctrl, shift),
            Self::Multi(edit) => edit.key(font, key, ctrl, shift),
        }
    }
    fn shortcut(
        &mut self,
        font: &Font,
        shortcut: EditShortcut,
        clipboard: &mut dyn horizon_client::clipboard::Clipboard,
    ) {
        match self {
            Self::Line(edit) => {
                edit.shortcut(shortcut, clipboard);
            }
            Self::Multi(edit) => {
                edit.shortcut(font, shortcut, clipboard);
            }
        }
    }
}

/// The focused text input, as the keyboard's editor on Android mirrors it
/// (touch/text_mirror.rs).
pub(super) struct TypedInput {
    /// Which of the dialog's inputs.
    pub(super) index: usize,
    pub(super) value: String,
    /// The cursor and the selection's other end, in characters; None for a
    /// multiline box, which the editor types into at its end.
    pub(super) selection: Option<(usize, usize)>,
    /// The most characters it takes.
    pub(super) max: usize,
    pub(super) multiline: bool,
}

/// The dialog screens a server can open.
#[derive(Default)]
pub(super) struct DialogState {
    open: Option<Open>,
    /// `WaitingForResponseScreen`, since when.
    waiting: Option<Instant>,
    /// `DialogScreen.WarningScreen`, over the dialog.
    warning: bool,
}

impl DialogState {
    /// `Minecraft.pause` over these screens: `DialogScreen.isPauseScreen` is
    /// the dialog's own `pause` (`CommonDialogData.pause`, true by default),
    /// `WaitingForResponseScreen` overrides it false, and the warning above
    /// the dialog is a `ConfirmScreen`, which inherits `Screen`'s true.
    pub(super) fn pauses_world(&self) -> bool {
        if self.warning {
            return true;
        }
        if self.waiting.is_some() {
            return false;
        }
        self.open.as_ref().is_some_and(|open| open.dialog.pause)
    }
}

/// `CycleButton.cycleValue`: the next option (`delta` 1) or the one before
/// it, wrapping.
fn cycle(open: &mut Open, input: usize, delta: i32) {
    let Control::SingleOption { options, .. } = &open.dialog.inputs[input].control else {
        return;
    };
    if let Some(InputValue::Option(i)) = open.values.get_mut(input) {
        *i = (*i as i32 + delta).rem_euclid(options.len().max(1) as i32) as usize;
    }
}

fn warning_texts() -> (Text, Text, [Text; 2]) {
    let t = |key: &str| Text::translate(key, &[]);
    (
        t("menu.custom_screen_info.title"),
        t("menu.custom_screen_info.contents"),
        [t("menu.disconnect"), t("gui.back")],
    )
}

fn multiaccount_action_id(button: &horizon_client::dialog::Button) -> Option<&str> {
    match &button.action {
        Some(Action::Static(Click::Custom { id, .. })) | Some(Action::Custom { id, .. }) => Some(id.as_str()),
        _ => None,
    }
}

/// Local account dashboard. In narrow views the account card has a back button
/// instead of repeating the whole account list above every control. Rectangles
/// are in GUI coordinates and shared by drawing, hit testing and touch scrolling.
fn multiaccount_dashboard_layout(dialog: &Dialog, font: &Font, (w, h): (f32, f32)) -> Option<(Layout, Option<[f32; 4]>)> {
    if w < 200.0 { return None; }
    let Kind::MultiAction { actions, exit: Some(_), .. } = &dialog.kind else { return None; };
    let id = multiaccount_action_id;
    let is_selector = |button: &horizon_client::dialog::Button| matches!(id(button),
        Some("starling:multiaccount_select" | "starling:multiaccount_account"));
    let card = actions.iter().any(|button| id(button) == Some("starling:multiaccount_select"));
    let list = actions.iter().any(|button| id(button) == Some("starling:multiaccount_add"));
    if !card && !list { return None; }
    let panel_w = (w - 16.0).min(720.0);
    let wide = w >= 430.0 && actions.iter().any(is_selector);
    let left_w = if wide { (panel_w * 0.30).clamp(145.0, 190.0) } else { panel_w };
    let x = (w - panel_w) / 2.0;
    let right_x = if wide { x + left_w + 12.0 } else { x };
    let right_w = if wide { panel_w - left_w - 12.0 } else { panel_w };
    let mut body = Vec::new();
    let mut left_y = 8.0;
    let mut y = 8.0;
    let gap = 6.0;
    let row_h = 30.0;
    let stride = row_h + gap;

    // Landscape: a persistent list at the side. Portrait card: use Back to
    // select another account, so the current controls remain within reach.
    if wide {
        for (index, _) in actions.iter().enumerate().filter(|(_, button)| is_selector(button)) {
            body.push(Part::Button { index, rect: [x + 4.0, left_y, left_w - 8.0, row_h] });
            left_y += stride;
        }
    }

    // Back and create are intentionally first, never buried below the inventory.
    let top_id = if card { "starling:multiaccount_page" } else { "starling:multiaccount_add" };
    if let Some(index) = actions.iter().position(|button| id(button) == Some(top_id)) {
        body.push(Part::Button { index, rect: [right_x + 4.0, y, right_w - 8.0, row_h] });
        y += stride + 2.0;
    }

    // On phones use full-width rows: long account names and status can wrap.
    if list && !wide {
        for (index, _) in actions.iter().enumerate().filter(|(_, button)| is_selector(button)) {
            body.push(Part::Button { index, rect: [right_x + 4.0, y, right_w - 8.0, row_h] });
            y += stride;
        }
        if actions.iter().any(is_selector) { y += 4.0; }
    }

    // Put status and errors before the controls, but the inventory caption and
    // grid after them. The caption is the final message immediately before slots.
    let first_item = dialog.body.iter().position(|item| matches!(item, Body::Item { .. }));
    let inventory_caption = first_item.and_then(|i| i.checked_sub(1)).filter(|i| matches!(dialog.body[*i], Body::Message { .. }));
    for (index, item) in dialog.body.iter().enumerate() {
        if Some(index) == inventory_caption || first_item.is_some_and(|i| index >= i) { continue; }
        if let Body::Message { contents, .. } = item {
            for (line, _) in font.split_lines(contents, right_w - 16.0) {
                body.push(Part::Line(line, right_x + 8.0, y));
                y += 9.0;
            }
            y += 6.0;
        }
    }

    let inline_send = actions.iter().position(|button| id(button) == Some("starling:multiaccount_send_inline"));
    let primary = |button: &horizon_client::dialog::Button| matches!(id(button), Some(
        "starling:multiaccount_target" | "starling:multiaccount_start" | "starling:multiaccount_view" |
        "starling:multiaccount_follow" | "starling:multiaccount_mirror" |
        "starling:multiaccount_follow_stop" | "starling:multiaccount_stop"));
    let columns = if right_w >= 240.0 { 2 } else { 1 };
    let button_w = (right_w - 8.0 - gap * (columns - 1) as f32) / columns as f32;
    let mut n = 0usize;
    for (index, _) in actions.iter().enumerate().filter(|(_, button)| primary(button)) {
        let col = n % columns;
        let row = n / columns;
        body.push(Part::Button { index, rect: [right_x + 4.0 + col as f32 * (button_w + gap), y + row as f32 * stride, button_w, row_h] });
        n += 1;
    }
    if n > 0 { y += n.div_ceil(columns) as f32 * stride + 4.0; }
    if !dialog.inputs.is_empty() && let Some(index) = inline_send {
        body.push(Part::Line(Text::translate("starling.multiaccount.message_label", &[]), right_x + 4.0, y));
        y += 13.0;
        let send_w = 72.0;
        let width = right_w - send_w - 14.0;
        body.push(Part::Field { input: 0, rect: [right_x + 4.0, y, width, row_h] });
        body.push(Part::Button { index, rect: [right_x + 10.0 + width, y, send_w, row_h] });
        y += stride + 4.0;
    }
    let camera = first_item.map(|_| {
        let width = (right_w - 16.0).min(320.0);
        let rect = [right_x + (right_w - width) / 2.0, y, width, width * 9.0 / 16.0];
        y += rect[3] + 10.0;
        rect
    });
    if let Some(index) = inventory_caption && let Body::Message { contents, .. } = &dialog.body[index] {
        for (line, _) in font.split_lines(contents, right_w - 16.0) {
            body.push(Part::Line(line, right_x + 8.0, y));
            y += 9.0;
        }
        y += 6.0;
    }
    let mut item_count = 0usize;
    for (index, item) in dialog.body.iter().enumerate() {
        if !matches!(item, Body::Item { .. }) { continue; }
        let col = item_count % 9;
        let row = item_count / 9;
        let grid_x = right_x + ((right_w - 162.0) / 2.0).max(4.0);
        body.push(Part::Item { body: index, rect: [grid_x + col as f32 * 18.0, y + row as f32 * 18.0, 18.0, 18.0] });
        item_count += 1;
        if item_count == 36 { y += 4.0 * 18.0 + 10.0; }
    }
    if let Some(first) = first_item {
        for item in dialog.body.iter().skip(first) {
            if let Body::Message { contents, .. } = item {
                for (line, _) in font.split_lines(contents, right_w - 16.0) {
                    body.push(Part::Line(line, right_x + 8.0, y));
                    y += 9.0;
                }
                y += 6.0;
            }
        }
    }
    n = 0;
    for (index, _) in actions.iter().enumerate().filter(|(index, button)|
        !is_selector(button) && !primary(button) && id(button) != Some(top_id) && Some(*index) != inline_send)
    {
        let col = n % columns;
        let row = n / columns;
        body.push(Part::Button { index, rect: [right_x + 4.0 + col as f32 * (button_w + gap), y + row as f32 * stride, button_w, row_h] });
        n += 1;
    }
    y += n.div_ceil(columns) as f32 * stride + 8.0;
    let mut layout = Layout::new(dialog, font, (w, h));
    layout.area = [x, 33.0, panel_w, (h - 66.0).max(0.0)];
    layout.content = left_y.max(y);
    layout.body = body;
    Some((layout, camera))
}

impl Game<'_> {
    /// Replace the live dashboard model without losing the text editor or scroll position.
    pub(super) fn replace_multiaccount_dialog(&mut self, dialog: Dialog) -> bool {
        let Some(open) = self.dialogs.open.as_mut().filter(|open| open.local) else { return false };
        if open.dialog.inputs.len() != dialog.inputs.len()
            || open.dialog.inputs.iter().zip(&dialog.inputs).any(|(a, b)| a.key != b.key) { return false; }
        open.dialog = dialog;
        true
    }

    pub(super) fn local_multiaccount_list_open(&self) -> bool {
        self.dialogs.open.as_ref().is_some_and(|open| open.local && open.dialog.buttons().iter().any(|button| matches!(
            &button.action, Some(Action::Static(Click::Custom { id, .. })) if id == "starling:multiaccount_add"
        )))
    }

    /// A swipe beginning on a local dashboard button must scroll, not press it.
    pub(super) fn multiaccount_button_at(&self, cursor: (f32, f32)) -> bool {
        let Some(open) = self.dialogs.open.as_ref().filter(|open| open.local) else { return false };
        let Some((layout, _)) = multiaccount_dashboard_layout(&open.dialog, &self.gui.atlas.font, self.gui_size()) else { return false };
        let [_, top, _, height] = layout.area;
        if cursor.1 < top || cursor.1 >= top + height { return false; }
        let hit = layout.placed(open.scroll.amount).any(|(part, clipped)| clipped && matches!(
            part, Part::Button { rect: [x, y, w, h], .. } if ui::hovered(cursor, x, y, w, h)
        ));
        hit
    }

    /// Whether a dialog screen takes the input.
    pub(super) fn dialog_open(&self) -> bool {
        let d = &self.dialogs;
        d.open.is_some() || d.waiting.is_some() || d.warning
    }
    /// Only a locally created account card can keep a background camera alive.
    pub(super) fn local_multiaccount_card_open(&self) -> bool {
        self.dialogs.open.as_ref().is_some_and(|open| open.local && open.dialog.buttons().iter().any(|button| matches!(
            &button.action,
            Some(Action::Static(Click::Custom { id, .. })) if id == "starling:multiaccount_select"
        )))
    }
    /// Close a local packet-decision screen when its connection or ticket was
    /// invalidated. Otherwise a non-escapable stale prompt would trap input.
    pub(super) fn close_stale_verification_dialog(&mut self, current: Option<(u64, u64)>) {
        let shown = self
            .dialogs
            .open
            .as_ref()
            .filter(|o| o.local)
            .and_then(|open| {
                open.dialog.buttons().into_iter().find_map(|button| {
                    let (id, payload) = match button.action.as_ref()? {
                        Action::Static(Click::Custom { id, payload }) => (id, payload.as_ref()),
                        Action::Custom { id, additions } => (id, additions.as_ref()),
                        _ => return None,
                    };
                    if !id.starts_with("starling:verification_")
                        || id.starts_with("starling:verification_history_")
                    {
                        return None;
                    }
                    let number = |key: &str| match payload?.get(key)? {
                        Tag::String(s) => s.to_string().ok()?.parse::<u64>().ok(),
                        _ => None,
                    };
                    Some((number("session"), number("ticket")))
                })
            });
        if let Some((session, ticket)) = shown
            && session.zip(ticket) != current
        {
            self.clear_dialog();
        }
    }
    /// What tells one dialog screen from another for a controller's focus: a new dialog is a
    /// new screen, and so are the warning and waiting screens.
    pub(super) fn dialog_screen_key(&self) -> (bool, bool, Option<String>) {
        let d = &self.dialogs;
        (
            d.warning,
            d.waiting.is_some(),
            d.open.as_ref().map(|o| o.dialog.title.plain()),
        )
    }
    /// The warning icon in the dialog's corner, while the dialog itself shows.
    pub(super) fn dialog_warning_icon(&self) -> Option<[f32; 4]> {
        let d = &self.dialogs;
        if d.warning || d.waiting.is_some() {
            return None;
        }
        self.dialog_layout().map(|layout| layout.warning)
    }
    /// The dialog itself shows, with a text input to start on.
    pub(super) fn dialog_starts_typing(&self) -> bool {
        !self.dialogs.warning && self.dialogs.waiting.is_none() && self.dialog_has_text_field()
    }
    /// The dialog's focus is a text input of many lines, where Enter is a new line.
    pub(super) fn dialog_typing_lines(&self) -> bool {
        self.dialogs.open.as_ref().is_some_and(|o| {
            let field = o.focus.and_then(|f| o.fields.get(f));
            matches!(field, Some(Some(Field::Multi(_))))
        })
    }
    /// Whether the dialog's focus is one of its text inputs, which takes the
    /// keys.
    pub(super) fn dialog_typing(&self) -> bool {
        let d = &self.dialogs;
        !d.warning
            && d.waiting.is_none()
            && d.open.as_ref().is_some_and(|o| {
                o.focus
                    .and_then(|f| o.fields.get(f))
                    .is_some_and(Option::is_some)
            })
    }

    /// The text input that has the focus, for the keyboard's editor.
    pub(super) fn dialog_input(&self) -> Option<TypedInput> {
        if !self.dialog_typing() {
            return None;
        }
        let open = self.dialogs.open.as_ref()?;
        let index = open.focus?;
        Some(match open.fields.get(index)?.as_ref()? {
            Field::Line(edit) => TypedInput {
                index,
                value: edit.value.clone(),
                selection: Some((edit.cursor, edit.highlight)),
                max: edit.max_length,
                multiline: false,
            },
            Field::Multi(edit) => {
                let Control::Text { max_length, .. } = &open.dialog.inputs.get(index)?.control
                else {
                    return None;
                };
                TypedInput {
                    index,
                    value: edit.value(),
                    selection: None,
                    max: (*max_length).max(0) as usize,
                    multiline: true,
                }
            }
        })
    }

    /// The focused text input's box when it takes one line.
    pub(super) fn dialog_input_box(&mut self) -> Option<&mut ui::EditBox> {
        let open = self.dialogs.open.as_mut()?;
        match open.fields.get_mut(open.focus?)? {
            Some(Field::Line(edit)) => Some(edit),
            _ => None,
        }
    }

    /// The keyboard's editor's text on the focused multiline input, which it
    /// types into at its end: back to where the two texts part, then the
    /// rest typed, through the box's own filter and limits.
    pub(super) fn dialog_multiline_set(&mut self, text: &str) {
        let font = &self.gui.atlas.font;
        let Some(open) = self.dialogs.open.as_mut() else {
            return;
        };
        let Some(Some(Field::Multi(edit))) = open.focus.and_then(|f| open.fields.get_mut(f)) else {
            return;
        };
        let value = edit.value();
        let same = value
            .chars()
            .zip(text.chars())
            .take_while(|(a, b)| a == b)
            .count();
        // Ctrl+End: the cursor at the end, nothing selected.
        edit.key(font, KeyCode::End, true, false);
        let gone = value.chars().count() - same;
        if gone > 0 {
            edit.delete_text(font, -(gone as isize));
        }
        let rest: String = text.chars().skip(same).collect();
        edit.insert_text(font, &rest);
    }

    /// `showDialog`: the dialog replaces an open one (and a waiting screen);
    /// under the warning screen, it is what Back returns to.
    pub(super) fn show_dialog(&mut self, tag: &Tag) {
        let Some(mut dialog) = Dialog::parse(tag) else {
            log::warn!("Horizon: failed to show dialog for data {tag:?}");
            return;
        };
        if let Kind::DialogList { dialogs, .. } = &dialog.kind {
            let entries = self.remote.as_ref().map(|r| {
                let list = r.registries.registries.get("minecraft:dialog");
                let by_id = |id: &str| {
                    let name = if id.contains(':') {
                        id.to_owned()
                    } else {
                        format!("minecraft:{id}")
                    };
                    list?.iter().find(|(n, _)| *n == name)?.1.clone()
                };
                let by_tag = |name: &str| {
                    let name = if name.contains(':') {
                        name.to_owned()
                    } else {
                        format!("minecraft:{name}")
                    };
                    let ids = r
                        .registries
                        .tag("minecraft:dialog", &name)
                        .into_iter()
                        .flatten();
                    ids.filter_map(|&i| list?.get(usize::try_from(i).ok()?)?.1.clone())
                        .collect()
                };
                Dialog::list_entries(dialogs, &by_tag, &by_id)
            });
            dialog.set_list(&entries.unwrap_or_default());
        }
        self.open_dialog(dialog);
    }

    /// The parsed dialog's screen, its inputs at their initial values.
    fn open_dialog(&mut self, dialog: Dialog) {
        // Only the account details screen needs a background inventory snapshot.
        // Forms, server dialogs and the account list must not keep it alive.
        let account_details = dialog.buttons().iter().any(|button| matches!(
            &button.action,
            Some(Action::Static(Click::Custom { id, .. })) if id == "starling:multiaccount_select"
        ));
        if !account_details {
            self.multiaccount.dashboard_key = None;
            self.multiaccount.camera = None;
            self.multiaccount.camera_failed = None;
        }
        let values = dialog.inputs.iter().map(|i| i.control.initial()).collect();
        let font = &self.gui.atlas.font;
        let fields = dialog
            .inputs
            .iter()
            .map(|i| match &i.control {
                Control::Text {
                    width,
                    initial,
                    max_length,
                    multiline: Some((max_lines, _)),
                    ..
                } => {
                    // TextInputHandler: the `MultiLineEditBox` with its limits.
                    let height = text_height(Some((*max_lines, None)));
                    let height = match &i.control {
                        Control::Text {
                            multiline: Some((_, Some(h))),
                            ..
                        } => *h as f32,
                        _ => height,
                    };
                    let mut edit = MultiLineEdit::new(font, 0.0, 0.0, *width as f32, height);
                    edit.set_character_limit((*max_length).max(0) as usize);
                    if let Some(lines) = max_lines {
                        edit.set_line_limit((*lines).max(0) as usize);
                    }
                    edit.set_value(font, initial);
                    Some(Field::Multi(Box::new(edit)))
                }
                Control::Text {
                    width,
                    initial,
                    max_length,
                    ..
                } => {
                    let mut edit = ui::EditBox::new(0.0, 0.0, *width as f32, 20.0);
                    edit.max_length = (*max_length).max(1) as usize;
                    edit.set_value(initial);
                    edit.focused = false;
                    Some(Field::Line(edit))
                }
                _ => None,
            })
            .collect();
        self.open_screen_overlay("dialog", |game| {
            game.dialogs.open = Some(Open {
                dialog,
                values,
                fields,
                focus: None,
                scroll: ui::Scroll::default(),
                local: false,
                dragging: None,
                selecting: None,
            });
            game.dialogs.waiting = None;
            game.keys.clear();
            game.physical_keys.clear();
            game.left = false;
            game.right = false;
            game.capture(false);
        });
    }

    /// Open a constructed local dialog without exposing its actions to a server.
    pub(super) fn show_local_parsed_dialog(&mut self, dialog: Dialog) {
        self.open_dialog(dialog);
        if let Some(open) = self.dialogs.open.as_mut() {
            open.local = true;
        }
    }

    /// A dialog the game itself shows, in the server dialogs' look.
    pub(super) fn show_local_dialog(&mut self, tag: &Tag) {
        self.show_dialog(tag);
        if let Some(open) = self.dialogs.open.as_mut() {
            open.local = true;
        }
    }

    /// `clearDialog`: the dialog closes (under the warning screen, Back then
    /// returns to what was open before it).
    pub(super) fn clear_dialog(&mut self) {
        if self.dialogs.open.take().is_some() && !self.dialog_open() {
            self.dialog_closed();
        }
    }

    /// Every dialog screen goes (a disconnect, or the level loading screen).
    pub(super) fn close_dialogs(&mut self) {
        self.dialogs = DialogState::default();
        self.multiaccount.dashboard_key = None;
        self.multiaccount.camera = None;
        self.multiaccount.camera_failed = None;
    }

    fn dialog_closed(&mut self) {
        self.multiaccount.dashboard_key = None;
        self.multiaccount.camera = None;
        self.multiaccount.camera_failed = None;
        if self.player.is_some() && self.screen == super::Screen::Playing && self.title.is_none() {
            self.capture(true);
        }
    }

    /// The input values as the controls hold them now.
    fn dialog_values(open: &mut Open) {
        for (value, field) in open.values.iter_mut().zip(&open.fields) {
            if let Some(f) = field {
                *value = InputValue::Text(f.value());
            }
        }
    }

    /// The confirmation's no: the dialog again, with what was typed in it.
    pub(super) fn reopen_dialog(&mut self, dialog: ClosedDialog) {
        self.open_screen_overlay("dialog", |game| {
            game.dialogs.open = Some(*dialog.0);
            game.dialogs.waiting = None;
        });
    }

    /// `DialogScreen.runAction`: the click event, then the screen the dialog's
    /// `after_action` leaves.
    fn run_dialog_action(&mut self, click: Option<Click>, after: AfterAction) -> Result<()> {
        // Local state controls and chat stay on the card; navigation still closes or changes it.
        let inline = matches!(&click, Some(Click::Custom { id, .. }) if id == "starling:multiaccount_send_inline");
        let local = self.dialogs.open.as_ref().is_some_and(|open| open.local);
        let keep_open = local && matches!(&click, Some(Click::Custom { id, .. }) if super::split::movement_toggle::stays_open(id));
        let before = self.multiaccount.commands.len();
        let after = if keep_open { AfterAction::None } else { after };
        // defaultHandleClickEvent: an open_url never sets the screen itself, so
        // the dialog stays unless the confirmation takes over (Web Links off,
        // or Prompt on Links off, opens nothing or the browser behind it).
        if let Some(Click::OpenUrl(url)) = &click
            && !(self.settings.chat_links && self.settings.chat_links_prompt)
        {
            if self.settings.chat_links {
                super::packs::open_uri(url);
            }
            return Ok(());
        }
        // openSendConfirmationWindow's `currentScreen`: a command that asks
        // first still has this dialog to go back to.
        let closing = match (&click, &after) {
            (Some(Click::RunCommand(_)), AfterAction::Close | AfterAction::WaitForResponse) => {
                self.dialogs.open.take()
            }
            _ => None,
        };
        let local = self.dialogs.open.as_ref().is_some_and(|open| open.local);
        match after {
            AfterAction::None => {}
            AfterAction::Close => self.dialogs.open = None,
            AfterAction::WaitForResponse => {
                self.dialogs.open = None;
                self.dialogs.waiting = Some(Instant::now());
            }
        }
        match click {
            Some(Click::Custom { id, payload }) if id.starts_with("starling:multiaccount_") => {
                if local {
                    self.multiaccount_dialog_click(&id, payload.as_ref());
                } else {
                    log::warn!("A server dialog attempted a local multi-account action");
                }
            }
            Some(Click::Custom { id, payload }) if id.starts_with("starling:verification_") => {
                if local {
                    self.verification_dialog_click(&id, payload.as_ref());
                } else {
                    log::warn!("A server dialog attempted a local verification action");
                }
            }
            Some(Click::Custom { id, payload }) if id.starts_with("starling:") => {
                self.starling_dialog_click(&id, payload.as_ref());
            }
            Some(Click::Custom { id, payload }) => {
                if let Some(r) = &self.remote {
                    r.session.send_custom_click(&id, payload);
                }
            }
            Some(Click::RunCommand(command)) => {
                // In configuration there is nothing to run it (vanilla warns).
                if self.player.is_some() {
                    self.send_unattended_command(&command);
                    if let Some(open) = closing {
                        self.command_prompt_returns_to(Behind::Dialog(ClosedDialog(Box::new(
                            open,
                        ))));
                    }
                } else {
                    log::warn!(
                        "Horizon: commands are not supported in configuration, trying to run '{command}'"
                    );
                }
            }
            Some(Click::ShowDialog(dialog)) => self.show_dialog_ref(&dialog),
            Some(Click::CopyToClipboard(value)) => {
                use horizon_client::clipboard::Clipboard;
                self.clipboard.set(&value);
            }
            // ConfirmLinkScreen over the screen the dialog leaves.
            Some(Click::OpenUrl(url)) => self.click_url(url),
            // defaultHandleClickEvent: `activeScreen.insertText(command, true)`.
            // Only the chat screen (opened under the dialog) takes text.
            Some(Click::SuggestCommand(command)) => {
                if !self.dialog_open() && self.ui.chat_screen.is_some() {
                    let m = horizon_client::screen_draw::Measure(&self.gui.atlas.font);
                    let c = horizon_client::chat::Commands {
                        dispatcher: super::chat::chat_tree(&self.remote),
                        registries: &self.ui.registries,
                    };
                    if let Some(screen) = self.ui.chat_screen.as_mut() {
                        screen.suggest_command(&m, &c, &command);
                    }
                }
            }
            Some(other) => log::error!("Don't know how to handle {other:?}"),
            None => {}
        }
        if inline && self.multiaccount.commands.len() > before
            && let Some(open) = self.dialogs.open.as_mut()
            && let Some(Some(Field::Line(edit))) = open.fields.first_mut()
        {
            edit.set_value("");
        }
        if !self.dialog_open() {
            self.dialog_closed();
        }
        Ok(())
    }

    /// The platform's browser on `url`; without one (the desktop opens no links) it is copied.
    pub(super) fn open_link(&mut self, url: &str) {
        if horizon_client::platform::open_link(url) != Some(true) {
            use horizon_client::clipboard::Clipboard;
            self.clipboard.set(url);
            log::info!("Horizon: no browser here; {url} copied");
        }
    }

    /// A `show_dialog` click event's dialog: a registry id or the dialog itself.
    pub(super) fn show_dialog_ref(&mut self, dialog: &Tag) {
        match dialog {
            Tag::String(id) => {
                let id = id.to_string_lossy();
                let name = if id.contains(':') {
                    id.clone()
                } else {
                    format!("minecraft:{id}")
                };
                let found = self.remote.as_ref().and_then(|r| {
                    let entries = r.registries.registries.get("minecraft:dialog")?;
                    entries.iter().find(|(n, _)| *n == name)?.1.clone()
                });
                match found {
                    Some(tag) => self.show_dialog(&tag),
                    None => log::warn!("Horizon: unknown dialog {id}"),
                }
            }
            tag => self.show_dialog(tag),
        }
    }

    /// `ClientboundShowDialogPacket` in play: a registry entry or the dialog.
    pub(super) fn show_play_dialog(
        &mut self,
        dialog: &horizon_protocol::packets::play::DialogHolder,
    ) {
        use horizon_protocol::packets::play::DialogHolder;
        match dialog {
            DialogHolder::Direct(tag) => self.show_dialog(tag),
            DialogHolder::Registry(id) => {
                let tag = self
                    .remote
                    .as_ref()
                    .and_then(|r| r.registries.data("minecraft:dialog", *id).cloned());
                match tag {
                    Some(tag) => self.show_dialog(&tag),
                    None => log::warn!("Horizon: unknown dialog {id}"),
                }
            }
        }
    }

    fn dialog_layout(&self) -> Option<Layout> {
        let open = self.dialogs.open.as_ref()?;
        if open.local {
            if let Some((layout, _)) = multiaccount_dashboard_layout(&open.dialog, &self.gui.atlas.font, self.gui_size()) {
                return Some(layout);
            }
        }
        Some(Layout::new(&open.dialog, &self.gui.atlas.font, self.gui_size()))
    }

    pub(super) fn draw_dialog(&mut self, batch: &mut HudBatch) {
        if !self.dialog_open() {
            return;
        }
        widgets::cover_frame();
        let (w, h) = (batch.width, batch.height);
        let cursor = self.cursor;
        let atlas = &self.gui.atlas;
        draw_background(batch, atlas, self.player.is_some());
        if self.dialogs.warning {
            let (title, message, [disconnect, back]) = warning_texts();
            // DialogScreen.WarningScreen, a ConfirmScreen: its title and its
            // message.
            widgets::begin_screen(|| {
                ScreenInfo::new(
                    "dialog/warning",
                    widgets::join_for_narration(&[&title.plain(), &message.plain()]),
                )
            });
            let mut confirm = Confirm::new(&atlas.font, (w, h), &title, &message);
            confirm.declare_no();
            confirm.draw(batch, atlas, cursor, [&disconnect, &back]);
            return;
        }
        if let Some(since) = self.dialogs.waiting {
            // HeaderAndFooterLayout(33, 0) centred: the title, the button 33 below.
            let ticks = (since.elapsed().as_millis() / 50) as u32;
            let (label, visible, active) = waiting_button(ticks);
            let title = Text::translate("gui.waitingForResponse.title", &[]);
            widgets::begin_screen(|| ScreenInfo::new("dialog/waiting", title.plain()));
            // WaitingForResponseScreen.tick: the close button turning active
            // after five seconds is narrated at once.
            if active && ticks < 102 {
                widgets::narrate_now();
            }
            let top = ((h - 53.0) / 2.0).trunc();
            let tw = atlas.font.width_text(&title);
            batch.text_styled(
                atlas,
                &title,
                ((w - tw) / 2.0).trunc(),
                top + 12.0,
                u32::MAX,
                true,
            );
            if visible {
                let (bx, by) = (((w - 200.0) / 2.0).trunc(), top + 33.0);
                let hover = ui::hovered(cursor, bx, by, 200.0, 20.0);
                ui::action_button(
                    batch,
                    atlas,
                    widgets::Action::Back,
                    bx,
                    by,
                    200.0,
                    20.0,
                    &label,
                    active,
                    hover,
                );
            }
            return;
        }
        let Some(layout) = self.dialog_layout() else {
            return;
        };
        // Out of `self` while it draws: an item body draws through `self`.
        let Some(mut open) = self.dialogs.open.take() else {
            return;
        };
        let atlas = &self.gui.atlas;
        let dashboard_layout = open.local.then(|| multiaccount_dashboard_layout(&open.dialog, &atlas.font, (w, h))).flatten();
        let dashboard = dashboard_layout.is_some();
        let mut selected_slot = None;
        if dashboard {
            let snapshot = self.multiaccount.dashboard_key.as_ref()
                .and_then(|key| self.multiaccount.snapshots.get(key));
            selected_slot = snapshot.map(|value| value.selected);
            let mut slot = 0;
            for body in &mut open.dialog.body {
                if let Body::Item { item, .. } = body {
                    let index = super::multiaccount::inventory_slot(slot);
                    *item = snapshot.and_then(|s| s.inventory.get(index)).and_then(Option::as_ref).cloned().unwrap_or(Tag::End);
                    slot += 1;
                }
            }
            let [x, y, width, height] = layout.area;
            if w >= 430.0 && open.dialog.buttons().iter().any(|button| matches!(
                &button.action, Some(Action::Static(Click::Custom { id, .. })) if id == "starling:multiaccount_select" || id == "starling:multiaccount_account"
            )) {
                let left = (width * 0.30).clamp(145.0, 190.0);
                batch.fill(atlas, x, y, left, height, rgba(12, 18, 30, 180));
                batch.fill(atlas, x + left + 12.0, y, width - left - 12.0, height, rgba(12, 18, 30, 180));
            } else {
                batch.fill(atlas, x, y, width, height, rgba(12, 18, 30, 180));
            }
        }
        let [ax, ay, aw, ah] = layout.area;
        open.scroll.clamp(ay, ay + ah, layout.content);
        if let Some([x, top, width, height]) = dashboard_layout.and_then(|(_, camera)| camera) {
            let y = ay + top - open.scroll.amount;
            let start = batch.vertices.len();
            batch.fill(atlas, x, y, width, height, rgba(4, 8, 14, 255));
            let camera = self.multiaccount.camera.as_ref().filter(|(key, _)| {
                self.multiaccount.dashboard_key.as_deref() == Some(key.as_str())
            });
            if let Some((_, picture)) = camera {
                batch.picture_handle(picture.clone(), x, y, width, height, u32::MAX);
            } else {
                let failed = self.multiaccount.camera_failed.as_deref() == self.multiaccount.dashboard_key.as_deref();
                let key = if failed { "starling.multiaccount.camera_failed" } else { "starling.multiaccount.camera_waiting" };
                let label = Text::translate(key, &[]).plain();
                let text_x = x + (width - atlas.font.width(&label)) / 2.0;
                batch.text(atlas, &label, text_x, y + height / 2.0 - 4.0, rgba(190, 198, 210, 255), true);
            }
            batch.clip_since(start, ax, ay, ax + aw, ay + ah);
        }
        // DialogScreen: titled by its dialog; a new dialog is a new screen.
        widgets::begin_screen(|| {
            let title = open.dialog.title.plain();
            ScreenInfo::new(format!("dialog:{title}"), title)
        });
        batch.text_styled(
            atlas,
            &open.dialog.title,
            layout.title.0,
            layout.title.1,
            u32::MAX,
            true,
        );
        let [wx, wy, ww, wh] = layout.warning;
        // The game's own dialogs have no warning button.
        let warn_hover = !open.local && ui::hovered(cursor, wx, wy, ww, wh);
        if !open.local {
            horizon_client::widgets::record("warning", layout.warning, true);
            // The warning ImageButton: its narration message and tooltip, first
            // in tab order (group -10).
            widgets::narratable(|| {
                let t = |key: &str| Text::translate(key, &[]).plain();
                widgets::Narratable::button(
                    t("menu.custom_screen_info.button_narration"),
                    layout.warning,
                    true,
                )
                .hovered(warn_hover)
                .hint(t("menu.custom_screen_info.tooltip"))
                .order(-10)
            });
            batch.sprite_scaled(
                atlas,
                WARNING_SPRITES[if warn_hover { 2 } else { 0 }],
                wx,
                wy,
                ww,
                wh,
                u32::MAX,
            );
        }
        let buttons = open.dialog.buttons();
        let in_area = |y: f32| y >= ay && y < ay + ah;
        let mut tooltip = None;
        let mut item_tip = None;
        // The hovered text's style, drawn last as componentHoverEffect draws it.
        let mut hovered = None;
        let mut start = None;
        let mut mark = None;
        for (part, clipped) in layout.placed(open.scroll.amount) {
            if clipped && start.is_none() {
                start = Some(batch.vertices.len());
                mark = Some(widgets::frame_mark());
            } else if !clipped && let Some(s) = start.take() {
                batch.clip_since(s, ax, ay, ax + aw, ay + ah);
                if let Some(mark) = mark.take() {
                    widgets::clip_frame(mark, ay, ay + ah);
                }
            }
            match part {
                Part::Line(text, x, y) => {
                    batch.text_styled(atlas, &text, x, y, u32::MAX, true);
                    // AbstractStringWidget: only the styled glyph under the
                    // pointer requests a hand, not the whole message widget.
                    let under = |wanted: fn(&horizon_client::text::Style) -> bool| {
                        horizon_client::dialog_screen::line_style_at(
                            &atlas.font,
                            &text,
                            x,
                            y,
                            cursor,
                            wanted,
                        )
                    };
                    if (!clipped || in_area(cursor.1))
                        && let Some(style) = under(|_| true)
                    {
                        widgets::widget_cursor(style.click.is_some(), true);
                        hovered = Some(style);
                    }
                }
                Part::Field { input, rect } => {
                    let focused = open.focus == Some(input);
                    // The edit box is named after its input's label.
                    let label = match &open.dialog.inputs[input].control {
                        Control::Text { label, .. } if widgets::narrating() => label.plain(),
                        _ => String::new(),
                    };
                    match open.fields.get_mut(input) {
                        Some(Some(Field::Line(edit))) => {
                            [edit.x, edit.y, edit.width, edit.height] = rect;
                            edit.focused = focused;
                            if widgets::narrating() {
                                edit.message = label;
                            }
                            edit.draw(batch, atlas, None);
                        }
                        Some(Some(Field::Multi(edit))) => {
                            [edit.x, edit.y, edit.width, edit.height] = rect;
                            edit.set_focused(focused);
                            edit.draw(batch, atlas);
                            // MultiLineEditBox.updateWidgetNarration: as an EditBox.
                            widgets::narratable(|| {
                                widgets::Narratable::edit_box(label, edit.value(), rect)
                                    .focused(focused)
                            });
                        }
                        _ => {}
                    }
                }
                Part::Check { input, rect } => {
                    let [x, y, cw, ch] = rect;
                    let hover = in_area(cursor.1) && ui::hovered(cursor, x, y, cw, ch);
                    let on = open.values.get(input) == Some(&InputValue::Bool(true));
                    let sprite = match (on, hover) {
                        (true, true) => "gui/sprites/widget/checkbox_selected_highlighted",
                        (true, false) => "gui/sprites/widget/checkbox_selected",
                        (false, true) => "gui/sprites/widget/checkbox_highlighted",
                        (false, false) => "gui/sprites/widget/checkbox",
                    };
                    let Control::Boolean { label, .. } = &open.dialog.inputs[input].control else {
                        continue;
                    };
                    horizon_client::widgets::record(&label.plain(), rect, true);
                    widgets::narratable(|| {
                        widgets::Narratable::checkbox(label.plain(), on, rect, true).hovered(hover)
                    });
                    batch.sprite_scaled(atlas, sprite, x, y, BOX, BOX, u32::MAX);
                    batch.text_styled(
                        atlas,
                        label,
                        x + BOX + 4.0,
                        y + 4.0,
                        rgba(224, 224, 224, 255),
                        true,
                    );
                }
                Part::Cycle { input, rect } => {
                    let [x, y, cw, ch] = rect;
                    let hover = in_area(cursor.1) && ui::hovered(cursor, x, y, cw, ch);
                    let Some(label) = open
                        .values
                        .get(input)
                        .and_then(|v| open.dialog.inputs[input].control.message(v))
                    else {
                        continue;
                    };
                    ui::button(batch, atlas, x, y, cw, ch, &label, true, hover);
                    // A CycleButton: the option a click moves to.
                    widgets::last_narratable(|n| {
                        let control = &open.dialog.inputs[input].control;
                        let next = match (control, open.values.get(input)) {
                            (
                                Control::SingleOption { options, .. },
                                Some(InputValue::Option(i)),
                            ) if !options.is_empty() => {
                                let (id, display, _) = &options[(i + 1) % options.len()];
                                display.clone().unwrap_or_else(|| Text::literal(id)).plain()
                            }
                            _ => String::new(),
                        };
                        n.what = widgets::What::Cycle {
                            message: label.plain(),
                            next,
                            active: true,
                        };
                    });
                }
                Part::Slider { input, rect } => {
                    let [x, y, sw, sh] = rect;
                    let hover = in_area(cursor.1) && ui::hovered(cursor, x, y, sw, sh);
                    let Some((InputValue::Slider(position), Some(label))) = open
                        .values
                        .get(input)
                        .map(|v| (v.clone(), open.dialog.inputs[input].control.message(v)))
                    else {
                        continue;
                    };
                    let held = open.dragging == Some(input);
                    ui::slider(
                        batch,
                        atlas,
                        x,
                        y,
                        sw,
                        &label,
                        position,
                        hover || held,
                        true,
                        held,
                    );
                }
                Part::Item { body, rect } => {
                    let [x, y, iw, ih] = rect;
                    let Some(Body::Item {
                        item,
                        show_decorations,
                        show_tooltip,
                        ..
                    }) = open.dialog.body.get(body)
                    else {
                        continue;
                    };
                    if dashboard {
                        let display = open.dialog.body[..body].iter().filter(|b| matches!(b, Body::Item { .. })).count();
                        let index = super::multiaccount::inventory_slot(display);
                        let color = if selected_slot == Some(index) { rgba(150, 130, 230, 220) } else { rgba(50, 55, 68, 210) };
                        batch.fill(atlas, x, y, iw, ih, color);
                    }
                    let Some(stack) = horizon_items::item_nbt::item_from_nbt(item) else {
                        continue;
                    };
                    // ItemDisplayWidget: the item at its corner, then its decorations.
                    let (ix, iy) = if dashboard { (x + 1.0, y + 1.0) } else { (x, y) };
                    self.draw_item_model(batch, &stack, ix, iy);
                    if dashboard && stack.count > 1 {
                        let count = stack.count.to_string();
                        let tw = atlas.font.width(&count);
                        batch.text(atlas, &count, x + 17.0 - tw, y + 9.0, u32::MAX, true);
                    } else if *show_decorations {
                        self.draw_item_decorations(batch, &stack, ix, iy, None);
                    }
                    if *show_tooltip && in_area(cursor.1) && ui::hovered(cursor, x, y, iw, ih) {
                        item_tip = Some(stack);
                    }
                }
                Part::Button { index, rect } => {
                    let [x, y, bw, bh] = rect;
                    let hover =
                        (!clipped || in_area(cursor.1)) && ui::hovered(cursor, x, y, bw, bh);
                    let b = buttons[index];
                    if open.dialog.escape_button() == Some(index) {
                        let action = widgets::Action::Cancel;
                        ui::action_button(
                            batch, atlas, action, x, y, bw, bh, &b.label, true, hover,
                        );
                    } else {
                        ui::button(batch, atlas, x, y, bw, bh, &b.label, true, hover);
                        if dashboard && let Some(id) = multiaccount_action_id(b) {
                            use super::split::movement_toggle::Mode;
                            let selector = id == "starling:multiaccount_select" || id == "starling:multiaccount_account";
                            let mode = self.multiaccount.dashboard_key.as_ref()
                                .and_then(|key| self.multiaccount.movement_modes.get(key)).copied().unwrap_or_default();
                            let selected = selector && b.label.plain().starts_with('▶')
                                || id == "starling:multiaccount_follow" && mode == Mode::Follow
                                || id == "starling:multiaccount_mirror" && mode == Mode::Mirror;
                            let destructive = id == "starling:multiaccount_stop" || id == "starling:multiaccount_stop_all";
                            let color = if selected { rgba(31, 94, 90, 255) }
                                else if destructive && hover { rgba(113, 53, 58, 255) }
                                else if destructive { rgba(77, 38, 46, 255) }
                                else if hover { rgba(51, 72, 94, 255) }
                                else { rgba(31, 46, 63, 255) };
                            batch.fill(atlas, x, y, bw, bh, color);
                            batch.fill(atlas, x, y, 3.0, bh, if selected { rgba(105, 225, 205, 255) } else { rgba(80, 105, 125, 255) });
                            let lines: Vec<_> = atlas.font.split_lines(&b.label, (bw - 14.0).max(1.0)).into_iter().take(2).collect();
                            let text_y = y + ((bh - lines.len() as f32 * 10.0) / 2.0).max(3.0);
                            for (line, (text, _)) in lines.iter().enumerate() {
                                let text_x = if selector { x + 8.0 } else { x + ((bw - atlas.font.width_text(text)) / 2.0).max(6.0) };
                                batch.text_styled(atlas, text, text_x, text_y + line as f32 * 10.0, u32::MAX, true);
                            }
                        }
                    }
                    if let Some(t) = &b.tooltip {
                        widgets::last_narratable(|n| n.hint = Some(t.plain()));
                    }
                    if hover && let Some(t) = &b.tooltip {
                        tooltip = Some(t.clone());
                    }
                }
            }
        }
        if let Some(s) = start {
            batch.clip_since(s, ax, ay, ax + aw, ay + ah);
        }
        if let Some(mark) = mark {
            widgets::clip_frame(mark, ay, ay + ah);
        }
        if layout.content > ah {
            // A controller's focus step goes through the body's hidden parts before it leaves.
            widgets::scroll_area(layout.area, open.scroll.amount, layout.content - ah);
            ui::scrollbar(
                batch,
                atlas,
                ax + aw - 6.0,
                ay,
                ay + ah,
                layout.content,
                open.scroll.amount,
            );
        }
        if warn_hover {
            tooltip = Some(Text::translate("menu.custom_screen_info.tooltip", &[]));
        }
        if let Some(t) = tooltip {
            let lines: Vec<Text> = atlas
                .font
                .split_lines(&t, 170.0)
                .into_iter()
                .map(|l| l.0)
                .collect();
            ui::tooltip(batch, atlas, &lines, cursor);
        }
        self.dialogs.open = Some(open);
        if let Some(stack) = item_tip {
            self.draw_stack_tooltip(batch, &stack, cursor.0, cursor.1);
        }
        if let Some(style) = hovered {
            self.component_hover_effect(batch, &style, cursor);
        }
    }

    /// A left click on a dialog screen.
    pub(super) fn dialog_click(&mut self) -> Result<()> {
        let cursor = self.cursor;
        if self.dialogs.warning {
            let (title, message, _) = warning_texts();
            let answer = Confirm::new(&self.gui.atlas.font, self.gui_size(), &title, &message)
                .answer_at(cursor);
            match answer {
                Some(true) => {
                    self.audio.play_button_click();
                    let reason = Text::translate("menu.custom_screen_info.disconnect", &[]);
                    return self.leave_server(Some(reason.plain()));
                }
                Some(false) => {
                    self.audio.play_button_click();
                    self.dialogs.warning = false;
                    if !self.dialog_open() {
                        self.dialog_closed();
                    }
                }
                None => {}
            }
            return Ok(());
        }
        if let Some(since) = self.dialogs.waiting {
            let (w, h) = self.gui_size();
            let active = waiting_button((since.elapsed().as_millis() / 50) as u32).2;
            let (bx, by) = (
                ((w - 200.0) / 2.0).trunc(),
                ((h - 53.0) / 2.0).trunc() + 33.0,
            );
            if active && ui::hovered(cursor, bx, by, 200.0, 20.0) {
                self.audio.play_button_click();
                self.dialogs.waiting = None;
                self.dialog_closed();
            }
            return Ok(());
        }
        let Some(layout) = self.dialog_layout() else {
            return Ok(());
        };
        let [wx, wy, ww, wh] = layout.warning;
        let local = self.dialogs.open.as_ref().is_some_and(|o| o.local);
        if !local && ui::hovered(cursor, wx, wy, ww, wh) {
            self.audio.play_button_click();
            self.dialogs.warning = true;
            return Ok(());
        }
        let shift = self.modifiers.shift_key();
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        let [_, ay, _, ah] = layout.area;
        let mut action = None;
        let mut text_click: Option<ClickEvent> = None;
        open.focus = None;
        for (part, clipped) in layout.placed(open.scroll.amount) {
            if clipped && !(cursor.1 >= ay && cursor.1 < ay + ah) {
                continue;
            }
            match part {
                Part::Field {
                    input,
                    rect: [x, y, w, h],
                } if ui::hovered(
                    cursor,
                    x,
                    y,
                    // A multiline box answers over its scroll bar too.
                    w + if matches!(open.fields.get(input), Some(Some(Field::Multi(_)))) {
                        6.0
                    } else {
                        0.0
                    },
                    h,
                ) =>
                {
                    open.focus = Some(input);
                    match open.fields.get_mut(input) {
                        Some(Some(Field::Line(edit))) => {
                            edit.focused = true;
                            edit.click(&self.gui.atlas, cursor.0, false, false);
                        }
                        Some(Some(Field::Multi(edit))) => {
                            [edit.x, edit.y, edit.width, edit.height] = [x, y, w, h];
                            edit.set_focused(true);
                            edit.click(&self.gui.atlas.font, cursor, shift, false);
                            open.selecting = Some(input);
                        }
                        _ => {}
                    }
                }
                Part::Check {
                    input,
                    rect: [x, y, w, h],
                } if ui::hovered(cursor, x, y, w, h) => {
                    if let Some(InputValue::Bool(b)) = open.values.get_mut(input) {
                        *b = !*b;
                    }
                    action = Some(None);
                }
                Part::Cycle {
                    input,
                    rect: [x, y, w, h],
                } if ui::hovered(cursor, x, y, w, h) => {
                    // CycleButton.onPress: Shift goes back.
                    cycle(open, input, if shift { -1 } else { 1 });
                    action = Some(None);
                }
                Part::Slider {
                    input,
                    rect: [x, y, w, h],
                } if ui::hovered(cursor, x, y, w, h) => {
                    open.focus = Some(input);
                    open.dragging = Some(input);
                    if let Some(v) = open.values.get_mut(input) {
                        *v = InputValue::Slider(ui::slider_value(x, w, cursor.0));
                    }
                }
                Part::Button {
                    index,
                    rect: [x, y, w, h],
                } if ui::hovered(cursor, x, y, w, h) => {
                    action = Some(Some(index));
                }
                // AbstractStringWidget.setComponentClickHandler: the click event
                // of the styled text under a centred message line.
                Part::Line(line, x, y) if text_click.is_none() => {
                    text_click = horizon_client::dialog_screen::line_style_at(
                        &self.gui.atlas.font,
                        &line,
                        x,
                        y,
                        cursor,
                        |style| style.click.is_some(),
                    )
                    .and_then(|style| style.click);
                }
                _ => {}
            }
        }
        let Some(action) = action else {
            // A text click runs its event (DialogScreen.runAction) with no button sound.
            let click = match text_click {
                Some(ClickEvent::OpenUrl(url)) => Click::OpenUrl(url),
                Some(ClickEvent::ChangePage(page)) => Click::ChangePage(page),
                Some(ClickEvent::SuggestCommand(command)) => Click::SuggestCommand(command),
                Some(ClickEvent::RunCommand(command)) => Click::RunCommand(command),
                Some(ClickEvent::CopyToClipboard(value)) => Click::CopyToClipboard(value),
                Some(ClickEvent::ShowDialog(dialog)) => {
                    Click::ShowDialog(std::sync::Arc::unwrap_or_clone(dialog))
                }
                Some(ClickEvent::Custom { id, payload }) => Click::Custom {
                    id,
                    payload: payload.map(std::sync::Arc::unwrap_or_clone),
                },
                Some(ClickEvent::OpenFile(_) | ClickEvent::Profiler(_)) | None => return Ok(()),
            };
            let after = open.dialog.after_action;
            return self.run_dialog_action(Some(click), after);
        };
        self.audio.play_button_click();
        let Some(index) = action else {
            return Ok(());
        };
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        Self::dialog_values(open);
        let d = &open.dialog;
        let click = d.buttons()[index]
            .action
            .as_ref()
            .and_then(|a| a.click(&d.inputs, &open.values));
        let after = d.after_action;
        self.run_dialog_action(click, after)
    }

    /// The mouse wheel over a dialog: a cycle button under it takes the
    /// step, else the body scrolls 10 a step.
    pub(super) fn dialog_scroll(&mut self, delta: f32) {
        let Some(layout) = self.dialog_layout() else {
            return;
        };
        let cursor = self.cursor;
        let stick_scroll = self.pad_stick_scroll();
        // A focus step past the body's edge scrolls the body, not a box it's leaving.
        let step_scroll = self.pad_step_scroll();
        if let Some(open) = self.dialogs.open.as_mut() {
            let [_, ay, _, ah] = layout.area;
            if delta != 0.0 && cursor.1 >= ay && cursor.1 < ay + ah {
                let hovered_cycle =
                    layout
                        .placed(open.scroll.amount)
                        .find_map(|(part, _)| match part {
                            Part::Cycle {
                                input,
                                rect: [x, y, w, h],
                            } if ui::hovered(cursor, x, y, w, h) => Some(input),
                            _ => None,
                        });
                if let Some(input) = hovered_cycle.filter(|_| !stick_scroll) {
                    // CycleButton.mouseScrolled: up goes back.
                    cycle(open, input, if delta > 0.0 { -1 } else { 1 });
                    return;
                }
                // AbstractScrollArea.mouseScrolled: a multiline box takes the wheel.
                let text = layout
                    .placed(open.scroll.amount)
                    .find_map(|(part, _)| match part {
                        Part::Field { input, rect } => match open.fields.get(input) {
                            Some(Some(Field::Multi(_)))
                                if ui::hovered(
                                    cursor,
                                    rect[0],
                                    rect[1],
                                    rect[2] + 6.0,
                                    rect[3],
                                ) =>
                            {
                                Some(input)
                            }
                            _ => None,
                        },
                        _ => None,
                    });
                if let Some(Some(Field::Multi(edit))) = text
                    .filter(|_| !step_scroll)
                    .and_then(|i| open.fields.get_mut(i))
                {
                    edit.wheel(delta);
                    return;
                }
            }
            open.scroll.wheel(delta, 10.0, ay, ay + ah, layout.content);
        }
    }

    /// The pointer moved with a slider held (`AbstractSliderButton.onDrag`).
    pub(super) fn dialog_drag(&mut self) {
        let (cursor, shift) = (self.cursor, self.modifiers.shift_key());
        if let Some(open) = self.dialogs.open.as_mut()
            && let Some(Some(Field::Multi(edit))) =
                open.selecting.and_then(|i| open.fields.get_mut(i))
        {
            // MultiLineEditBox.onDrag.
            edit.drag(&self.gui.atlas.font, cursor, shift);
        }
        let Some(input) = self.dialogs.open.as_ref().and_then(|o| o.dragging) else {
            return;
        };
        let Some(layout) = self.dialog_layout() else {
            return;
        };
        let x = self.cursor.0;
        let Some(open) = self.dialogs.open.as_mut() else {
            return;
        };
        let slider = layout.body.iter().find_map(|p| match p {
            Part::Slider { input: i, rect } if *i == input => Some(*rect),
            _ => None,
        });
        if let (Some([sx, _, sw, _]), Some(value)) = (slider, open.values.get_mut(input)) {
            *value = InputValue::Slider(ui::slider_value(sx, sw, x));
        }
    }

    /// The left button released: a held slider lets go and clicks.
    pub(super) fn dialog_release(&mut self) {
        if let Some(open) = self.dialogs.open.as_mut() {
            if let Some(Some(Field::Multi(edit))) =
                open.selecting.take().and_then(|i| open.fields.get_mut(i))
            {
                edit.release();
            }
            if open.dragging.take().is_some() {
                self.audio.play_button_click();
            }
        }
    }

    /// A key pressed on a dialog screen: Escape closes what allows it, Tab
    /// moves between the text inputs, the rest goes to the focused one
    /// (`shortcut`: the press as an edit shortcut; `text`: what it types).
    pub(super) fn dialog_key(
        &mut self,
        key: KeyCode,
        shortcut: Option<EditShortcut>,
        text: Option<&str>,
    ) -> Result<()> {
        let escape = key == KeyCode::Escape;
        if self.dialogs.warning {
            if escape {
                self.dialogs.warning = false;
                if !self.dialog_open() {
                    self.dialog_closed();
                }
            }
            return Ok(());
        }
        if let Some(since) = self.dialogs.waiting {
            // shouldCloseOnEsc: once Back works.
            if escape && waiting_button((since.elapsed().as_millis() / 50) as u32).2 {
                self.dialogs.waiting = None;
                self.dialog_closed();
            }
            return Ok(());
        }
        let ctrl = self.modifiers.control_key() || self.modifiers.super_key();
        let shift = self.modifiers.shift_key();
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        if escape {
            if !open.dialog.can_close_with_escape {
                return Ok(());
            }
            // onClose: the cancel action, and the screen closes.
            Self::dialog_values(open);
            let d = &open.dialog;
            let click = d.on_cancel().and_then(|a| a.click(&d.inputs, &open.values));
            return self.run_dialog_action(click, AfterAction::Close);
        }
        if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter)
            && open.local && open.focus.is_some_and(|i| open.dialog.inputs.get(i).is_some_and(|input| input.key == "message"))
        {
            Self::dialog_values(open);
            let d = &open.dialog;
            let click = d.buttons().into_iter().find_map(|button| match &button.action {
                Some(action @ Action::Custom { id, .. }) if id == "starling:multiaccount_send_inline" => action.click(&d.inputs, &open.values),
                _ => None,
            });
            if click.is_some() { return self.run_dialog_action(click, AfterAction::None); }
        }
        if key == KeyCode::Tab {
            let texts: Vec<usize> = (0..open.fields.len())
                .filter(|&i| open.fields[i].is_some())
                .collect();
            if !texts.is_empty() {
                let at = open.focus.and_then(|f| texts.iter().position(|&i| i == f));
                let next = match at {
                    None if shift => texts.len() - 1,
                    None => 0,
                    Some(p) if shift => (p + texts.len() - 1) % texts.len(),
                    Some(p) => (p + 1) % texts.len(),
                };
                open.focus = Some(texts[next]);
            }
            return Ok(());
        }
        if let Some(focus) = open.focus
            && let Some(input) = open.dialog.inputs.get(focus)
            && let Control::NumberRange {
                start,
                end,
                step,
                width,
                ..
            } = &input.control
            && let Some(InputValue::Slider(val)) = open.values.get_mut(focus)
            && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
        {
            let delta = if let Some(step) = step {
                let range = (end - start).abs();
                if range > 0.0 { *step / range } else { 0.01 }
            } else {
                1.0 / (*width as f32 - 8.0).max(1.0)
            };
            let step_sign = if key == KeyCode::ArrowRight {
                delta
            } else {
                -delta
            };
            *val = (*val + step_sign).clamp(0.0, 1.0);
            return Ok(());
        }
        let Some(Some(edit)) = open.focus.and_then(|f| open.fields.get_mut(f)) else {
            return Ok(());
        };
        let font = &self.gui.atlas.font;
        if let Some(shortcut) = shortcut {
            edit.shortcut(font, shortcut, &mut self.clipboard);
            return Ok(());
        }
        if edit.key(font, key, ctrl, shift) {
            return Ok(());
        }
        let typed: String = text
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        if !typed.is_empty() {
            edit.insert_text(font, &typed);
        }
        Ok(())
    }

    /// Whether the open dialog has a text input.
    pub(super) fn dialog_has_text_field(&self) -> bool {
        self.dialogs
            .open
            .as_ref()
            .is_some_and(|open| open.fields.iter().any(Option::is_some))
    }

    /// `type TEXT` with a dialog open: into the focused text input, or the
    /// first one.
    pub(super) fn dialog_type(&mut self, text: &str) -> bool {
        let Some(open) = self.dialogs.open.as_mut() else {
            return false;
        };
        let focus = open
            .focus
            .or_else(|| open.fields.iter().position(Option::is_some));
        let Some(Some(edit)) = focus.and_then(|f| open.fields.get_mut(f)) else {
            return false;
        };
        open.focus = focus;
        edit.insert_text(&self.gui.atlas.font, text);
        true
    }

    /// What `state` reports: the open dialog and its values, or the waiting
    /// and warning screens.
    pub(super) fn dialog_status(&self) -> serde_json::Value {
        let d = &self.dialogs;
        let screen = if d.warning {
            Some("warning")
        } else if d.waiting.is_some() {
            Some("waiting_for_response")
        } else {
            None
        };
        let open = d.open.as_ref().map(|open| {
            let mut values = open.values.clone();
            for (value, field) in values.iter_mut().zip(&open.fields) {
                if let Some(f) = field {
                    *value = InputValue::Text(f.value());
                }
            }
            open.dialog.json(&values)
        });
        serde_json::json!({ "open": open, "screen": screen })
    }
}

fn draw_background(batch: &mut HudBatch, atlas: &horizon_client::hud::HudAtlas, in_world: bool) {
    let (w, h) = (batch.width, batch.height);
    // Screen.extractBackground draws the panorama and blur before this menu overlay.
    // The frame renderer already supplies them while a server is configuring.
    ui::menu_background(batch, atlas, 0.0, 0.0, w, h, in_world);
}

#[cfg(test)]
mod background_tests {
    use super::*;
    use horizon_client::hud::{HudAtlas, Rect};

    #[test]
    fn a_configuration_dialog_keeps_the_panorama_visible() {
        let mut atlas =
            HudAtlas::build(&horizon_assets::resource_source::ResourceSource::directory(
                std::path::PathBuf::from("/nonexistent-horizon-dialog-background-test"),
            ))
            .unwrap();
        atlas.sprites.remove("gui/menu_background");
        let mut batch = HudBatch::scratch([640, 480]);
        draw_background(&mut batch, &atlas, false);
        assert_eq!(
            batch.vertices.len(),
            6,
            "only the menu overlay covers the panorama"
        );
        assert!(batch.vertices.iter().all(|v| v.color >> 24 == 160));
    }

    #[test]
    fn dialogs_keep_the_menu_and_in_world_pack_backgrounds() {
        let mut atlas =
            HudAtlas::build(&horizon_assets::resource_source::ResourceSource::directory(
                std::path::PathBuf::from("/nonexistent-horizon-dialog-background-test"),
            ))
            .unwrap();
        for (name, u) in [
            ("gui/menu_background", 0.1),
            ("gui/inworld_menu_background", 0.6),
        ] {
            atlas.sprites.insert(
                name.into(),
                Rect {
                    u0: u,
                    v0: 0.2,
                    u1: u + 0.1,
                    v1: 0.3,
                    w: 32,
                    h: 32,
                },
            );
        }
        for (in_world, u) in [(false, 0.1), (true, 0.6)] {
            let mut batch = HudBatch::scratch([640, 480]);
            draw_background(&mut batch, &atlas, in_world);
            assert!(!batch.vertices.is_empty());
            assert!(
                batch
                    .vertices
                    .iter()
                    .all(|v| v.uv[0] >= u && v.uv[0] <= u + 0.1)
            );
            assert!(batch.vertices.iter().all(|v| v.color == u32::MAX));
        }
    }
}
#[cfg(test)]
mod pause_tests {
    use super::*;

    fn dialog(pause: bool) -> Dialog {
        let s = |value: &str| Tag::String(value.into());
        Dialog::parse(&Tag::compound([
            ("type", s("notice")),
            ("title", s("Hi")),
            ("pause", Tag::Byte(i8::from(pause))),
        ]))
        .unwrap()
    }

    fn state(pause: bool) -> DialogState {
        DialogState {
            open: Some(Open {
                dialog: dialog(pause),
                values: Vec::new(),
                fields: Vec::new(),
                focus: None,
                scroll: ui::Scroll::default(),
                local: false,
                dragging: None,
                selecting: None,
            }),
            waiting: None,
            warning: false,
        }
    }

    /// `DialogScreen.isPauseScreen` is `dialog.common().pause()`, true by
    /// default, so a server's dialog stops a single-player world unless it
    /// asks otherwise. The waiting screen and the warning override it.
    #[test]
    fn a_dialog_pauses_the_world_only_while_its_pause_says_so() {
        assert!(state(true).pauses_world());
        assert!(!state(false).pauses_world());
        // No dialog screen at all.
        assert!(!DialogState::default().pauses_world());
        // DialogScreen.WarningScreen extends ConfirmScreen: true.
        let mut warning = state(false);
        warning.warning = true;
        assert!(warning.pauses_world());
        // WaitingForResponseScreen.isPauseScreen is false.
        let mut waiting = state(true);
        waiting.waiting = Some(Instant::now());
        assert!(!waiting.pauses_world());
    }
}
