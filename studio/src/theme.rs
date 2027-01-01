//! Colours, fonts and the row that the tree and the steps share.

use eframe::egui::{self, Button, Color32, FontFamily, FontId, Rect, Response, RichText, Sense, Stroke, Ui, pos2, text::LayoutJob, vec2};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// Colours of the window. There are two sets, and one of them is in use.
pub struct Look {
    pub dark: bool,
    pub back: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub line: Color32,
    pub text: Color32,
    pub strong: Color32,
    pub dim: Color32,
    pub faint: Color32,
    /// What cannot be pressed or does not count.
    pub off: Color32,
    /// The edge of what is filled in or checked.
    pub edge: Color32,
    pub accent: Color32,
    pub good: Color32,
    pub warn: Color32,
    /// For an icon or a drawing, that does not have to be read.
    pub alert: Color32,
    pub bad: Color32,
    pub violet: Color32,
    /// Background of what goes wrong.
    pub alarm: Color32,
    /// Background of a warning that stays.
    pub notice: Color32,
    /// Behind what was looked for.
    pub found: Color32,
    /// The button that is expected to be pressed, with white text.
    pub primary: Color32,
    /// Steps and scripts.
    pub data: Color32,
    pub comment: Color32,
    pub value: Color32,
    pub code: Color32,
    pub keyword: Color32,
    pub editor: Color32,
    pub gutter: Color32,
    /// Boxes to type in, over a panel and over the background.
    pub field: Color32,
    pub field_over_back: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

static DARK: Look = Look {
    dark: true, back: rgb(0x111419), panel: rgb(0x181C23), raised: rgb(0x222832), hover: rgb(0x1F252E), selected: rgb(0x1F3F5C), line: rgb(0x303845),
    text: rgb(0xD0D6DF), strong: rgb(0xF2F5F9), dim: rgb(0x929DAD), faint: rgb(0x8490A1), off: rgb(0x5C6777), edge: rgb(0x66758A), accent: rgb(0x66B2F0), good: rgb(0x70C892), warn: rgb(0xE8B45C), alert: rgb(0xF2C744),
    bad: rgb(0xF0766E), violet: rgb(0xBA9CF0), alarm: rgb(0x4A2022), notice: rgb(0x3A3120), found: rgb(0x5A4A12), primary: rgb(0x2369A5), data: rgb(0x78CDD2), comment: rgb(0x86AA8A), value: rgb(0xE6C88C),
    code: rgb(0xBEAFEB), keyword: rgb(0x78AFF5), editor: rgb(0x0D1015), gutter: rgb(0x12161C), field: rgb(0x111419), field_over_back: rgb(0x181C23),
};

/// Like TestComplete: white, light greys and pale blue for what is chosen.
static LIGHT: Look = Look {
    dark: false, back: rgb(0xFFFFFF), panel: rgb(0xF0F2F5), raised: rgb(0xE1E5EB), hover: rgb(0xE8F1F8), selected: rgb(0xB5DBE8), line: rgb(0xCBD1D9),
    text: rgb(0x1F252D), strong: rgb(0x0A0E13), dim: rgb(0x55606E), faint: rgb(0x5F6A77), off: rgb(0x7E8996), edge: rgb(0x7E8996), accent: rgb(0x0E72B5), good: rgb(0x1B8743), warn: rgb(0xA56200), alert: rgb(0xEDB900),
    bad: rgb(0xC62828), violet: rgb(0x6A3FB5), alarm: rgb(0xFBDAD8), notice: rgb(0xFFF1CC), found: rgb(0xFFE08A), primary: rgb(0x0E72B5), data: rgb(0x087A84), comment: rgb(0x2E7D4F), value: rgb(0x9A3B12),
    code: rgb(0x5B3BA8), keyword: rgb(0x0B3FA8), editor: rgb(0xFFFFFF), gutter: rgb(0xEEF1F4), field: rgb(0xFFFFFF), field_over_back: rgb(0xFFFFFF),
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

// The tests are at the same time in this program: each one has its own colours.
#[cfg(test)]
thread_local!(static OWN_IS_LIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn is_light() -> bool {
    #[cfg(test)]
    return OWN_IS_LIGHT.get();
    #[cfg(not(test))]
    IS_LIGHT.load(Ordering::Relaxed)
}

pub fn look() -> &'static Look {
    if is_light() { &LIGHT } else { &DARK }
}

pub const ROW: f32 = 24.0;
const INDENT: f32 = 16.0;

/// Symbols of the icon font that comes with Windows.
pub mod icon {
    pub const OPEN: &str = "\u{E838}";
    pub const SAVE: &str = "\u{E74E}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const REDO: &str = "\u{E7A6}";
    pub const PLAY: &str = "\u{E768}";
    pub const RECORD: &str = "\u{E7C8}";
    pub const HALT: &str = "\u{E71A}";
    pub const PAUSE: &str = "\u{E769}";
    pub const OVER: &str = "\u{E893}";
    pub const ENTER: &str = "\u{E896}";
    pub const DOWNLOAD: &str = "\u{E896}";
    pub const LEAVE: &str = "\u{E898}";
    pub const STOP: &str = "\u{E71A}";
    pub const SEARCH: &str = "\u{E721}";
    pub const ADD: &str = "\u{E710}";
    pub const OUT: &str = "\u{E8A7}";
    pub const LIGHT: &str = "\u{E7B5}";
    pub const CLOSE: &str = "\u{E711}";
    pub const LESS: &str = "\u{E738}";
    pub const DELETE: &str = "\u{E74D}";
    pub const UP: &str = "\u{E74A}";
    pub const DOWN: &str = "\u{E74B}";
    pub const UNFOLD: &str = "\u{E740}";
    pub const FOLD: &str = "\u{E73F}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const GROUP: &str = "\u{F168}";
    pub const COPY: &str = "\u{E8C8}";
    pub const PAGE: &str = "\u{E8A5}";
    pub const CODE: &str = "\u{E943}";
    pub const TABLE: &str = "\u{E80A}";
    pub const TEST: &str = "\u{E9D5}";
    pub const LIST: &str = "\u{E8FD}";
    pub const PROJECT: &str = "\u{E7B8}";
    pub const DONE: &str = "\u{E930}";
    /// The same, filled: how a test went.
    pub const WELL: &str = "\u{EC61}";
    pub const BADLY: &str = "\u{EB90}";
    pub const WARNED: &str = "\u{E814}";
    pub const FAILED: &str = "\u{EA39}";
    pub const ERROR: &str = "\u{E783}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const INFO: &str = "\u{E946}";
    pub const LOCK: &str = "\u{E72E}";
    pub const LOOK: &str = "\u{E7B3}";
    pub const REPEAT: &str = "\u{E8EE}";
    pub const TIMER: &str = "\u{E916}";
    pub const COMMENT: &str = "\u{E90A}";
    pub const KEYBOARD: &str = "\u{E765}";
    pub const MOUSE: &str = "\u{E962}";
    pub const REPORT: &str = "\u{E9F9}";
    pub const POINTER: &str = "\u{E8B0}";
    pub const ACTIVITY: &str = "\u{E9D9}";
    pub const DISABLE: &str = "\u{E8D8}";
    pub const TAG: &str = "\u{E8EC}";
    pub const EDIT: &str = "\u{E70F}";
    pub const PICTURE: &str = "\u{E8B9}";
    pub const ACT: &str = "\u{E945}";
    pub const QUESTION: &str = "\u{E9CE}";
    pub const SHIELD: &str = "\u{E7EF}";
    pub const COLUMNS: &str = "\u{E8A9}";
    pub const LEFT: &str = "\u{E72B}";
    pub const RIGHT: &str = "\u{E72A}";
    pub const WALK: &str = "\u{E805}";
    pub const PIN: &str = "\u{E718}";
    pub const HIDE: &str = "\u{E8A0}";
    pub const HIDE_RIGHT: &str = "\u{E89F}";
    pub const TOOLBOX: &str = "\u{E71D}";
    pub const MORE: &str = "\u{E70D}";
    pub const CUT: &str = "\u{E8C6}";
    pub const PASTE: &str = "\u{E77F}";
    pub const TICK: &str = "\u{E73E}";
    pub const SUITE: &str = "\u{E821}";
    pub const APPS: &str = "\u{E756}";
    pub const SLIDERS: &str = "\u{E9E9}";
    pub const CONTROL: &str = "\u{E8A1}";
    pub const SUN: &str = "\u{E706}";
}

pub fn icon_font() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn symbol(icon: &str, size: f32, color: Color32) -> RichText {
    RichText::new(icon).font(FontId::new(size, icon_font())).color(color)
}

pub fn paint_symbol(painter: &egui::Painter, at: egui::Pos2, icon: &str, size: f32, color: Color32) {
    painter.text(at, egui::Align2::CENTER_CENTER, icon, FontId::new(size, icon_font()), color);
}

/// A button with an icon and a text.
pub fn button<'a>(icon: &'a str, text: &'a str) -> Button<'a> {
    Button::new((RichText::new(icon).font(FontId::new(14.0, icon_font())), text)).stroke(Stroke::new(1.0, look().line))
}

/// Where the keyboard is, when it is not one of egui.
pub fn keyboard_at(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(rect, 4.0, Stroke::new(2.0, look().accent), egui::StrokeKind::Inside);
}

/// Where the keyboard is, over what paints itself.
fn focus(painter: &egui::Painter, r: &Response, rect: Rect) {
    if r.has_focus() {
        painter.rect_stroke(rect, 4.0, Stroke::new(2.0, look().accent), egui::StrokeKind::Inside);
    }
}

/// What a screen reader says of something that paints itself.
fn said_of(ui: &Ui, r: &Response, kind: egui::Role, selected: bool, name: &str) {
    let on = ui.is_enabled();
    r.widget_info(|| egui::WidgetInfo::selected(kind, on, selected, name));
}

/// A box that is checked or not, with its text: the same as in the rows.
pub struct Check<'a> {
    on: &'a mut bool,
    text: egui::WidgetText,
}

impl<'a> Check<'a> {
    pub fn new(on: &'a mut bool, text: impl Into<egui::WidgetText>) -> Check<'a> {
        Check { on, text: text.into() }
    }
}

/// The same, in its place.
pub fn check(ui: &mut Ui, on: &mut bool, text: impl Into<egui::WidgetText>) -> Response {
    ui.add(Check::new(on, text))
}

fn paint_box(painter: &egui::Painter, area: Rect, on: bool) {
    painter.rect(area, 3.0, if on { look().primary } else { look().field }, Stroke::new(1.0, if on { look().primary } else { look().edge }), egui::StrokeKind::Inside);
    if on {
        paint_symbol(painter, area.center(), icon::TICK, 10.0, Color32::WHITE);
    }
}

impl egui::Widget for Check<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const BOX: f32 = 15.0;
        const GAP: f32 = 7.0;
        let text = self.text.into_galley(ui, None, (ui.available_width() - BOX - GAP).max(10.0), egui::TextStyle::Button);
        let size = vec2(BOX + GAP + text.size().x, text.size().y.max(ui.spacing().interact_size.y.min(22.0)));
        let (rect, mut r) = ui.allocate_exact_size(size, Sense::click());
        if r.clicked() {
            *self.on = !*self.on;
            r.mark_changed();
        }
        said_of(ui, &r, egui::Role::CheckBox, *self.on, text.text());
        let area = Rect::from_center_size(pos2(rect.left() + BOX / 2.0, rect.center().y), vec2(BOX, BOX));
        paint_box(ui.painter(), area, *self.on);
        if r.hovered() {
            ui.painter().rect_stroke(area, 3.0, Stroke::new(1.0, look().accent), egui::StrokeKind::Inside);
        }
        focus(ui.painter(), &r, rect.expand(3.0));
        ui.painter().galley(pos2(rect.left() + BOX + GAP, rect.center().y - text.size().y / 2.0), text, look().text);
        r
    }
}

/// The button that is expected to be pressed.
pub fn main_button<'a>(icon: &'a str, text: &'a str) -> Button<'a> {
    let white = Color32::WHITE;
    Button::new((symbol(icon, 14.0, white), RichText::new(text).color(white))).fill(look().primary)
}

/// A button with only an icon: its name and its keys are said on top of it.
pub fn tool(ui: &mut Ui, icon: &str, name: &str, keys: &str, on: bool) -> bool {
    let shade = if on { look().text } else { look().off };
    tool_with(ui, symbol(icon, 14.0, shade), name, keys, on, false)
}

/// The same, with a sign instead of an icon. `pressed` is for the ones that stay so.
pub fn sign_tool(ui: &mut Ui, sign: &str, name: &str, keys: &str, on: bool, pressed: bool) -> bool {
    let shade = if on { look().text } else { look().off };
    tool_with(ui, RichText::new(sign).font(FontId::monospace(if sign.chars().all(|c| c > '\u{2000}') { 19.0 } else { 14.0 })).color(shade), name, keys, on, pressed)
}

/// One of the bar at the top: as high as that is, and with its own colour when it can be pressed. `count` is said beside it.
#[allow(clippy::too_many_arguments)]
pub fn bar_tool(ui: &mut Ui, (height, big): (f32, f32), icon: &str, shade: Color32, name: &str, said: &str, keys: &str, on: bool, pressed: bool, count: usize) -> bool {
    let shade = if on { shade } else { look().off };
    let picture = symbol(icon, big, shade);
    let button = if count > 0 {
        Button::new((picture, RichText::new(if count > 99 { "99+".into() } else { count.to_string() }).font(FontId::new(12.0, bold())).color(shade)))
    } else {
        Button::new(picture)
    };
    let r = flat(ui, pressed, |ui| ui.add_enabled(on, button.min_size(vec2(height, height))));
    told(ui, r, name, said, keys)
}

/// Buttons without a frame until the mouse is on them.
pub fn flat<R>(ui: &mut Ui, pressed: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        (w.inactive.weak_bg_fill, w.inactive.bg_stroke) = (if pressed { look().selected } else { Color32::TRANSPARENT }, Stroke::NONE);
        (w.hovered.weak_bg_fill, w.hovered.bg_stroke) = (if pressed { look().selected } else { look().raised }, Stroke::new(1.0, look().line));
        (w.active.weak_bg_fill, w.active.bg_stroke) = (look().selected, Stroke::new(1.0, look().accent));
        // One that cannot be pressed is drawn as the text around it.
        (w.noninteractive.weak_bg_fill, w.noninteractive.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
        add(ui)
    }).inner
}

fn tool_with(ui: &mut Ui, text: RichText, name: &str, keys: &str, on: bool, pressed: bool) -> bool {
    let r = flat(ui, pressed, |ui| ui.add_enabled(on, Button::new(text).min_size(vec2(28.0, 26.0))));
    told(ui, r, name, name, keys)
}

/// The same, for a row of a list.
pub fn small_tool(ui: &mut Ui, icon: &str, name: &str, on: bool) -> bool {
    let shade = if on { look().text } else { look().off };
    let r = flat(ui, false, |ui| ui.add_enabled(on, Button::new(symbol(icon, 11.0, shade)).min_size(vec2(22.0, 20.0))));
    told(ui, r, name, name, "")
}

/// The same, over a row that is already there, at its end.
pub fn end_tool(ui: &mut Ui, row: Rect, icon: &str, name: &str) -> bool {
    place_tool(ui, row, 0, icon, look().dim, name)
}

/// The same with a colour, and in its place: 0 is the last one, 1 the one before it.
pub fn place_tool(ui: &mut Ui, row: Rect, place: u8, icon: &str, shade: Color32, name: &str) -> bool {
    let area = Rect::from_center_size(pos2(row.right() - 14.0 - 24.0 * f32::from(place), row.center().y), vec2(22.0, 20.0));
    let r = ui.interact(area, ui.scope_id().with(("end tool", name, row.top() as i32)), Sense::click());
    if r.hovered() {
        ui.painter().rect(area, 4.0, look().raised, Stroke::new(1.0, look().line), egui::StrokeKind::Inside);
    }
    paint_symbol(ui.painter(), area.center(), icon, 11.0, if r.hovered() && shade == look().dim { look().strong } else { shade });
    focus(ui.painter(), &r, area);
    said_of(ui, &r, egui::Role::Button, false, name);
    told(ui, r, name, name, "")
}

/// The same, inside a box of text, at its right.
pub fn box_tool(ui: &mut Ui, field: Rect, icon: &str, name: &str, said: &str) -> bool {
    let area = Rect::from_center_size(pos2(field.right() - 13.0, field.top() + field.height().min(28.0) / 2.0), vec2(18.0, 18.0));
    let r = ui.interact(area, ui.scope_id().with(("box tool", field.top() as i32)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter().rect_filled(area, 4.0, look().hover);
    }
    paint_symbol(ui.painter(), area.center(), icon, 9.0, if r.hovered() { look().strong } else { look().dim });
    told(ui, r, name, said, "")
}

/// A circle with a cross, that no font has.
pub fn paint_target(painter: &egui::Painter, at: egui::Pos2, shade: Color32) {
    let line = Stroke::new(1.3, shade);
    painter.circle_stroke(at, 4.6, line);
    for way in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
        painter.line_segment([at + way * 2.4, at + way * 7.6], line);
    }
}

/// A target that is dragged and not pressed. With a text, it is seen next to it.
pub fn target(ui: &mut Ui, text: &str, name: &str, said: &str, on: bool) -> Response {
    let shade = if on { look().text } else { look().off };
    let add = |ui: &mut Ui| {
        // The room of the target, that is drawn after.
        let room = symbol(icon::STOP, 14.0, Color32::TRANSPARENT);
        let b = if text.is_empty() { Button::new(room).min_size(vec2(28.0, 26.0)) } else { Button::new((room, text)) };
        ui.add_enabled(on, b.sense(egui::Sense::drag()))
    };
    let r = if text.is_empty() { flat(ui, false, add) } else { add(ui) };
    let at = if text.is_empty() { r.rect.center() } else { pos2(r.rect.left() + ui.spacing().button_padding.x + 7.0, r.rect.center().y) };
    paint_target(ui.painter(), at, shade);
    told(ui, r.clone(), name, said, "");
    r.on_hover_cursor(egui::CursorIcon::Grab)
}

/// Says what a button is, and its keys, on top of it.
pub fn told(_ui: &Ui, r: Response, _name: &str, said: &str, keys: &str) -> bool {
    #[cfg(test)]
    _ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", _name.to_string())), r.rect));
    let hint = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            ui.label(said);
            if !keys.is_empty() {
                ui.label(RichText::new(keys).small().color(look().dim));
            }
        });
    };
    r.on_hover_ui(hint).on_disabled_hover_ui(hint).clicked()
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windows = std::env::var("WINDIR").unwrap_or(r"C:\Windows".into());
    let mut add = |name: &str, file: &str, families: &[FontFamily]| {
        let data = std::fs::read(format!(r"{windows}\Fonts\{file}"));
        for family in families {
            // Without the font of Windows, the one that comes with the program.
            let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
            let list = fonts.families.entry(family.clone()).or_insert(fallback);
            if data.is_ok() {
                list.insert(0, name.into());
            }
        }
        if let Ok(d) = data {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(d)));
        }
    };
    add("segoe", "segoeui.ttf", &[FontFamily::Proportional]);
    add("segoe-bold", "seguisb.ttf", &[bold()]);
    add("consolas", "consola.ttf", &[FontFamily::Monospace]);
    // The one of Windows 11 before the one of Windows 10: they share the symbols.
    add("symbols 10", "segmdl2.ttf", &[icon_font()]);
    add("symbols 11", "SegoeIcons.ttf", &[icon_font()]);
    ctx.set_fonts(fonts);

    paint(ctx, false);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        // Room for the lists that unfold and for the small windows: with less, they grow little by little.
        s.spacing.default_area_size = vec2(800.0, 760.0);
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        for (_, font) in s.text_styles.iter_mut() {
            font.size = font.size.max(12.0);
        }
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.0));
    });
}

/// Puts one of the two sets of colours.
pub fn paint(ctx: &egui::Context, light: bool) {
    IS_LIGHT.store(light, Ordering::Relaxed);
    #[cfg(test)]
    OWN_IS_LIGHT.set(light);
    let c = look();
    let (theme, mut v) = if light { (egui::Theme::Light, egui::Visuals::light()) } else { (egui::Theme::Dark, egui::Visuals::dark()) };
    ctx.set_theme(theme);
    v.panel_fill = c.panel;
    v.window_fill = c.panel;
    v.window_stroke = Stroke::new(1.0, c.line);
    v.extreme_bg_color = c.field;
    v.override_text_color = Some(c.text);
    v.weak_text_color = Some(c.dim);
    v.selection.bg_fill = c.selected;
    v.selection.stroke.color = c.strong;
    v.hyperlink_color = c.accent;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
    v.widgets.inactive.weak_bg_fill = c.raised;
    v.widgets.inactive.bg_fill = c.raised;
    v.widgets.hovered.weak_bg_fill = if light { rgb(0xD3E4EF) } else { rgb(0x2D3542) };
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.expansion = 0.0;
    // Also what has the focus of the keyboard.
    v.widgets.active.weak_bg_fill = c.selected;
    v.widgets.active.bg_stroke = Stroke::new(1.0, c.accent);
    // A box where something is written needs its edge; the buttons have another one.
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, c.edge);
    if light {
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, c.accent);
    }
    ctx.set_visuals_of(theme, v);
}

/// Colours of the title of the windows: with those of Windows it may be dark over dark, or light over light. The small ones open later, so each one
/// is painted when it is first seen, and all of them again with another theme.
#[cfg(not(test))]
pub fn title_bar() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
    thread_local! {
        /// The windows that are painted, and whether they are light.
        static DONE: std::cell::RefCell<std::collections::HashMap<usize, bool>> = Default::default();
    }
    unsafe extern "system" fn paint(window: HWND, seen: LPARAM) -> windows_sys::core::BOOL {
        // The list of this call, that is alive until it ends.
        unsafe { (*(seen as *mut Vec<usize>)).push(window as usize) };
        let light = is_light();
        if DONE.with_borrow_mut(|d| d.insert(window as usize, light)) == Some(light) {
            return 1;
        }
        for (what, colour) in [(DWMWA_CAPTION_COLOR, look().panel), (DWMWA_TEXT_COLOR, look().text)] {
            let value = u32::from(colour.r()) | u32::from(colour.g()) << 8 | u32::from(colour.b()) << 16;
            // Windows 10 does not know them, and says so without doing anything.
            unsafe { DwmSetWindowAttribute(window, what as u32, (&raw const value).cast(), 4) };
        }
        1
    }
    let mut seen: Vec<usize> = Vec::new();
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(paint), &raw mut seen as LPARAM) };
    // Windows may give the number of a closed one to another.
    DONE.with_borrow_mut(|d| d.retain(|w, _| seen.contains(w)));
}

/// Text of a single line that ends in "…" when it does not fit.
#[derive(Default)]
pub struct Line(pub LayoutJob);

impl Line {
    pub fn add(&mut self, text: &str, font: FontId, color: Color32) -> &mut Line {
        // The job is one line: a break would hide the rest.
        let text = text.replace(['\r', '\n', '\t'], " ");
        self.0.append(&text, 0.0, egui::TextFormat { font_id: font, color, valign: egui::Align::Center, ..Default::default() });
        self
    }
    pub fn plain(&mut self, text: &str, color: Color32) -> &mut Line {
        self.add(text, FontId::proportional(14.0), color)
    }
    pub fn strong(&mut self, text: &str, color: Color32) -> &mut Line {
        self.add(text, FontId::new(14.0, bold()), color)
    }
    /// Another colour for what it says first.
    pub fn shade(&mut self, color: Color32) {
        if let Some(s) = self.0.sections.first_mut() {
            s.format.color = color;
        }
    }

    pub fn small(&mut self, text: &str, color: Color32) -> &mut Line {
        self.add(text, FontId::proportional(12.0), color)
    }
}

/// One of the views of the same thing, side by side. Says whether it has been pressed.
pub fn side(ui: &mut Ui, icon: &str, name: &str, current: bool) -> bool {
    side_or_icon(ui, icon, name, current, true)
}

/// The same for all of them, one after another: without room for their names, only the current one says its own. Gives the one that has been pressed.
pub fn sides(ui: &mut Ui, all: &[(&str, String, bool)]) -> Option<usize> {
    let wide: f32 = all.iter().map(|(_, name, _)| ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.0), look().dim).size().x + 46.0).sum();
    let named = wide <= ui.available_width();
    let mut pressed = None;
    for (i, (icon, name, current)) in all.iter().enumerate() {
        if side_or_icon(ui, icon, name, *current, named || *current) {
            pressed = Some(i);
        }
    }
    pressed
}

fn side_or_icon(ui: &mut Ui, icon: &str, name: &str, current: bool, named: bool) -> bool {
    if !named {
        let (rect, r) = ui.allocate_exact_size(vec2(36.0, 27.0), Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(rect, 0.0, look().hover);
        }
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, look().line));
        paint_symbol(ui.painter(), rect.center(), icon, 13.0, look().dim);
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", name.to_string())), rect));
        focus(ui.painter(), &r, rect);
        said_of(ui, &r, egui::Role::Tab, false, name);
        return r.on_hover_text(name).clicked();
    }
    let text = ui.painter().layout_no_wrap(name.into(), FontId::proportional(13.0), if current { look().strong } else { look().dim });
    let (rect, r) = ui.allocate_exact_size(vec2(text.size().x + 46.0, 27.0), Sense::click());
    let painter = ui.painter_at(rect);
    if current || r.hovered() {
        painter.rect_filled(rect, 0.0, if current { look().back } else { look().hover });
    }
    if current {
        painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(2.0, look().accent));
    }
    painter.vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, look().line));
    paint_symbol(&painter, pos2(rect.left() + 18.0, rect.center().y), icon, 13.0, if current { look().accent } else { look().dim });
    painter.galley(pos2(rect.left() + 32.0, rect.center().y - text.size().y / 2.0), text, look().text);
    focus(&painter, &r, rect);
    said_of(ui, &r, egui::Role::Tab, current, name);
    r.clicked()
}

/// A tab with a line below. Whether it has been pressed.
pub fn under_tab(ui: &mut Ui, name: &str, current: bool) -> bool {
    let text = ui.painter().layout_no_wrap(name.into(), if current { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) }, if current { look().strong } else { look().dim });
    let (rect, r) = ui.allocate_exact_size(vec2(text.size().x + 8.0, 30.0), Sense::click());
    if current || r.hovered() {
        ui.painter().hline(rect.x_range(), rect.bottom() + 2.0, Stroke::new(2.0, if current { look().accent } else { look().line }));
    }
    ui.painter().galley(pos2(rect.left() + 4.0, rect.center().y - text.size().y / 2.0), text, look().text);
    focus(ui.painter(), &r, rect);
    said_of(ui, &r, egui::Role::Tab, current, name);
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// How a row of a list looks.
#[derive(Default)]
pub struct Row {
    pub depth: usize,
    /// Something in it is wrong: all of it stands out.
    pub wrong: bool,
    /// It has just come: how much it stands out, from 0 to 1.
    pub fresh: f32,
    /// Open or closed, when it has something inside.
    pub fold: Option<bool>,
    pub selected: bool,
    pub mark: Color32,
    /// Icon with the colour of the mark; without it, a dot.
    pub icon: &'static str,
    pub number: Option<usize>,
    /// A run stops there.
    pub stop: bool,
    /// A run is stopped there: it is what it was going to do, or only what called it.
    pub halted: Option<bool>,
    /// In a list where nothing unfolds: without the room for it.
    pub tight: bool,
    /// A box to say whether it runs.
    pub check: Option<bool>,
    /// Another one after it, in a table.
    pub second: Option<bool>,
    /// Width of the column of each box in a table; 0 when it is only beside the name.
    pub wide: f32,
    /// Said at the end of the row.
    pub right: String,
    /// Its colour, when it is not the usual one.
    pub tag: Option<Color32>,
    pub line: Line,
    /// Other columns: where each one begins, from the left of the row, and what it says.
    pub cells: Vec<(f32, Line)>,
    /// How many places of `place_tool` there are at its end.
    pub buttons: u8,
}

/// How far the name of a row of a tree begins, after its boxes.
pub fn before_name(depth: usize) -> f32 {
    6.0 + depth as f32 * INDENT + 18.0 + 21.0
}

impl Row {
    /// One that is in no tree.
    pub fn flat(icon: &'static str, mark: Color32, line: Line) -> Row {
        Row { mark, icon, tight: true, line, ..Default::default() }
    }
}

pub struct RowResponse {
    pub response: Response,
    pub fold_clicked: bool,
    pub check_clicked: bool,
    pub second_clicked: bool,
    /// In its number, or before it.
    pub number_clicked: bool,
    /// The texts that did not fit, whole.
    pub cut: Vec<String>,
}

impl RowResponse {
    /// What is said of the row when the mouse is on it: first, whole, what did not fit.
    pub fn hint(&self, hint: String) -> String {
        let cut: Vec<&str> = self.cut.iter().map(|t| t.trim()).filter(|t| !hint.lines().any(|l| l == *t)).chain(Some(hint.as_str()).filter(|h| !h.is_empty())).collect();
        cut.join("\n")
    }
}

/// Brings a row of a list into view, in the middle when it was not there. `first` is the first one painted.
pub fn show_row(ui: &Ui, at: usize, first: usize) {
    let area = ui.min_rect();
    let rect = Rect::from_min_size(pos2(area.left(), area.top() + (at as f32 - first as f32) * ROW), vec2(1.0, ROW));
    let seen = ui.clip_rect().y_range().contains(rect.top()) && ui.clip_rect().y_range().contains(rect.bottom());
    ui.scroll_to_rect(rect, (!seen).then_some(egui::Align::Center));
}

/// Over what has just come to a list: how much it stands out, from 0 to 1.
pub fn just_come(painter: &egui::Painter, rect: Rect, fresh: f32) {
    painter.rect_filled(rect, 0.0, look().good.gamma_multiply(0.28 * fresh));
    painter.rect_filled(Rect::from_min_size(rect.min, vec2(4.0, rect.height())), 0.0, look().good.gamma_multiply(fresh));
}

/// Where a run is stopped.
pub fn halt_arrow(painter: &egui::Painter, c: egui::Pos2) {
    let points = vec![c + vec2(-6.0, -2.0), c + vec2(0.0, -2.0), c + vec2(0.0, -5.0), c + vec2(6.0, 0.0), c + vec2(0.0, 5.0), c + vec2(0.0, 2.0), c + vec2(-6.0, 2.0)];
    painter.add(egui::Shape::Path(egui::epaint::PathShape { points, closed: true, fill: Color32::from_rgb(0xF2, 0xC0, 0x2E), stroke: Stroke::new(1.0, Color32::from_rgb(0x8A, 0x65, 0x00)).into() }));
}

/// What says whether something is folded.
pub fn fold_mark(painter: &egui::Painter, c: egui::Pos2, open: bool) {
    let points = if open {
        vec![c + vec2(-4.0, -2.0), c + vec2(0.0, 2.5), c + vec2(4.0, -2.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(2.5, 0.0), c + vec2(-2.0, 4.0)]
    };
    painter.line(points, Stroke::new(1.5, look().dim));
}

pub fn row(ui: &mut Ui, row: Row) -> RowResponse {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    response.widget_info(|| {
        let text = std::iter::once(&row.line).chain(row.cells.iter().map(|c| &c.1)).map(|l| l.0.text.trim()).filter(|t| !t.is_empty()).chain(Some(row.right.as_str()).filter(|t| !t.is_empty())).collect::<Vec<_>>().join(", ");
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, row.selected, text)
    });
    let back = if row.halted == Some(true) { Some(look().found) } else if row.halted.is_some() { Some(look().notice) } else if row.wrong { Some(look().alarm) } else if row.selected { Some(look().selected) } else if response.hovered() { Some(look().hover) } else { None };
    if let Some(c) = back {
        painter.rect_filled(rect, 4.0, c);
    }
    if row.fresh > 0.0 {
        just_come(&painter, rect, row.fresh);
    }
    if row.wrong {
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 1.0, look().bad);
        // The chosen one is still red, with a frame.
        if row.selected {
            painter.rect_stroke(rect, 4.0, Stroke::new(2.0, look().bad), egui::StrokeKind::Inside);
        }
    }
    let mut x = rect.left() + 6.0;
    if row.stop {
        painter.circle_filled(pos2(rect.left() + 9.0, rect.center().y), 5.0, look().bad);
    }
    if row.halted.is_some() {
        halt_arrow(&painter, pos2(rect.left() + 9.0, rect.center().y));
    }
    if let Some(n) = row.number {
        painter.text(pos2(x + 28.0, rect.center().y), egui::Align2::RIGHT_CENTER, n, FontId::proportional(12.0), look().faint);
        x += 38.0;
    }
    let mut boxes = [Rect::NOTHING; 2];
    let (middle, width) = if row.wide > 0.0 { (row.wide / 2.0, row.wide) } else { (9.0, 28.0) };
    for (on, area) in [row.check, row.second].into_iter().zip(&mut boxes) {
        let Some(on) = on else { continue };
        *area = Rect::from_center_size(pos2(x + middle, rect.center().y), vec2(15.0, 15.0));
        paint_box(&painter, *area, on);
        x += width;
    }
    for i in 0..row.depth {
        let guide = x + i as f32 * INDENT + 7.0;
        painter.vline(guide, rect.y_range(), Stroke::new(1.0, look().line));
    }
    x += row.depth as f32 * INDENT;
    let hit = Rect::from_min_max(pos2(x - 3.0, rect.top()), pos2(x + 17.0, rect.bottom()));
    if let Some(open) = row.fold {
        let c = pos2(x + 7.0, rect.center().y);
        fold_mark(&painter, c, open);
    }
    if !row.tight {
        x += 18.0;
    }
    if row.icon.is_empty() {
        painter.circle_filled(pos2(x + 3.0, rect.center().y), 3.5, row.mark);
        x += 14.0;
    } else {
        paint_symbol(&painter, pos2(x + 7.0, rect.center().y), row.icon, 13.5, row.mark);
        x += 21.0;
    }
    let mut end = rect.right() - 6.0;
    if !row.right.is_empty() {
        let shade = row.tag.unwrap_or(look().dim);
        let text = painter.layout_no_wrap(row.right, FontId::proportional(12.0), shade);
        end -= text.size().x;
        painter.galley(pos2(end, rect.center().y - text.size().y / 2.0), text, shade);
        end -= 12.0;
    }
    if row.buttons > 0 {
        end = end.min(rect.right() - 6.0 - 24.0 * f32::from(row.buttons));
    }
    let mut cut = Vec::new();
    let starts: Vec<f32> = row.cells.iter().map(|c| rect.left() + c.0).collect();
    let texts = std::iter::once((x, row.line)).chain(row.cells.into_iter().map(|(at, l)| (rect.left() + at + 7.0, l)));
    for (i, (from, line)) in texts.enumerate() {
        let to = starts.get(i).map_or(end, |s| s - 5.0);
        if i > 0 {
            painter.vline(starts[i - 1], rect.y_range(), Stroke::new(1.0, look().line));
        }
        let mut job = line.0;
        job.wrap = egui::text::TextWrapping { max_width: (to - from).max(10.0), max_rows: 1, break_anywhere: true, ..Default::default() };
        let galley = painter.layout_job(job);
        if galley.elided {
            cut.push(galley.text().to_string());
        }
        painter.galley(pos2(from, rect.center().y - galley.size().y / 2.0), galley, look().text);
    }
    focus(&painter, &response, rect);
    let on_fold = row.fold.is_some() && response.interact_pointer_pos().is_some_and(|p| hit.contains(p));
    let [on_check, on_second] = [(row.check, boxes[0]), (row.second, boxes[1])].map(|(b, area)| b.is_some() && response.interact_pointer_pos().is_some_and(|p| area.expand(5.0).contains(p)));
    let on_number = row.number.is_some() && response.interact_pointer_pos().is_some_and(|p| p.x < rect.left() + 38.0);
    RowResponse {
        cut,
        number_clicked: response.clicked() && on_number,
        check_clicked: response.clicked() && on_check, second_clicked: response.clicked() && on_second,
        fold_clicked: row.fold.is_some() && (response.clicked() && on_fold || response.double_clicked() && !on_fold && !on_check && !on_second), response,
    }
}
