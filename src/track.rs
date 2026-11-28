//! AviUtl2のトラックバー値の解析・生成。
//! 実際のフォーマット処理は aviutl2_track_parser に委譲する。

pub type TrackValue = aviutl2_track_parser::Track;

/// AviUtl2のトラックバー文字列を解析する。
pub fn parse(
    raw: &str,
    info: &aviutl2::generic::TrackInfo,
) -> Result<TrackValue, String> {
    TrackValue::parse(raw, info)
        .map_err(|error| format!("トラックバーの解析に失敗しました: {error}"))
}

/// オブジェクトの中間点数に合わせて値を揃える。
/// 元の値が1つだけの場合は、その値を各点に表示する。
pub fn fit(values: &[f64], count: usize) -> Vec<f64> {
    let mut result: Vec<f64> = values.iter().copied().take(count).collect();
    let last = result.last().copied().unwrap_or(0.0);
    result.resize(count, last);
    result
}
