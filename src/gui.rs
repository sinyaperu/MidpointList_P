// 本家のオブジェクト設定ウィンドウを意識したUI。

use crate::{
    edit,
    model::{Effect, LoadedObject, TrackItem},
};
use aviutl2_eframe::{AviUtl2EframeHandle, eframe, egui};

pub struct MidpointListApp {
    _handle: AviUtl2EframeHandle,
    loaded: Option<LoadedObject>,
    status: String,
    add_value: String,
    mul_value: String,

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

        let control_font_size = aviutl2::config::get_font_info("Control")
            .map(|font| font.size)
            .unwrap_or(14.0);

        let edit_control_font_size = aviutl2::config::get_font_info("EditControl")
            .map(|font| font.size)
            .unwrap_or(control_font_size);

        Self {
            _handle: handle,
            loaded: None,
            status: "「再読み込み」で選択中のオブジェクトを取得します".into(),
            add_value: "10".into(),
            mul_value: "2".into(),
            control_font_size,
            edit_control_font_size,
        }
    }

    fn reload(&mut self) {
        match edit::load_focused() {
            Ok(object) => {
                self.status = format!("読み込みました: {}", object.label);
                self.loaded = Some(object);
            }
            Err(error) => {
                self.status = error;
                self.loaded = None;
            }
        }
    }

    fn apply(&mut self) {
        let Some(object) = self.loaded.as_ref() else {
            return;
        };

        match edit::apply(object) {
            Ok(count) => {
                self.status = format!("{count} 個のトラックバー項目を反映しました");
                self.reload();
            }
            Err(error) => {
                self.status = format!("反映できませんでした: {error}");
            }
        }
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
        let background = style_color("Background", ui.visuals().panel_fill);

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).fill(background))
            .show(ui, |ui| {
                draw_main_ui(self, ui);
            });
    }
}

// ==========================================================
// メインUI
// ==========================================================

fn draw_main_ui(app: &mut MidpointListApp, ui: &mut egui::Ui) {
    let mut reload_requested = false;
    let mut apply_requested = false;

    ui.horizontal(|ui| {
        if ui.button("再読み込み").clicked() {
            reload_requested = true;
        }

        if ui
            .add_enabled(app.loaded.is_some(), egui::Button::new("反映"))
            .clicked()
        {
            apply_requested = true;
        }

        if ui
            .add_enabled(app.loaded.is_some(), egui::Button::new("変更を破棄"))
            .clicked()
        {
            reload_requested = true;
        }
    });

    ui.separator();

    if reload_requested {
        app.reload();
    }

    if apply_requested {
        app.apply();
    }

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
                    effect,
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
    effect: &mut Effect,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    let grouping = style_color("Grouping", ui.visuals().widgets.inactive.bg_fill);
    let grouping_hover = style_color("GroupingHover", ui.visuals().widgets.hovered.bg_fill);

    let title = &effect.name;

    egui::Frame::new().fill(grouping).show(ui, |ui| {
        // ウィジェット間の縦方向の余白を0にする
        ui.spacing_mut().item_spacing.y = 0.0;

        ui.set_min_width(ui.available_width());

        let id = ui.make_persistent_id(("effect", effect.name.clone(), effect.index));

        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);

        // 見出し行全体をクリック対象にする
        let header_height = 24.0;

        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), header_height),
            egui::Sense::click(),
        );

        // クリックで開閉する
        if response.clicked() {
            state.set_open(!state.is_open());
            state.store(ui.ctx());
        }

        // ホバー状態に応じて見出しの背景色を切り替える
        let background = if response.hovered() {
            grouping_hover
        } else {
            grouping
        };

        ui.painter().rect_filled(rect, 0.0, background);

        // 開閉アイコン
        let icon = if state.is_open() { "▼" } else { "▶" };

        let icon_color = style_color("ButtonBody", ui.visuals().text_color());

        ui.painter().text(
            rect.left_center() + egui::vec2(8.0, 0.0),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(control_font_size),
            icon_color,
        );

        // エフェクト名
        ui.painter().text(
            rect.left_center() + egui::vec2(25.0, 0.0),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(control_font_size),
            ui.visuals().text_color(),
        );

        // 本文
        state.show_body_unindented(ui, |ui| {
            for track in &mut effect.tracks {
                ui.add(egui::Separator::default().spacing(0.0));

                draw_track_header(ui, track, control_font_size, edit_control_font_size);
            }
            ui.add_space(2.0);
        });
    });
}

// ==========================================================
// トラックバー見出し h2
// ==========================================================

fn draw_track_header(
    ui: &mut egui::Ui,
    track: &mut TrackItem,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    let title = track.item_name.clone();

    // トラックバー名の横に表示する現在値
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

    // h2の開閉状態
    let id = ui.make_persistent_id((
        "track",
        track.effect_name.clone(),
        track.effect_index,
        track.item_name.clone(),
    ));

    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);

    // h2 全体を右に 8px インデントする
    ui.horizontal(|ui| {
        ui.add_space(8.0);

        ui.vertical(|ui| {
            // 見出し領域
            let header_height = 24.0;

            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), header_height),
                egui::Sense::click(),
            );

            let grouping_hover = style_color("GroupingHover", ui.visuals().widgets.hovered.bg_fill);

            // クリックで開閉
            if response.clicked() {
                state.set_open(!state.is_open());
                state.store(ui.ctx());
            }

            // ホバー時の背景色
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, grouping_hover);
            }

            // 開閉アイコン
            let icon = if state.is_open() { "▼" } else { "▶" };
            let icon_color = style_color("ButtonBody", ui.visuals().text_color());

            ui.painter().text(
                rect.left_center() + egui::vec2(8.0, 0.0),
                egui::Align2::LEFT_CENTER,
                icon,
                egui::FontId::proportional(control_font_size),
                icon_color,
            );

            // トラックバー名と現在値
            ui.painter().text(
                rect.left_center() + egui::vec2(25.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &title_text,
                egui::FontId::proportional(control_font_size - 2.0),
                ui.visuals().text_color(),
            );

            // 編集UI
            state.show_body_unindented(ui, |ui| {
                draw_track(ui, track, control_font_size, edit_control_font_size);
            });
        });
    });
}

// ==========================================================
// トラックバー編集UI
// ==========================================================

fn draw_track(
    ui: &mut egui::Ui,
    track: &mut TrackItem,
    control_font_size: f32,
    edit_control_font_size: f32,
) {
    if let Some(reason) = &track.readonly_reason {
        ui.colored_label(egui::Color32::YELLOW, format!("編集不可: {reason}"));
        return;
    }

    // 詳細ラベルのフォントサイズ
    let detail_font_size = (control_font_size).max(1.0);

    // 中間点ごとの値を表示・編集
    let point_count = track.points.len();

    for (index, point) in track.points.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let label = if index == 0 {
                format!("開始点  ({}f)", point.frame)
            } else if index + 1 == point_count {
                format!("終了点  ({}f)", point.frame)
            } else {
                format!("中間点 {}  ({}f)", index, point.frame)
            };

            // h3：詳細ラベル
            ui.add_sized(
                [105.0, 22.0],
                egui::Label::new(egui::RichText::new(label).size(detail_font_size)),
            );

            // 数値入力：EditControlフォント
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.scope(|ui| {
                    ui.style_mut().override_font_id =
                        Some(egui::FontId::proportional(edit_control_font_size));

                    ui.add_sized(
                        [105.0, 22.0],
                        egui::DragValue::new(&mut point.value)
                            .speed(0.1)
                            .max_decimals(6),
                    );
                });
            });
        });
    }

    ui.add_space(3.0);
    ui.separator();

    // 中間点の値の操作
    ui.horizontal_wrapped(|ui| {
        if ui.button("等間隔").clicked() && track.points.len() > 2 {
            let first = track.points.first().unwrap().value;
            let last = track.points.last().unwrap().value;
            let intervals = (track.points.len() - 1) as f64;

            for (index, point) in track.points.iter_mut().enumerate() {
                point.value = first + (last - first) * index as f64 / intervals;
            }
        }

        if ui.button("コピー").clicked() {
            let text = track
                .points
                .iter()
                .map(|p| p.value.to_string())
                .collect::<Vec<_>>()
                .join("\t");

            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                let _ = clipboard.set_text(text);
            }
        }

        if ui.button("貼り付け").clicked() {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(text) = clipboard.get_text() {
                    let values: Vec<f64> = text
                        .split(|c: char| c == '\t' || c == ',' || c == '\n' || c == '\r')
                        .filter_map(|part| part.trim().parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                        .collect();

                    for (point, value) in track.points.iter_mut().zip(values) {
                        point.value = value;
                    }
                }
            }
        }
    });

    ui.add_space(4.0);

    // 移動方法
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("移動方法")
                .size(detail_font_size)
                .color(ui.visuals().weak_text_color()),
        );

        let mut mode = track.movement.clone().unwrap_or_else(|| "移動なし".into());

        egui::ComboBox::from_id_salt((
            "movement",
            &track.effect_name,
            track.effect_index,
            &track.item_name,
        ))
        .selected_text(&mode)
        .width(120.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut mode, "移動なし".into(), "移動なし");

            ui.selectable_value(&mut mode, "直線移動".into(), "直線移動");
        });

        if mode == "移動なし" {
            track.movement = None;
            track.movement_setting = None;
        } else if track.movement.as_deref() != Some(mode.as_str()) {
            track.movement = Some(mode);
            track.movement_setting = Some("0".into());
        }
    });

    // 移動設定
    if let Some(setting) = &mut track.movement_setting {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("移動設定")
                    .size(detail_font_size)
                    .color(ui.visuals().weak_text_color()),
            );

            ui.add(egui::TextEdit::singleline(setting).desired_width(80.0));
        });
    }
}

// ==========================================================
// 一括編集
// ==========================================================

fn add_to_track(track: &mut TrackItem, amount: f64) {
    if track.readonly_reason.is_none() {
        for point in &mut track.points {
            point.value += amount;
        }
    }
}

fn multiply_track(track: &mut TrackItem, multiplier: f64) {
    if track.readonly_reason.is_none() {
        for point in &mut track.points {
            point.value *= multiplier;
        }
    }
}
