//! AviUtl2本体との読み書き。

use crate::{
    EDIT_HANDLE,
    model::{self, Effect, LoadedObject, PointValue, TrackItem},
    track,
};
use aviutl2::generic::{ObjectHandle, ReadSection};

pub fn load_focused() -> Result<LoadedObject, String> {
    if !EDIT_HANDLE.is_ready() {
        return Err("AviUtl2の編集情報がまだ利用できません".into());
    }

    let scene_id = EDIT_HANDLE.get_edit_info().scene_id;
    EDIT_HANDLE
        .call_read_section(move |read| load_from_read(read, scene_id))
        .map_err(|error| format!("読み取りセクションを開始できません: {error}"))?
}

fn load_from_read(read: &ReadSection, scene_id: i32) -> Result<LoadedObject, String> {
    let handle = read
        .get_focused_object()
        .map_err(|error| format!("フォーカス中のオブジェクトを取得できません: {error}"))?
        .ok_or_else(|| "オブジェクトが選択されていません".to_string())?;

    let alias_raw = read
        .get_object_alias(handle)
        .map_err(|error| format!("オブジェクト情報を取得できません: {error}"))?;
    let (frames, parsed_effects) = model::parse_alias(&alias_raw);

    if frames.len() < 2 {
        return Err(format!("開始点・終了点を読み取れません: {frames:?}"));
    }

    let mut effects = Vec::new();

    for (effect_name, effect_index, items) in parsed_effects {
        let mut tracks = Vec::new();

        for (item_name, raw) in items {
            // TrackInfoを取得する。これには移動方法・パラメーター・時間制御の情報が含まれる。
            let info = match read.get_object_track_info(
                handle,
                &effect_name,
                effect_index,
                &item_name,
            ) {
                Ok(info) => info,
                Err(_) => continue,
            };

            let parsed = match track::parse(&raw, &info) {
                Ok(parsed) => parsed,
                Err(reason) => {
                    tracks.push(TrackItem {
                        effect_name: effect_name.clone(),
                        effect_index,
                        item_name,
                        original_raw: raw,
                        points: Vec::new(),
                        movement: None,
                        movement_setting: None,
                        decimals: 2,
                        readonly_reason: Some(reason),
                        parsed_track: None,
                    });
                    continue;
                }
            };

            let values = track::fit(&parsed.values, frames.len());
            let points = frames
                .iter()
                .copied()
                .zip(values)
                .map(|(frame, value)| PointValue { frame, value })
                .collect();

            let movement = parsed
                .movement
                .as_ref()
                .map(|movement| movement.name.clone());
            let movement_setting = Some(parsed.flag.bits().to_string());
            let decimals = parsed.precision;

            tracks.push(TrackItem {
                effect_name: effect_name.clone(),
                effect_index,
                item_name,
                original_raw: raw,
                points,
                movement,
                movement_setting,
                decimals,
                readonly_reason: None,
                parsed_track: Some(parsed),
            });
        }

        if !tracks.is_empty() {
            effects.push(Effect {
                name: effect_name,
                index: effect_index,
                tracks,
            });
        }
    }

    let location = read
        .get_object_layer_frame(handle)
        .map_err(|error| format!("オブジェクト位置を取得できません: {error}"))?;
    let name = read
        .get_object_name(handle)
        .ok()
        .flatten()
        .filter(|name| !name.is_empty())
        .or_else(|| effects.first().map(|effect| effect.name.clone()))
        .unwrap_or_else(|| "(名称なし)".into());
    let label = format!(
        "L{} / {} / {}–{}",
        location.layer + 1,
        name,
        location.start,
        location.end
    );

    Ok(LoadedObject {
        handle,
        alias_raw,
        scene_id,
        label,
        frames,
        effects,
    })
}

pub fn apply(object: &LoadedObject) -> Result<usize, String> {
    if !EDIT_HANDLE.is_ready() {
        return Err("AviUtl2の編集情報が利用できません".into());
    }

    let handle: ObjectHandle = object.handle;
    let expected_alias = object.alias_raw.clone();

    let jobs: Vec<(String, usize, String, String, String)> = object
        .effects
        .iter()
        .flat_map(|effect| {
            effect
                .tracks
                .iter()
                .filter(|track| track.is_dirty())
                .map(move |track| {
                    (
                        effect.name.clone(),
                        effect.index,
                        track.item_name.clone(),
                        track.original_raw.clone(),
                        track.to_raw(),
                    )
                })
        })
        .filter(|(_, _, _, old, new)| old != new)
        .collect();

    if jobs.is_empty() {
        return Ok(0);
    }

    EDIT_HANDLE
        .call_edit_section(move |edit| -> Result<usize, String> {
            if !edit.object_exists(handle) {
                return Err("対象オブジェクトが存在しません。再読み込みしてください".into());
            }

            let current_alias = edit
                .get_object_alias(handle)
                .map_err(|error| error.to_string())?;
            if current_alias != expected_alias {
                return Err("読み込み後にオブジェクトが変更されています。再読み込みしてください".into());
            }

            let mut written = 0;
            for (effect, index, item, expected, replacement) in jobs {
                let current = edit
                    .get_object_effect_item(handle, &effect, index, &item)
                    .map_err(|error| error.to_string())?;

                if current != expected {
                    return Err(format!(
                        "{effect} / {item} が読み込み後に変更されています。書き込みを中止しました"
                    ));
                }

                edit.set_object_effect_item(handle, &effect, index, &item, &replacement)
                    .map_err(|error| {
                        format!("{effect} / {item} の書き込みに失敗: {error}")
                    })?;
                written += 1;
            }

            Ok(written)
        })
        .map_err(|error| format!("編集セクションを開始できません: {error}"))?
}
