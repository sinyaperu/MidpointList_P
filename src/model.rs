//! UIで扱うオブジェクト・エフェクト・トラックバーのデータモデル。

use crate::track;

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
    pub decimals: usize,
    pub readonly_reason: Option<String>,
    /// 移動方法・フラグ・パラメーター・時間制御などを含む元データ。
    /// プラグインでは移動方法を編集せず、値だけを差し替える。
    pub parsed_track: Option<track::TrackValue>,
}

impl TrackItem {
    /// 移動方法が「移動なし」かどうか。
    pub fn is_no_movement(&self) -> bool {
        self.parsed_track
            .as_ref()
            .is_some_and(|parsed| parsed.movement.is_none())
    }

    pub fn is_dirty(&self) -> bool {
        self.readonly_reason.is_none() && self.to_raw() != self.original_raw
    }

    /// 元のトラック情報を維持し、中間点の値だけを差し替えて文字列化する。
    pub fn to_raw(&self) -> String {
        let Some(mut parsed) = self.parsed_track.clone() else {
            return self.original_raw.clone();
        };

        parsed.precision = self.decimals;

        if parsed.movement.is_none() {
            // 移動なしは単一値として保存される。表示上の2点目以降は編集対象外。
            let Some(first) = self.points.first() else {
                return self.original_raw.clone();
            };
            parsed.values = vec![first.value];
        } else {
            parsed.values = self.points.iter().map(|point| point.value).collect();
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
