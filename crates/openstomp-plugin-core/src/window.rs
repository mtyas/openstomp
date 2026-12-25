//! The plugin window: the pedal, drawn at 640 x 480 and scaled to the window's size.
//!
//! Knobs and sliders all work the same way: drag (Shift for fine steps), scroll, double-click for the
//! default, click the number to type one, right-click for a menu. What the firmware doesn't use, or the
//! expression pedal has taken over, is drawn faintly.

use crate::{PedalParams, Shared, SCOPE_LEN};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui, resizable_window::ResizableWindow};
use openstomp_host::EffectMeta;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 480.0;

const BACK: egui::Color32 = egui::Color32::from_rgb(22, 24, 27);
const WELL: egui::Color32 = egui::Color32::from_rgb(15, 17, 19);
const RAISED: egui::Color32 = egui::Color32::from_rgb(36, 39, 43);
const LINE: egui::Color32 = egui::Color32::from_rgb(56, 60, 66);
const TEXT: egui::Color32 = egui::Color32::from_rgb(226, 223, 216);
const DIM: egui::Color32 = egui::Color32::from_rgb(142, 146, 152);
const FAINT: egui::Color32 = egui::Color32::from_rgb(78, 82, 88);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(224, 168, 84);
const ALERT: egui::Color32 = egui::Color32::from_rgb(214, 100, 80);

/// A value being typed: which control, the text so far, and whether its box is new (needs the focus).
struct Typing {
    control: usize,
    text: String,
    fresh: bool,
}

#[derive(Default)]
struct Gui {
    path_text: String,
    initialised: bool,
    builtins: Vec<EffectMeta>,
    typing: Option<Typing>,
    fsw2_down: bool,
    watch: bool,
    watched: Option<PathBuf>,
    last_mtime: Option<SystemTime>,
    pending_mtime: Option<SystemTime>,
    last_poll: Option<Instant>,
}

fn mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Gui {
    fn open(&mut self, params: &PedalParams, shared: &Shared) {
        self.initialised = true;
        self.builtins = openstomp_host::builtin_metas();
        let spec = params.firmware.lock().map(|g| g.clone()).unwrap_or_default();
        if std::path::Path::new(&spec).is_file() {
            let p = PathBuf::from(&spec);
            self.last_mtime = mtime(&p);
            self.watched = Some(p);
            self.path_text = spec.clone();
        }
        // The audio side normally has it already; loading it again would cut off an echo's tail.
        let loaded = shared.meta.lock().map(|m| m.is_some()).unwrap_or(false);
        if !loaded && !shared.load(&spec) {
            shared.load(crate::DEFAULT_FIRMWARE);
        }
    }

    fn choose(&mut self, params: &PedalParams, shared: &Shared, spec: &str) {
        if !shared.load(spec) {
            return;
        }
        if let Ok(mut g) = params.firmware.lock() {
            *g = spec.to_string();
        }
        let p = PathBuf::from(spec);
        self.pending_mtime = None;
        if p.is_file() {
            self.last_mtime = mtime(&p);
            self.watched = Some(p);
        } else {
            self.watched = None;
        }
    }

    /// Hot reload: look at the file twice a second, and load it once it has stopped changing.
    fn poll_file(&mut self, shared: &Shared) {
        let due = self.last_poll.map(|t| t.elapsed() > Duration::from_millis(500)).unwrap_or(true);
        if !self.watch || !due {
            return;
        }
        self.last_poll = Some(Instant::now());
        let Some(p) = self.watched.clone() else { return };
        let now = mtime(&p);
        if now.is_none() || now == self.last_mtime {
            return;
        }
        if now == self.pending_mtime {
            self.last_mtime = now;
            self.pending_mtime = None;
            shared.load(&p.to_string_lossy());
        } else {
            self.pending_mtime = now;
        }
    }
}

/// Whether the expression pedal, when plugged in, takes over this knob (0 to 3) in this firmware.
/// Firmware says so in its texts: "overrides knob 4" for the pedal, or "(no pedal)" on the knob.
pub(crate) fn pedal_replaces(meta: &EffectMeta, knob: usize) -> bool {
    meta.expression.contains(&format!("overrides knob {}", knob + 1)) || meta.knob_label(knob).contains("(no pedal)")
}

fn set(setter: &ParamSetter, param: &FloatParam, normalized: f32) {
    setter.begin_set_parameter(param);
    setter.set_parameter_normalized(param, normalized.clamp(0.0, 1.0));
    setter.end_set_parameter(param);
}

fn set_bool(setter: &ParamSetter, param: &BoolParam, value: bool) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

/// The drawing surface: positions in the 640 x 480 design, `k` screen points per unit.
struct Panel<'a> {
    ui: &'a mut egui::Ui,
    origin: egui::Pos2,
    k: f32,
}

impl Panel<'_> {
    fn pos(&self, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(self.origin.x + x * self.k, self.origin.y + y * self.k)
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_max(self.pos(x, y), self.pos(x + w, y + h))
    }
    fn font(&self, size: f32) -> egui::FontId {
        egui::FontId::proportional((size * self.k * 2.0).round() / 2.0)
    }
    fn stroke(&self, width: f32, color: egui::Color32) -> egui::Stroke {
        egui::Stroke::new(width * self.k, color)
    }
    fn hit(&self, rect: egui::Rect, name: &str, index: usize, sense: egui::Sense) -> egui::Response {
        self.ui.interact(rect, self.ui.id().with((name, index)), sense)
    }
    fn fill(&self, rect: egui::Rect, radius: f32, color: egui::Color32) {
        self.ui.painter().rect_filled(rect, radius * self.k, color);
    }
    /// One line of text, made smaller if it is wider than `max` design units.
    fn text(&self, x: f32, y: f32, anchor: egui::Align2, size: f32, color: egui::Color32, max: f32, text: &str) {
        let painter = self.ui.painter();
        let wide = painter.layout_no_wrap(text.to_string(), self.font(size), color).size().x;
        let fitted = if wide > max * self.k { size * max * self.k / wide } else { size };
        painter.text(self.pos(x, y), anchor, text, self.font(fitted.max(7.0)), color);
    }

    /// The number of a control: click it to type.
    #[allow(clippy::too_many_arguments)]
    fn value(&mut self, setter: &ParamSetter, typing: &mut Option<Typing>, control: usize, param: &FloatParam, rect: egui::Rect, used: bool) {
        let font = self.font(12.0);
        if let Some(t) = typing.as_mut().filter(|t| t.control == control) {
            let edit = egui::TextEdit::singleline(&mut t.text).font(font).horizontal_align(egui::Align::Center);
            let resp = self.ui.put(rect, edit);
            if t.fresh {
                t.fresh = false;
                resp.request_focus();
            } else if resp.lost_focus() {
                let cancelled = self.ui.input(|i| i.key_pressed(egui::Key::Escape));
                if !cancelled {
                    if let Some(v) = param.string_to_normalized_value(&t.text) {
                        set(setter, param, v);
                    }
                }
                *typing = None;
            }
            return;
        }
        let text = param.normalized_value_to_string(param.unmodulated_normalized_value(), true);
        let resp = self.hit(rect, "value", control, egui::Sense::click());
        if resp.hovered() {
            self.fill(rect, 3.0, RAISED);
        }
        self.ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &text, font, if used { TEXT } else { FAINT });
        if resp.clicked() {
            *typing = Some(Typing { control, text, fresh: true });
        }
        let _ = resp.on_hover_text("Click to type a value");
    }

    /// What every knob and slider does besides dragging: scroll, double-click, right-click.
    fn extras(&self, setter: &ParamSetter, typing: &mut Option<Typing>, control: usize, param: &FloatParam, resp: &egui::Response) {
        let now = param.unmodulated_normalized_value();
        if resp.hovered() {
            let (scroll, fine) = self.ui.input(|i| (i.raw_scroll_delta.y + i.raw_scroll_delta.x, i.modifiers.shift));
            if scroll != 0.0 {
                set(setter, param, now + scroll / if fine { 5000.0 } else { 1000.0 });
            }
        }
        if resp.double_clicked() {
            set(setter, param, param.default_normalized_value());
        }
        resp.context_menu(|ui| {
            if ui.button("Type a value").clicked() {
                *typing = Some(Typing { control, text: param.normalized_value_to_string(now, true), fresh: true });
                ui.close_menu();
            }
            if ui.button("Back to the default").clicked() {
                set(setter, param, param.default_normalized_value());
                ui.close_menu();
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn knob(&mut self, setter: &ParamSetter, typing: &mut Option<Typing>, index: usize, param: &FloatParam, label: &str, taken: bool, cx: f32, cy: f32) {
        let used = !label.is_empty() && !taken;
        let r = 27.0;
        let resp = self.hit(self.rect(cx - 36.0, cy - 34.0, 72.0, 68.0), "knob", index, egui::Sense::click_and_drag());
        if resp.drag_started() {
            setter.begin_set_parameter(param);
        }
        if resp.dragged() {
            let fine = self.ui.input(|i| i.modifiers.shift);
            let step = -resp.drag_delta().y / (160.0 * self.k) * if fine { 0.2 } else { 1.0 };
            setter.set_parameter_normalized(param, (param.unmodulated_normalized_value() + step).clamp(0.0, 1.0));
        }
        if resp.drag_stopped() {
            setter.end_set_parameter(param);
        }
        self.extras(setter, typing, index, param, &resp);

        let v = param.unmodulated_normalized_value();
        let c = self.pos(cx, cy);
        let point = |at: f32, radius: f32| {
            // 7 o'clock to 5 o'clock
            let a = (-225.0f32 + 270.0 * at).to_radians();
            c + egui::vec2(a.cos(), a.sin()) * (radius * self.k)
        };
        let arc = |from: f32, to: f32| -> Vec<egui::Pos2> { (0..=40).map(|i| point(from + (to - from) * i as f32 / 40.0, r + 5.0)).collect() };
        let painter = self.ui.painter();
        painter.line(arc(0.0, 1.0), self.stroke(3.0, RAISED));
        if v > 0.002 {
            painter.line(arc(0.0, v), self.stroke(3.0, if used { ACCENT } else { FAINT }));
        }
        let lit = resp.hovered() || resp.dragged();
        painter.circle_filled(c, r * self.k, if lit { LINE } else { RAISED });
        painter.line_segment([point(v, r * 0.4), point(v, r - 4.0)], self.stroke(3.0, if used { TEXT } else { FAINT }));
        // Where the host's modulation has it now (CLAP)
        let live = param.modulated_normalized_value();
        if (live - v).abs() > 0.002 {
            painter.circle_filled(point(live, r + 5.0), 3.5 * self.k, TEXT);
        }

        self.text(cx, cy + 41.0, egui::Align2::CENTER_CENTER, 13.0, if used { TEXT } else { FAINT }, 144.0, if label.is_empty() { "Not used" } else { label });
        let rect = self.rect(cx - 30.0, cy + 50.0, 60.0, 17.0);
        self.value(setter, typing, index, param, rect, used);
        let _ = resp.on_hover_text(if label.is_empty() {
            "This firmware doesn't use this knob"
        } else if taken {
            "The expression pedal has taken this over"
        } else {
            "Drag or scroll. Shift: fine steps. Double-click: default. Right-click: menu"
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn slider(&mut self, setter: &ParamSetter, typing: &mut Option<Typing>, index: usize, param: &FloatParam, x: f32, y: f32, w: f32, used: bool, tip: &str) {
        let resp = self.hit(self.rect(x - 5.0, y - 9.0, w + 10.0, 18.0), "slider", index, egui::Sense::click_and_drag());
        let left = self.pos(x, y).x;
        let at = resp.interact_pointer_pos().map(|p| ((p.x - left) / (w * self.k)).clamp(0.0, 1.0));
        if resp.drag_started() {
            setter.begin_set_parameter(param);
        }
        if resp.dragged() {
            if self.ui.input(|i| i.modifiers.shift) {
                let step = resp.drag_delta().x / (w * self.k) * 0.2;
                setter.set_parameter_normalized(param, (param.unmodulated_normalized_value() + step).clamp(0.0, 1.0));
            } else if let Some(at) = at {
                setter.set_parameter_normalized(param, at);
            }
        }
        if resp.drag_stopped() {
            setter.end_set_parameter(param);
        }
        if resp.clicked() && !resp.double_clicked() {
            if let Some(at) = at {
                set(setter, param, at);
            }
        }
        self.extras(setter, typing, index, param, &resp);

        let v = param.unmodulated_normalized_value();
        self.fill(self.rect(x, y - 2.0, w, 4.0), 2.0, RAISED);
        self.fill(self.rect(x, y - 2.0, w * v, 4.0), 2.0, if used { ACCENT } else { FAINT });
        self.ui.painter().circle_filled(self.pos(x + w * v, y), 5.5 * self.k, if used { TEXT } else { FAINT });
        let rect = self.rect(x + w + 10.0, y - 8.5, 56.0, 17.0);
        self.value(setter, typing, index, param, rect, used);
        let _ = resp.on_hover_text(tip);
    }

    fn switch(&self, name: &str, on: bool, label: &str, x: f32, y: f32, w: f32, tip: &str) -> bool {
        let resp = self.hit(self.rect(x, y - 9.0, w, 18.0), name, 0, egui::Sense::click());
        self.fill(self.rect(x, y - 6.0, 22.0, 12.0), 6.0, if on { ACCENT.gamma_multiply(0.55) } else { RAISED });
        self.ui.painter().circle_filled(self.pos(if on { x + 16.0 } else { x + 6.0 }, y), 4.5 * self.k, if on { TEXT } else { DIM });
        self.text(x + 29.0, y, egui::Align2::LEFT_CENTER, 12.0, if on || resp.hovered() { TEXT } else { DIM }, w - 29.0, label);
        let clicked = resp.clicked();
        let _ = resp.on_hover_text(tip);
        clicked
    }

    fn button(&self, name: &str, index: usize, rect: egui::Rect, on: bool, label: &str, tip: &str) -> bool {
        let resp = self.hit(rect, name, index, egui::Sense::click());
        let color = if on { ACCENT.gamma_multiply(0.25) } else if resp.hovered() { LINE } else { RAISED };
        self.fill(rect, 4.0, color);
        self.ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, self.font(12.5), if on { ACCENT } else { TEXT });
        let clicked = resp.clicked();
        let _ = resp.on_hover_text(tip);
        clicked
    }

    fn footswitch(&self, name: &str, lit: bool, caption: &str, used: bool, cx: f32, cy: f32, tip: &str) -> egui::Response {
        let resp = self.hit(self.rect(cx - 28.0, cy - 26.0, 56.0, 52.0), name, 0, egui::Sense::click_and_drag());
        let painter = self.ui.painter();
        let c = self.pos(cx, cy);
        painter.circle_filled(c, 24.0 * self.k, LINE);
        let cap = if resp.is_pointer_button_down_on() { 17.0 } else { 19.0 };
        painter.circle_filled(c, cap * self.k, if resp.hovered() { FAINT } else { RAISED });
        painter.circle_filled(self.pos(cx + 36.0, cy - 16.0), 4.0 * self.k, if lit { ACCENT } else { WELL });
        painter.circle_stroke(self.pos(cx + 36.0, cy - 16.0), 4.0 * self.k, self.stroke(1.0, LINE));
        self.text(cx, cy + 36.0, egui::Align2::CENTER_CENTER, 12.0, if used { TEXT } else { FAINT }, 140.0, caption);
        resp.on_hover_text(tip)
    }

    /// The last few seconds: what goes in (grey line) and what comes out (amber), -60 to 0 dB, with meters.
    /// Returns whether anything is sounding.
    fn picture(&self, shared: &Shared, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.fill(self.rect(x, y, w, h), 5.0, WELL);
        let height = |level: f32| (1.0 + 20.0 * level.max(1.0e-6).log10() / 60.0).clamp(0.0, 1.0);
        let (gx, gy, gw, gh) = (x + 34.0, y + 8.0, w - 74.0, h - 16.0);
        let painter = self.ui.painter();
        for db in [-20.0f32, -40.0] {
            let line = gy - db / 60.0 * gh;
            painter.line_segment([self.pos(gx, line), self.pos(gx + gw, line)], self.stroke(1.0, RAISED));
        }
        let mut input = Vec::with_capacity(SCOPE_LEN);
        let mut output = Vec::with_capacity(SCOPE_LEN);
        let (mut last_in, mut last_out) = (0.0f32, 0.0f32);
        for i in 0..SCOPE_LEN {
            let (a, b) = shared.scope.get(i);
            let px = gx + gw * i as f32 / (SCOPE_LEN - 1) as f32;
            input.push(self.pos(px, gy + gh * (1.0 - height(a))));
            let top = self.pos(px, gy + gh * (1.0 - height(b)));
            painter.line_segment([self.pos(px, gy + gh), top], self.stroke(gw / SCOPE_LEN as f32, ACCENT.gamma_multiply(0.22)));
            output.push(top);
            if i + 8 >= SCOPE_LEN {
                last_in = last_in.max(a);
                last_out = last_out.max(b);
            }
        }
        painter.line(input, self.stroke(1.2, DIM));
        painter.line(output, self.stroke(1.6, ACCENT));
        for (i, (level, color)) in [(last_in, DIM), (last_out, ACCENT)].into_iter().enumerate() {
            let mx = x + w - 30.0 + 13.0 * i as f32;
            self.fill(self.rect(mx, gy, 8.0, gh), 2.0, RAISED);
            let lit = gh * height(level);
            self.fill(self.rect(mx, gy + gh - lit, 8.0, lit), 2.0, if level >= 1.0 { ALERT } else { color });
        }
        self.text(x + 8.0, gy + 5.0, egui::Align2::LEFT_CENTER, 10.5, DIM, 24.0, "In");
        self.text(x + 8.0, gy + 19.0, egui::Align2::LEFT_CENTER, 10.5, ACCENT, 24.0, "Out");
        last_in > 1.0e-4 || last_out > 1.0e-4
    }
}

fn draw(ui: &mut egui::Ui, setter: &ParamSetter, gui: &mut Gui, params: &PedalParams, shared: &Shared) -> bool {
    let area = ui.max_rect();
    let k = (area.width() / WIDTH).min(area.height() / HEIGHT).max(0.1);
    let origin = area.min + egui::vec2(area.width() - WIDTH * k, area.height() - HEIGHT * k) * 0.5;
    ui.painter().rect_filled(area, 0.0, BACK);
    let mut p = Panel { ui, origin, k };
    let left = egui::Align2::LEFT_CENTER;

    let meta = shared.meta.lock().ok().and_then(|m| m.clone());
    let id = meta.as_ref().map(|m| m.id.clone()).unwrap_or_default();

    // Title and messages
    p.text(16.0, 24.0, left, 19.0, TEXT, 200.0, "OpenStomp");
    let broken = shared.poisoned.load(Ordering::Relaxed);
    let status = if broken { "This firmware crashed: the sound goes straight through. Load it again".to_string() } else { shared.status.lock().map(|s| s.clone()).unwrap_or_default() };
    let bad = broken || status.starts_with("load failed");
    p.text(624.0, 24.0, egui::Align2::RIGHT_CENTER, 11.5, if bad { ALERT } else { DIM }, 460.0, &status);

    // Built-in firmware
    let mut chosen = None;
    let count = gui.builtins.len().max(1) as f32;
    let width = (608.0 - 6.0 * (count - 1.0)) / count;
    for (i, m) in gui.builtins.iter().enumerate() {
        let rect = p.rect(16.0 + i as f32 * (width + 6.0), 44.0, width, 26.0);
        if p.button("builtin", i, rect, gui.watched.is_none() && m.id == id, &m.name, &m.description) {
            chosen = Some(m.id.clone());
        }
    }
    if let Some(m) = &meta {
        let galley = p.ui.painter().layout(m.description.clone(), p.font(12.0), DIM, 608.0 * k);
        p.ui.painter_at(p.rect(16.0, 76.0, 608.0, 34.0)).galley(p.pos(16.0, 78.0), galley, DIM);
    }

    let sounding = p.picture(shared, 16.0, 114.0, 608.0, 84.0);

    // Knobs
    let pedal_in = params.expression_connected.value();
    for (i, param) in [&params.knob1, &params.knob2, &params.knob3, &params.knob4].into_iter().enumerate() {
        let label = meta.as_ref().map(|m| m.knob_label(i).to_string()).unwrap_or_default();
        let taken = pedal_in && meta.as_ref().map(|m| pedal_replaces(m, i)).unwrap_or(false);
        p.knob(setter, &mut gui.typing, i, param, &label, taken, 92.0 + 152.0 * i as f32, 242.0);
    }
    p.fill(p.rect(16.0, 320.0, 608.0, 1.0), 0.0, RAISED);

    // Sockets
    let expression = meta.as_ref().map(|m| m.expression.clone()).unwrap_or_default();
    let expr_tip = if expression.is_empty() { "This firmware doesn't use an expression pedal" } else { expression.as_str() };
    if p.switch("expr", pedal_in, "Expression", 16.0, 338.0, 108.0, "Expression pedal plugged in") {
        set_bool(setter, &params.expression_connected, !pedal_in);
    }
    p.slider(setter, &mut gui.typing, 4, &params.expression, 134.0, 338.0, 116.0, pedal_in && !expression.is_empty(), expr_tip);
    p.text(45.0, 355.0, left, 11.0, if pedal_in { DIM } else { FAINT }, 280.0, expr_tip);
    p.text(45.0, 376.0, left, 12.0, TEXT, 84.0, "Input pad");
    p.slider(setter, &mut gui.typing, 5, &params.input_pad_db, 134.0, 376.0, 116.0, true, "Lowers a hot input before the pedal");
    let right = params.right_input.value();
    if p.switch("right", right, "Right input plugged in", 16.0, 400.0, 170.0, "Off: the pedal hears only the left channel") {
        set_bool(setter, &params.right_input, !right);
    }

    // Footswitches. The second is held down with the mouse, and only a change here moves the
    // parameter, so the host can automate it too.
    let fsw2 = meta.as_ref().map(|m| m.fsw2.clone()).unwrap_or_default();
    let has_fsw2 = !fsw2.is_empty();
    let held = p
        .footswitch("fsw2", params.fsw2.value(), if has_fsw2 { &fsw2 } else { "Not used" }, has_fsw2, 416.0, 360.0, "Footswitch 2: hold it down")
        .is_pointer_button_down_on();
    if held != gui.fsw2_down {
        gui.fsw2_down = held;
        set_bool(setter, &params.fsw2, held);
    }
    let on = params.engaged.value();
    if p.footswitch("fsw1", on, if on { "Effect on" } else { "Bypassed" }, true, 550.0, 360.0, "Footswitch 1: effect on or off").clicked() {
        set_bool(setter, &params.engaged, !on);
    }

    // Your own firmware
    p.fill(p.rect(16.0, 416.0, 608.0, 1.0), 0.0, RAISED);
    p.text(16.0, 435.0, left, 12.0, TEXT, 90.0, "Your firmware");
    let field = p.rect(108.0, 424.0, 330.0, 22.0);
    let font = p.font(12.0);
    let edit = egui::TextEdit::singleline(&mut gui.path_text).font(font).hint_text("Path of a .dll, .so or .dylib");
    let enter = p.ui.put(field, edit).lost_focus() && p.ui.input(|i| i.key_pressed(egui::Key::Enter));
    let load = p.button("load", 0, p.rect(446.0, 424.0, 52.0, 22.0), gui.watched.is_some(), "Load", "Load this firmware library");
    let spec = gui.path_text.trim().trim_matches('"').to_string();
    if (enter || load) && !spec.is_empty() {
        chosen = Some(spec);
    }
    if p.switch("watch", gui.watch, "Reload on change", 508.0, 435.0, 116.0, "Loads the file again whenever you rebuild it") {
        gui.watch = !gui.watch;
    }
    if let Some(spec) = chosen {
        gui.choose(params, shared, &spec);
    }

    // Figures
    let cpu = f32::from_bits(shared.cpu_bits.load(Ordering::Relaxed));
    let latency = shared.latency_samples.load(Ordering::Relaxed) as f32 / shared.sample_rate() * 1000.0;
    let allocs = shared.allocs.load(Ordering::Relaxed);
    let figures = format!(
        "Latency {latency:.2} ms (modelled)   ·   CPU here {:.2} %   ·   On the pedal about {:.0} % (estimate)   ·   Memory calls while playing: {allocs}",
        cpu / 15.0 * 100.0,
        cpu * 100.0
    );
    p.text(16.0, 464.0, left, 11.0, if allocs > 0 { ALERT } else { DIM }, 590.0, &figures);
    sounding
}

pub(crate) fn create(params: Arc<PedalParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        params.editor_state.clone(),
        Gui::default(),
        |ctx, _| {
            let mut v = egui::Visuals::dark();
            v.panel_fill = BACK;
            v.window_fill = RAISED;
            v.extreme_bg_color = WELL;
            v.override_text_color = Some(TEXT);
            v.selection.bg_fill = egui::Color32::from_rgb(92, 72, 42);
            ctx.set_visuals(v);
        },
        move |ctx, setter, gui| {
            if !gui.initialised {
                gui.open(&params, &shared);
            }
            shared.drain_outgoing();
            gui.poll_file(&shared);
            let mut sounding = false;
            ResizableWindow::new("openstomp-window").min_size(egui::vec2(512.0, 384.0)).show(ctx, &params.editor_state, |ui| {
                sounding = draw(ui, setter, gui, &params, &shared);
            });
            ctx.request_repaint_after(Duration::from_millis(if sounding { 33 } else { 100 }));
        },
    )
}
