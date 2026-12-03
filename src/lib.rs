//! MidpointList_P - AviUtl2 汎用プラグイン
//!
//! 選択中（フォーカス中）のオブジェクトについて、エフェクト > トラックバー >
//! 中間点ごとの値、という3階層のツリーで値を表示・編集する。

mod edit;
mod gui;
mod model;
mod track;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use aviutl2::AnyResult;
use aviutl2::tracing;
use aviutl2::generic::{
    EventType, GenericPlugin, GenericPluginTable, GlobalEditHandle, HostAppHandle,
};
use aviutl2_eframe::egui;
use parking_lot::Mutex;

pub(crate) static EDIT_HANDLE: GlobalEditHandle = GlobalEditHandle::new();

/// 本体イベントで立てる印。イベントコールバック内では本体の読み取りを行わない。
pub(crate) static OBJECT_DIRTY: AtomicBool = AtomicBool::new(true);

/// イベント発生時にGUIを再描画するためのContext。
pub(crate) static EGUI_CTX: OnceLock<egui::Context> = OnceLock::new();

fn on_host_event() {
    if !OBJECT_DIRTY.swap(true, Ordering::AcqRel) {
        if let Some(ctx) = EGUI_CTX.get() {
            ctx.request_repaint();
        }
    }
}

fn init_logging() {
    use aviutl2::tracing::Level;
    let level = if cfg!(debug_assertions) {
        Level::DEBUG
    } else {
        Level::INFO
    };
    let _ = aviutl2::tracing_subscriber::fmt()
        .with_max_level(level)
        .event_format(aviutl2::logger::AviUtl2Formatter)
        .with_writer(aviutl2::logger::AviUtl2LogWriter)
        .try_init();
}

#[aviutl2::plugin(GenericPlugin)]
pub struct MidpointListPlugin {
    window: Mutex<Option<aviutl2_eframe::EframeWindow>>,
}

impl GenericPlugin for MidpointListPlugin {
    fn new(_info: aviutl2::AviUtl2Info) -> AnyResult<Self> {
        init_logging();
        tracing::info!("MidpointList_P initialized");
        Ok(Self {
            window: Mutex::new(None),
        })
    }

    fn plugin_info(&self) -> GenericPluginTable {
        GenericPluginTable {
            name: "MidpointList_P".to_string(),
            information: format!(
                "MidpointList_P v{} - 中間点ごとの値一覧",
                env!("CARGO_PKG_VERSION")
            ),
        }
    }

    fn register(&mut self, registry: &mut HostAppHandle) {
        EDIT_HANDLE.init(registry.create_edit_handle());

        let window = match aviutl2_eframe::EframeWindow::new("中間点リスト", |cc, handle| {
            Ok(Box::new(gui::MidpointListApp::new(cc, handle)))
        }) {
            Ok(window) => window,
            Err(error) => {
                tracing::error!("ウィンドウを作成できません: {error}");
                return;
            }
        };

        match window.handle() {
            Ok(handle) => {
                if let Err(error) = registry.register_window_client("中間点リスト", &handle) {
                    tracing::error!("ウィンドウ登録に失敗しました: {error}");
                }
            }
            Err(error) => tracing::error!("ウィンドウハンドルを取得できません: {error}"),
        }

        // フォーカス変更・オブジェクト更新・シーン変更を監視する。
        // コールバック内では読み取りをせず、GUI側でまとめて確認する。
        for event in [
            EventType::UpdateObject,
            EventType::ChangeFocusObject,
            EventType::ChangeEditScene,
        ] {
            registry.register_event_listener(event, on_host_event);
        }

        *self.window.lock() = Some(window);
    }
}

aviutl2::register_generic_plugin!(MidpointListPlugin);
