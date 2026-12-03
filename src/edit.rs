//! AviUtl2本体との読み書き。

use crate::{
    EDIT_HANDLE,
    model::{self, Effect, LoadedObject, PointValue, TrackItem},
    track,
};
use aviutl2::generic::{ObjectHandle, ReadSection};
use std::time::Instant;

/// 選択オブジェクトの監視結果。
pub enum PollResult {
    Unchanged,
    NoSelection,
    Loaded(LoadedObject),
}

/// 選択状態を軽く監視する。
/// `check_alias` が true のときだけ、同じオブジェクトの内容も確認する。
pub fn poll_focused(
    current: Option<&LoadedObject>,
    check_alias: bool,
) -> Result<PollResult, String> {
    if !EDIT_HANDLE.is_ready() {
        return Err("AviUtl2の編集情報がまだ利用できません".into());
    }

    // 編集情報は読み取りセクションに入る前に取得する。
    let scene_id = EDIT_HANDLE.get_edit_info().scene_id;
    let known_handle = current.map(|object| object.handle);
    let known_scene = current.map(|object| object.scene_id);
    let known_alias = current.map(|object| object.alias_raw.clone());

    let started = Instant::now();
    let result = EDIT_HANDLE
        .call_read_section(move |read| {
            let focused = read
                .get_focused_object()
                .map_err(|error| format!("フォーカス中のオブジェクトを取得できません: {error}"))?;

            let Some(handle) = focused else {
                return Ok(PollResult::NoSelection);
            };

            let selection_changed = known_handle != Some(handle) || known_scene != Some(scene_id);
            if !selection_changed && !check_alias {
                return Ok(PollResult::Unchanged);
            }

            let alias_raw = read
                .get_object_alias(handle)
                .map_err(|error| format!("オブジェクト情報を取得できません: {error}"))?;

            if !selection_changed && known_alias.as_deref() == Some(alias_raw.as_str()) {
                return Ok(PollResult::Unchanged);
            }

            load_from_read(read, handle, scene_id, alias_raw).map(PollResult::Loaded)
        })
        .map_err(|error| format!("読み取りセクションを開始できません: {error}"))?;

    let elapsed = started.elapsed();
    if elapsed >= std::time::Duration::from_millis(100) {
        aviutl2::tracing::warn!("MidpointList_P: オブジェクト監視・読み込みに {:?} かかりました", elapsed);
    }
    result
}

fn load_from_read(
    read: &ReadSection,
    handle: ObjectHandle,
    scene_id: i32,
    alias_raw: String,
) -> Result<LoadedObject, String> {
    let (frames, parsed_effects) = model::parse_alias(&alias_raw);

    if frames.len() < 2 {
        return Err(format!("開始点・終了点を読み取れません: {frames:?}"));
    }

    let mut effects = Vec::new();

    for (effect_name, effect_index, items) in parsed_effects {
        let mut tracks = Vec::new();

        for (item_name, raw) in items {
            let info = match read.get_object_track_info(handle, &effect_name, effect_index, &item_name) {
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

            tracks.push(TrackItem {
                effect_name: effect_name.clone(),
                effect_index,
                item_name,
                original_raw: raw,
                points,
                decimals: parsed.precision,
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

/// 1トラックバーの値を書き込み、本体が実際に保存した文字列を返す。
/// 書き込み後の読み戻しも同じ編集セクション内で行う。
pub fn write_track(
    handle: ObjectHandle,
    track: &TrackItem,
    expected_raw: String,
    replacement: String,
) -> Result<String, String> {
    if !EDIT_HANDLE.is_ready() {
        return Err("AviUtl2の編集情報が利用できません".into());
    }

    let effect = track.effect_name.clone();
    let index = track.effect_index;
    let item = track.item_name.clone();

    EDIT_HANDLE
        .call_edit_section(move |edit| -> Result<String, String> {
            if !edit.object_exists(handle) {
                return Err("対象オブジェクトが存在しません".into());
            }

            let current = edit
                .get_object_effect_item(handle, &effect, index, &item)
                .map_err(|error| error.to_string())?;

            if current != expected_raw {
                return Err(format!(
                    "{effect} / {item} はAviUtl2側で変更されています。編集を中止しました"
                ));
            }

            edit.set_object_effect_item(handle, &effect, index, &item, &replacement)
                .map_err(|error| format!("{effect} / {item} の書き込みに失敗: {error}"))?;

            edit.get_object_effect_item(handle, &effect, index, &item)
                .map_err(|error| format!("{effect} / {item} の書き込み後の読み戻しに失敗: {error}"))
        })
        .map_err(|error| format!("編集セクションを開始できません: {error}"))?
}

/// 本体が保存した値をトラック情報とともに解析し直す。
pub fn read_track(
    handle: ObjectHandle,
    track: &TrackItem,
    actual_raw: String,
) -> Result<track::TrackValue, String> {
    let effect = track.effect_name.clone();
    let index = track.effect_index;
    let item = track.item_name.clone();

    EDIT_HANDLE
        .call_read_section(move |read| {
            let info = read
                .get_object_track_info(handle, &effect, index, &item)
                .map_err(|error| format!("{effect} / {item} のトラック情報を取得できません: {error}"))?;
            track::parse(&actual_raw, &info)
        })
        .map_err(|error| format!("読み取りセクションを開始できません: {error}"))?
}
