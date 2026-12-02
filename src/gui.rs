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

    if reload_requested {
        app.reload();
    }

    if apply_requested {
        app.apply();
    }

    ui.separator();

    ui.label(
        egui::RichText::new(&app.status)
            .small()
            .color(ui.visuals().weak_text_color()),
    );

    ui.add_space(4.0);

    let Some(object) = app.loaded.as_mut() else {
        ui.label("対象オブジェクトが読み込まれていません。");
        return;
    };

    ui.label(egui::RichText::new(&object.label).strong());

    ui.separator();

    egui::CollapsingHeader::new("一括操作")
        .id_salt("bulk_operations")
        .default_open(false)
        .show_unindented(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("加算");

                ui.add(egui::TextEdit::singleline(&mut app.add_value).desired_width(65.0));

                if ui.button("全項目に加算").clicked() {
                    if let Ok(amount) = app.add_value.parse::<f64>() {
                        if amount.is_finite() {
                            for effect in &mut object.effects {
                                for track in &mut effect.tracks {
                                    add_to_track(track, amount);
                                }
                            }
                        }
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("乗算");

                ui.add(egui::TextEdit::singleline(&mut app.mul_value).desired_width(65.0));

                if ui.button("全項目に乗算").clicked() {
                    if let Ok(multiplier) = app.mul_value.parse::<f64>() {
                        if multiplier.is_finite() {
                            for effect in &mut object.effects {
                                for track in &mut effect.tracks {
                                    multiply_track(track, multiplier);
                                }
                            }
                        }
                    }
                }
            });
        });

    ui.separator();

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

    let title = egui::RichText::new(&effect.name)
        .size(control_font_size)
        .strong();

    egui::Frame::new().fill(grouping).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.scope(|ui| {
            let original_widgets = ui.visuals().widgets.clone();

            ui.visuals_mut().widgets.inactive.bg_fill = grouping;
            ui.visuals_mut().widgets.hovered.bg_fill = grouping_hover;

            egui::CollapsingHeader::new(title)
                .id_salt(("effect", effect.name.clone(), effect.index))
                .default_open(true)
                .show_background(true)
                .show_unindented(ui, |ui| {
                    ui.visuals_mut().widgets = original_widgets;

                    ui.add_space(2.0);

                    for track in &mut effect.tracks {
                        draw_track_header(ui, track, control_font_size, edit_control_font_size);
                    }

                    ui.add_space(4.0);
                });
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
    let summary = if let (Some(first), Some(last)) = (track.points.first(), track.points.last()) {
        if track.points.len() == 1 {
            format!("{:.2}", first.value)
        } else {
            format!("{:.2} → {:.2}", first.value, last.value)
        }
    } else {
        String::new()
    };

    let title = if summary.is_empty() {
        egui::RichText::new(&track.item_name).size(control_font_size)
    } else {
        egui::RichText::new(format!("{}    {}", track.item_name, summary)).size(control_font_size)
    };

    egui::CollapsingHeader::new(title)
        .id_salt((
            "track",
            track.effect_name.clone(),
            track.effect_index,
            track.item_name.clone(),
        ))
        .default_open(false)
        .show_unindented(ui, |ui| {
            ui.add_space(3.0);

            draw_track(ui, track, control_font_size, edit_control_font_size);

            ui.add_space(5.0);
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

    // Control - 2px
    let detail_font_size = (control_font_size - 2.0).max(1.0);

    // 中間点一覧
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

            // h3：Control - 2px
            ui.add_sized(
                [105.0, 22.0],
                egui::Label::new(egui::RichText::new(label).size(detail_font_size)),
            );

            // 数値入力：EditControl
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

    // 値の操作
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

    // 移動方法：h3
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

    // 移動設定：h3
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
