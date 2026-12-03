// 本家のオブジェクト設定ウィンドウを意識したUI。

use crate::{
    EGUI_CTX, OBJECT_DIRTY,
    edit::{self, PollResult},
    model::{Effect, LoadedObject, TrackItem},
};
use aviutl2::generic::ObjectHandle;
use aviutl2_eframe::{AviUtl2EframeHandle, eframe, egui};
use std::{
    collections::HashMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// フォーカスだけを確認する軽いポーリング間隔。
const LIGHT_POLL_INTERVAL: Duration = Duration::from_millis(1000);
/// 本体イベントを受けた後、エイリアスを確認する最短間隔。
const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(400);

pub struct MidpointListApp {
    _handle: AviUtl2EframeHandle,
    loaded: Option<LoadedObject>,
    status: String,
    drag_start_values: HashMap<String, Vec<f64>>,
    edit_start_values: HashMap<String, Vec<f64>>,
    last_poll: Option<Instant>,
    last_event_poll: Option<Instant>,

    // AviUtl2のstyle.confから取得したフォントサイズ
    control_font_size: f32,
    edit_control_font_size: f32,
}

impl MidpointListApp {
    pub fn new(cc: &eframe::CreationContext<'_>, handle: AviUtl2EframeHandle) -> Self {
        cc.egui_ctx.all_styles_mut(|style| {
            style.visuals = aviutl2_eframe::aviutl2_visuals();
        });
        cc.egui_ctx.set_fonts(aviutl2_eframe::aviutl2_fonts());
        let _ = EGUI_CTX.set(cc.egui_ctx.clone());

        let control_font_size = aviutl2::config::get_font_info("Control")
            .map(|font| font.size)
            .unwrap_or(14.0);

        let edit_control_font_size = aviutl2::config::get_font_info("EditControl")
            .map(|font| font.size)
            .unwrap_or(control_font_size);

        Self {
            _handle: handle,
            loaded: None,
            status: "タイムライン上でオブジェクトを選択してください".into(),
            drag_start_values: HashMap::new(),
            edit_start_values: HashMap::new(),
            last_poll: None,
            last_event_poll: None,
            control_font_size,
            edit_control_font_size,
        }
    }

    /// 本体イベントと低頻度ポーリングで選択・オブジェクト内容を同期する。
    fn sync_selection(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let light_due = self
            .last_poll
            .is_none_or(|last| now.duration_since(last) >= LIGHT_POLL_INTERVAL);
        let event_pending = OBJECT_DIRTY.load(Ordering::Acquire);
        let event_due = event_pending
            && self
                .last_event_poll
                .is_none_or(|last| now.duration_since(last) >= EVENT_POLL_INTERVAL);

        if !light_due && !event_due {
            let wait = if event_pending {
                self.last_event_poll
                    .map(|last| EVENT_POLL_INTERVAL.saturating_sub(now.duration_since(last)))
                    .unwrap_or(EVENT_POLL_INTERVAL)
            } else {
                self.last_poll
                    .map(|last| LIGHT_POLL_INTERVAL.saturating_sub(now.duration_since(last)))
                    .unwrap_or(LIGHT_POLL_INTERVAL)
            };
            ctx.request_repaint_after(wait.max(Duration::from_millis(10)));
            return;
        }

        // フラグを読み取り前に下ろす。読み取り中に新しいイベントが来た場合は再度立つ。
        if event_due {
            OBJECT_DIRTY.store(false, Ordering::Release);
            self.last_event_poll = Some(now);
        }
        self.last_poll = Some(now);

        match edit::poll_focused(self.loaded.as_ref(), event_due) {
            Ok(PollResult::Unchanged) => {}
            Ok(PollResult::NoSelection) => {
                if self.loaded.take().is_some() {
                    self.drag_start_values.clear();
                    self.edit_start_values.clear();
                    self.status = "オブジェクトが選択されていません".into();
                }
            }
            Ok(PollResult::Loaded(object)) => {
                self.status = format!("選択中: {}", object.label);
                self.loaded = Some(object);
                self.drag_start_values.clear();
                self.edit_start_values.clear();
            }
            Err(error) => {
                self.status = error;
            }
        }

        // ウィンドウが静止していても、1秒ごとの軽い確認を継続する。
        let next_wait = if OBJECT_DIRTY.load(Ordering::Acquire) {
            EVENT_POLL_INTERVAL
        } else {
            LIGHT_POLL_INTERVAL
        };
        ctx.request_repaint_after(next_wait);
    }
}

fn style_color(key: &str, fallback: egui::Color32) -> egui::Color32 {
    match aviutl2::config::get_color_code(key) {
        Ok(Some((r, g, b))) => egui::Color32::from_rgb(r, g, b),
        Ok(None) | Err(_) => fallback,
    }
}

impl eframe::App for MidpointListApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_selection(ui.ctx());

        let background = style_color("Background", ui.visuals().panel_fill);

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).fill(background))
            .show(ui, |ui| draw_main_ui(self, ui));
    }
}

// ==========================================================
// メインUI
// ==========================================================

fn draw_main_ui(app: &mut MidpointListApp, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new(&app.status)
            .small()
            .color(ui.visuals().weak_text_color()),
    );

    let Some(object) = app.loaded.as_mut() else {
        ui.label("対象オブジェクトが読み込まれていません。");
        return;
    };

    ui.label(egui::RichText::new(&object.label).strong());

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for effect in &mut object.effects {
                draw_effect(
                    ui,
                    object.handle,
                    effect,
                    &mut app.status,
                    &mut app.drag_start_values,
                    &mut app.edit_start_values,
                    app.control_font_size,
                    app.edit_control_font_size,
                );
            }
        });
}

// ==========================================================
// エフェクト見出し h1
// ==========================================================

fn draw_effect(
    ui: &mut egui::Ui,
    handle: ObjectHandle,
    effect: &mut Effect,
    status: &mut String,
    drag_start_values: &mut HashMap<String, Vec<f64>>,
    edit_start_values: &mut HashMap<String, Vec<f64>>,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    let grouping = style_color("Grouping", ui.visuals().widgets.inactive.bg_fill);
    let grouping_hover = style_color("GroupingHover", ui.visuals().widgets.hovered.bg_fill);
    let title = &effect.name;

    egui::Frame::new().fill(grouping).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_width(ui.available_width());

        let id = ui.make_persistent_id(("effect", effect.name.clone(), effect.index));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);

        let header_height = 24.0;
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), header_height),
            egui::Sense::click(),
        );

        if response.clicked() {
            state.set_open(!state.is_open());
            state.store(ui.ctx());
        }

        let background = if response.hovered() {
            grouping_hover
        } else {
            grouping
        };
        ui.painter().rect_filled(rect, 0.0, background);

        let icon = if state.is_open() { "▼" } else { "▶" };
        let icon_color = style_color("ButtonBody", ui.visuals().text_color());
        ui.painter().text(
            egui::pos2(rect.left() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(14.0),
            icon_color,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 30.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(control_font_size),
            ui.visuals().text_color(),
        );

        state.show_body_unindented(ui, |ui| {
            for track in &mut effect.tracks {
                draw_track_header(
                    ui,
                    handle,
                    track,
                    status,
                    drag_start_values,
                    edit_start_values,
                    control_font_size,
                    edit_control_font_size,
                );
            }
        });
    });
}

// ==========================================================
// トラックバー見出し h2
// ==========================================================

fn draw_track_header(
    ui: &mut egui::Ui,
    handle: ObjectHandle,
    track: &mut TrackItem,
    status: &mut String,
    drag_start_values: &mut HashMap<String, Vec<f64>>,
    edit_start_values: &mut HashMap<String, Vec<f64>>,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    let title = track.item_name.clone();
    let summary = track
        .points
        .iter()
        .map(|point| point.value.to_string())
        .collect::<Vec<_>>()
        .join(" → ");
    let title_text = if summary.is_empty() {
        title
    } else {
        format!("{}    {}", title, summary)
    };

    let id = ui.make_persistent_id((
        "track",
        track.effect_name.clone(),
        track.effect_index,
        track.item_name.clone(),
    ));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);

    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.vertical(|ui| {
            let header_height = 24.0;
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), header_height),
                egui::Sense::click(),
            );
            let grouping_hover = style_color("GroupingHover", ui.visuals().widgets.hovered.bg_fill);

            if response.clicked() {
                state.set_open(!state.is_open());
                state.store(ui.ctx());
            }
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, grouping_hover);
            }

            // separatorをホバー背景より手前に描画する。
            let separator_stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            ui.painter()
                .line_segment([rect.left_top(), rect.right_top()], separator_stroke);

            let icon = if state.is_open() { "▼" } else { "▶" };
            let icon_color = style_color("ButtonBody", ui.visuals().text_color());

            ui.painter().text(
                egui::pos2(rect.left() + 8.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                icon,
                egui::FontId::proportional(14.0),
                icon_color,
            );

            ui.painter().text(
                egui::pos2(rect.left() + 30.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &title_text,
                egui::FontId::proportional(control_font_size * 0.8),
                ui.visuals().text_color(),
            );

            state.show_body_unindented(ui, |ui| {
                draw_track(
                    ui,
                    handle,
                    track,
                    status,
                    drag_start_values,
                    edit_start_values,
                    control_font_size,
                    edit_control_font_size,
                );
            });
        });
    });
}

// ==========================================================
// トラックバー編集UI
// ==========================================================

fn draw_track(
    ui: &mut egui::Ui,
    handle: ObjectHandle,
    track: &mut TrackItem,
    status: &mut String,
    drag_start_values: &mut HashMap<String, Vec<f64>>,
    edit_start_values: &mut HashMap<String, Vec<f64>>,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    if let Some(reason) = &track.readonly_reason {
        ui.colored_label(egui::Color32::YELLOW, format!("編集不可: {reason}"));
        return;
    }

    let detail_font_size = (control_font_size).max(1.0);
    let point_count = track.points.len();
    let no_movement = track.is_no_movement();

    // ドラッグ中の変更は画面内に保持し、ドラッグ終了時に一度だけ書き込む。
    let values_before_frame: Vec<f64> = current_values(track);
    let track_key = format!(
        "{}:{}:{}",
        track.effect_name, track.effect_index, track.item_name
    );
    let mut drag_finished = false;
    let mut keyboard_finished = false;

    for (index, point) in track.points.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let label = if index == 0 {
                format!("開始点  ({}f)", point.frame)
            } else if index + 1 == point_count {
                format!("終了点  ({}f)", point.frame)
            } else {
                format!("中間点 {}  ({}f)", index, point.frame)
            };

            ui.add_sized(
                [105.0, 22.0],
                egui::Label::new(egui::RichText::new(label).size(detail_font_size)),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.scope(|ui| {
                    ui.style_mut().override_font_id =
                        Some(egui::FontId::proportional(edit_control_font_size));

                    let editable = !no_movement || index == 0;
                    let response = ui
                        .add_enabled_ui(editable, |ui| {
                            ui.add_sized(
                                [105.0, 22.0],
                                egui::DragValue::new(&mut point.value)
                                    .speed(0.1)
                                    .max_decimals(6),
                            )
                        })
                        .inner;

                    if response.gained_focus() {
                        edit_start_values.insert(track_key.clone(), values_before_frame.clone());
                    }
                    if response.drag_started() {
                        drag_start_values.insert(track_key.clone(), values_before_frame.clone());
                    }
                    if response.drag_stopped() {
                        drag_finished = true;
                    }
                    if response.lost_focus() {
                        keyboard_finished = true;
                    }
                });
            });
        });
    }

    if drag_finished {
        let old_values = drag_start_values
            .remove(&track_key)
            .unwrap_or(values_before_frame.clone());
        edit_start_values.remove(&track_key);
        commit_track(handle, track, &old_values, status);
    } else if keyboard_finished {
        let old_values = edit_start_values
            .remove(&track_key)
            .unwrap_or(values_before_frame);
        drag_start_values.remove(&track_key);
        commit_track(handle, track, &old_values, status);
    }

    ui.add_space(3.0);
    ui.separator();

    // 値の一括操作。移動なしでは開始点以外を変更できない。
    ui.horizontal_wrapped(|ui| {
        let equal_spacing =
            ui.add_enabled(!no_movement && point_count > 2, egui::Button::new("等間隔"));
        if equal_spacing.clicked() {
            let old_values = current_values(track);
            let first = track.points.first().unwrap().value;
            let last = track.points.last().unwrap().value;
            let intervals = (track.points.len() - 1) as f64;
            for (index, point) in track.points.iter_mut().enumerate() {
                point.value = first + (last - first) * index as f64 / intervals;
            }
            commit_track(handle, track, &old_values, status);
        }

        if ui.button("コピー").clicked() {
            let text = track
                .points
                .iter()
                .map(|point| point.value.to_string())
                .collect::<Vec<_>>()
                .join("\t");
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                let _ = clipboard.set_text(text);
            }
        }

        let paste = ui.add_enabled(true, egui::Button::new("貼り付け"));
        if paste.clicked() {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(text) = clipboard.get_text() {
                    let values: Vec<f64> = text
                        .split(|c: char| c == '\t' || c == ',' || c == '\n' || c == '\r')
                        .filter_map(|part| part.trim().parse::<f64>().ok())
                        .filter(|value| value.is_finite())
                        .collect();

                    let old_values = current_values(track);
                    if no_movement {
                        if let (Some(point), Some(value)) =
                            (track.points.first_mut(), values.first())
                        {
                            point.value = *value;
                        }
                    } else {
                        for (point, value) in track.points.iter_mut().zip(values) {
                            point.value = value;
                        }
                    }
                    commit_track(handle, track, &old_values, status);
                }
            }
        }
    });
}

fn current_values(track: &TrackItem) -> Vec<f64> {
    track.points.iter().map(|point| point.value).collect()
}

/// 変更したトラックバーを1つのUndo単位として書き込む。
fn commit_track(
    handle: ObjectHandle,
    track: &mut TrackItem,
    old_values: &[f64],
    status: &mut String,
) {
    if track.is_no_movement() {
        if let Some(first_value) = track.points.first().map(|point| point.value) {
            for point in &mut track.points {
                point.value = first_value;
            }
        }
    }

    let replacement = track.to_raw();
    if replacement == track.original_raw {
        return;
    }

    match edit::write_track(handle, track, track.original_raw.clone(), replacement) {
        Ok(actual_raw) => {
            // 本体側で範囲補正された値を読み戻し、表示値と比較用データを同期する。
            track.original_raw = actual_raw.clone();
            match edit::read_track(handle, track, actual_raw) {
                Ok(parsed) => {
                    let values = crate::track::fit(&parsed.values, track.points.len());
                    for (point, value) in track.points.iter_mut().zip(values) {
                        point.value = value;
                    }
                    track.decimals = parsed.precision;
                    track.parsed_track = Some(parsed);
                    *status = format!("{} を更新しました", track.item_name);
                }
                Err(error) => {
                    // 書き込み自体は完了しているため値を巻き戻さない。
                    // 次のイベント監視でオブジェクト全体を読み直す。
                    OBJECT_DIRTY.store(true, Ordering::Release);
                    *status = format!(
                        "{} は書き込みましたが、値の再取得に失敗しました: {error}",
                        track.item_name
                    );
                }
            }
        }
        Err(error) => {
            for (point, old_value) in track.points.iter_mut().zip(old_values.iter().copied()) {
                point.value = old_value;
            }
            *status = error;
        }
    }
}
