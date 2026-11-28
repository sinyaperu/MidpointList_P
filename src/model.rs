//! UIで扱うオブジェクト・エフェクト・トラックバーのデータモデル。

use crate::track;
use aviutl2_track_parser::{Movement, TrackFlag};

#[derive(Debug, Clone)]
pub struct PointValue {
    pub frame: usize,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct TrackItem {
    pub effect_name: String,
    pub effect_index: usize,
    pub item_name: String,
    pub original_raw: String,
    pub points: Vec<PointValue>,
    pub movement: Option<String>,
    pub movement_setting: Option<String>,
    pub decimals: usize,
    pub readonly_reason: Option<String>,
    /// パーサーが読み取った元データ。移動方法・フラグ・パラメーター・時間制御を保持する。
    pub parsed_track: Option<track::TrackValue>,
}

impl TrackItem {
    pub fn is_dirty(&self) -> bool {
        self.readonly_reason.is_none() && self.to_raw() != self.original_raw
    }

    /// UI上の値・移動方法・フラグを、元のトラック情報に反映して文字列化する。
    pub fn to_raw(&self) -> String {
        let Some(mut parsed) = self.parsed_track.clone() else {
            // 解析できなかったデータは絶対に再構築しない。
            return self.original_raw.clone();
        };

        let edited_values: Vec<f64> = self.points.iter().map(|point| point.value).collect();
        parsed.precision = self.decimals;

        match self.movement.as_deref() {
            None | Some("移動なし") | Some("移動無し") => {
                // 「移動無し」はAviUtl2上で移動スクリプト名ではなく、
                // 単一値のトラックとして表現する。複数値 + 移動無しを
                // シリアライズすると findMovement() が失敗する。
                let Some(first) = edited_values.first().copied() else {
                    return self.original_raw.clone();
                };

                // 移動方法がないトラックは、全点が同じ値の場合だけ
                // 単一値として保存できる。異なる値は移動方法の選択が必要。
                if edited_values.iter().any(|value| *value != first) {
                    return self.original_raw.clone();
                }

                parsed.values = vec![first];
                parsed.movement = None;
                parsed.flag = TrackFlag::empty();
            }
            Some(name) => {
                parsed.values = edited_values;
                // 同じ移動方法なら元のパラメーターを維持する。
                // 別の移動方法に変更した場合は、パラメーターなしとして扱う。
                let parameters = parsed
                    .movement
                    .as_ref()
                    .filter(|movement| movement.name == name)
                    .map(|movement| movement.parameters.clone())
                    .unwrap_or_default();

                parsed.movement = Some(Movement {
                    name: name.to_string(),
                    parameters,
                });

                if let Some(bits) = self
                    .movement_setting
                    .as_deref()
                    .and_then(|value| value.parse::<u32>().ok())
                {
                    parsed.flag = TrackFlag::from_bits_retain(bits);
                }
            }
        }

        parsed.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct Effect {
    pub name: String,
    pub index: usize,
    pub tracks: Vec<TrackItem>,
}

#[derive(Debug, Clone)]
pub struct LoadedObject {
    pub handle: aviutl2::generic::ObjectHandle,
    pub alias_raw: String,
    pub scene_id: i32,
    pub label: String,
    pub frames: Vec<usize>,
    pub effects: Vec<Effect>,
}

/// `get_object_alias` の [Object] 形式を解析する。
pub fn parse_alias(alias: &str) -> (Vec<usize>, Vec<(String, usize, Vec<(String, String)>)>) {
    let mut frames = Vec::new();
    let mut effects: Vec<(String, usize, Vec<(String, String)>)> = Vec::new();
    let mut current: Option<usize> = None;

    for line in alias.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('[') && line.ends_with(']') {
            let header = &line[1..line.len() - 1];
            if header == "Object" {
                current = None;
            } else if header.starts_with("Object.") {
                effects.push((String::new(), 0, Vec::new()));
                current = Some(effects.len() - 1);
            } else {
                current = None;
            }
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        match current {
            None if key == "frame" => {
                frames = value
                    .split(',')
                    .filter_map(|value| value.trim().parse().ok())
                    .collect();
            }
            Some(index) if key == "effect.name" => {
                let same_name_before = effects[..index]
                    .iter()
                    .filter(|effect| effect.0 == value)
                    .count();
                effects[index].0 = value.to_string();
                effects[index].1 = same_name_before;
            }
            Some(index) => effects[index]
                .2
                .push((key.to_string(), value.to_string())),
            _ => {}
        }
    }

    effects.retain(|effect| !effect.0.is_empty());
    (frames, effects)
}
