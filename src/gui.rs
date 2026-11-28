//! 3階層の折り畳みUI。

use crate::{edit, model::{LoadedObject, TrackItem}};
use aviutl2_eframe::{eframe, egui, AviUtl2EframeHandle};

pub struct MidpointListApp {
    _handle: AviUtl2EframeHandle,
    loaded: Option<LoadedObject>,
    status: String,
    add_value: String,
    mul_value: String,
}

impl MidpointListApp {
    pub fn new(cc: &eframe::CreationContext<'_>, handle: AviUtl2EframeHandle) -> Self {
        cc.egui_ctx.all_styles_mut(|style| style.visuals = aviutl2_eframe::aviutl2_visuals());
        cc.egui_ctx.set_fonts(aviutl2_eframe::aviutl2_fonts());
        Self {
            _handle: handle,
            loaded: None,
            status: "「再読み込み」で選択中のオブジェクトを取得します".into(),
            add_value: "10".into(),
            mul_value: "2".into(),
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
        let Some(object) = self.loaded.as_ref() else { return };
        match edit::apply(object) {
            Ok(count) => {
                self.status = format!("{count} 個のトラックバー項目を反映しました");
                self.reload();
            }
            Err(error) => self.status = format!("反映できませんでした: {error}"),
        }
    }
}

impl eframe::App for MidpointListApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            if ui.button("再読み込み").clicked() { self.reload(); }
            if ui.button("反映").clicked() { self.apply(); }
            if ui.button("変更を破棄").clicked() { self.reload(); }
        });
        ui.separator();
        ui.label(&self.status);
        ui.separator();

        let Some(object) = self.loaded.as_mut() else {
            ui.label("対象オブジェクトが読み込まれていません。");
            return;
        };
        ui.label(&object.label);

        ui.horizontal(|ui| {
            ui.label("加算値");
            ui.add(egui::TextEdit::singleline(&mut self.add_value).desired_width(65.0));
            if ui.button("全項目に加算").clicked() {
                if let Ok(amount) = self.add_value.parse::<f64>() {
                    for effect in &mut object.effects { for track in &mut effect.tracks { add_to_track(track, amount); } }
                }
            }
            ui.label("倍率");
            ui.add(egui::TextEdit::singleline(&mut self.mul_value).desired_width(55.0));
            if ui.button("全項目に乗算").clicked() {
                if let Ok(multiplier) = self.mul_value.parse::<f64>() {
                    for effect in &mut object.effects { for track in &mut effect.tracks { multiply_track(track, multiplier); } }
                }
            }
        });

        egui::ScrollArea::vertical().show(ui, |ui| {
            for effect in &mut object.effects {
                egui::CollapsingHeader::new(format!("{}", effect.name))
                    .id_salt(("effect", effect.name.clone(), effect.index))
                    .default_open(true)
                    .show(ui, |ui| {
                        for track in &mut effect.tracks {
                            egui::CollapsingHeader::new(track.item_name.clone())
                                .id_salt(("track", effect.name.clone(), effect.index, track.item_name.clone()))
                                .default_open(true)
                                .show(ui, |ui| draw_track(ui, track));
                        }
                    });
            }
        });
    }
}

fn add_to_track(track: &mut TrackItem, amount: f64) {
    if track.readonly_reason.is_none() { for point in &mut track.points { point.value += amount; } }
}

fn multiply_track(track: &mut TrackItem, multiplier: f64) {
    if track.readonly_reason.is_none() { for point in &mut track.points { point.value *= multiplier; } }
}

fn draw_track(ui: &mut egui::Ui, track: &mut TrackItem) {
    if let Some(reason) = &track.readonly_reason {
        ui.colored_label(egui::Color32::YELLOW, format!("編集不可: {reason}"));
        return;
    }

    ui.horizontal(|ui| {
        ui.label("移動方法");
        let mut mode = track.movement.clone().unwrap_or_else(|| "移動なし".into());
        egui::ComboBox::from_id_salt(("movement", &track.effect_name, track.effect_index, &track.item_name))
            .selected_text(&mode)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut mode, "移動なし".into(), "移動なし");
                ui.selectable_value(&mut mode, "直線移動".into(), "直線移動");
            });
        if mode == "移動なし" {
            track.movement = None;
            track.movement_setting = None;
        } else {
            if track.movement.as_deref() != Some(mode.as_str()) {
                track.movement = Some(mode);
                track.movement_setting = Some("0".into());
            }
        }
        if let Some(setting) = &mut track.movement_setting {
            ui.label("設定");
            ui.add(egui::TextEdit::singleline(setting).desired_width(75.0));
        }
    });

    let point_count = track.points.len();
    for (index, point) in track.points.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let label = if index == 0 {
                format!("開始点  ({}f)", point.frame)
            } else if index + 1 == point_count {
                format!("終了点  ({}f)", point.frame)
            } else {
                format!("中間点{}  ({}f)", index, point.frame)
            };
            ui.label(label);
            ui.add(egui::DragValue::new(&mut point.value).speed(0.1).max_decimals(6));
        });
    }

    ui.horizontal(|ui| {
        if ui.button("等間隔").clicked() && track.points.len() > 2 {
            let first = track.points.first().unwrap().value;
            let last = track.points.last().unwrap().value;
            let intervals = (track.points.len() - 1) as f64;
            for (index, point) in track.points.iter_mut().enumerate() {
                point.value = first + (last - first) * index as f64 / intervals;
            }
        }
        if ui.button("コピー").clicked() {
            let text = track.points.iter().map(|p| p.value.to_string()).collect::<Vec<_>>().join("\t");
            if let Ok(mut clipboard) = arboard::Clipboard::new() { let _ = clipboard.set_text(text); }
        }
        if ui.button("貼り付け").clicked() {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(text) = clipboard.get_text() {
                    let values: Vec<f64> = text.split(|c: char| c == '\t' || c == ',' || c == '\n' || c == '\r')
                        .filter_map(|part| part.trim().parse().ok()).collect();
                    for (point, value) in track.points.iter_mut().zip(values) { point.value = value; }
                }
            }
        }
    });
}