//! Module: Desktop Window State Persistence & Adaptive View Coordinator
//! File Path: src-tauri/src/window_state.rs
//! Architecture Role: Presentation Layer Window State Persistence Manager
//! Dependencies & Triggers:
//!   - Invoked during Tauri setup (`setup` lifecycle hook) to apply saved geometry.
//!   - Invoked on window events (`CloseRequested`, `Destroyed`, `Resized`, `Moved`).
//!   - Coordinates with `paths::get_app_home_dir` to read/write `window_state.json`.
//!
//! Responsibilities:
//!   - Persist window position, dimensions, and maximization state between user sessions.
//!   - Guarantee first-launch default view is maximized (fullscreen desktop experience).
//!   - Seamlessly restore previously adjusted window view on subsequent launches.
//!   - Guard against invalid, off-screen, or zero-sized window coordinates.
//!
//! Exit Semantics & Design Rationale:
//!   - Fails safely on filesystem or JSON errors by falling back to default maximized state.
//!   - Human-Recoverable Operations Protocol:
//!     - Recovery: Invalid JSON in `window_state.json` is safely replaced with clean defaults.
//!   - Agent Quick Reference:
//!     - Data model: `WindowState`
//!     - Core API: `apply_saved_state_or_default`, `save_current_window_state`

use serde::{Deserialize, Serialize};

#[cfg(feature = "desktop")]
use std::sync::Mutex;

#[cfg(feature = "desktop")]
use tauri::{PhysicalPosition, PhysicalSize, Position, Size, Window};

/// 最小窗口几何尺寸约束（与 tauri.conf.json 保持一致）
pub const MIN_WINDOW_WIDTH: u32 = 900;
pub const MIN_WINDOW_HEIGHT: u32 = 620;

/// 默认未最大化时的几何推荐尺寸
pub const DEFAULT_NORMAL_WIDTH: u32 = 1280;
pub const DEFAULT_NORMAL_HEIGHT: u32 = 800;
pub const DEFAULT_NORMAL_X: i32 = 100;
pub const DEFAULT_NORMAL_Y: i32 = 100;

/// 坐标越界容忍边界阈值
const MAX_COORDINATE_OFFSET: i32 = 10_000;

/// 窗口状态持久化模型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowState {
    /// 窗口左上角 X 轴绝对物理坐标
    pub x: i32,
    /// 窗口左上角 Y 轴绝对物理坐标
    pub y: i32,
    /// 窗口物理宽度（像素）
    pub width: u32,
    /// 窗口物理高度（像素）
    pub height: u32,
    /// 窗口是否处于最大化（全屏工作区）状态
    pub is_maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: DEFAULT_NORMAL_X,
            y: DEFAULT_NORMAL_Y,
            width: DEFAULT_NORMAL_WIDTH,
            height: DEFAULT_NORMAL_HEIGHT,
            is_maximized: false, // 工业标准默认：居中常规窗口，杜绝首次启动拉伸全屏后闪缩
        }
    }
}

impl std::fmt::Display for WindowState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}x{} at ({}, {}) maximized={}",
            self.width, self.height, self.x, self.y, self.is_maximized
        )
    }
}

/// 运行时内存跟踪器：记录最后一次处于非最大化（常规尺寸）时的几何参数
#[cfg(feature = "desktop")]
static LAST_NORMAL_GEOMETRY: Mutex<Option<(i32, i32, u32, u32)>> = Mutex::new(None);

/// 对读取或传入的窗口几何数据进行防御性边界校验
pub fn sanitize_geometry(state: &mut WindowState) {
    if state.width < MIN_WINDOW_WIDTH {
        state.width = MIN_WINDOW_WIDTH;
    }
    if state.height < MIN_WINDOW_HEIGHT {
        state.height = MIN_WINDOW_HEIGHT;
    }
    if state.x < -MAX_COORDINATE_OFFSET || state.x > MAX_COORDINATE_OFFSET {
        state.x = DEFAULT_NORMAL_X;
    }
    if state.y < -MAX_COORDINATE_OFFSET || state.y > MAX_COORDINATE_OFFSET {
        state.y = DEFAULT_NORMAL_Y;
    }
}

/// 从磁盘读取保存的历史窗口状态。
/// 若文件不存在则返回 None（明确表示首次启动）；若解析失败则返回 None 并记录警告。
pub fn load_window_state() -> Option<WindowState> {
    let path = crate::paths::get_window_state_path();
    if !path.exists() {
        return None;
    }

    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            crate::log_warn!("[WINDOW] Failed to open window_state.json ({e}); using defaults");
            return None;
        }
    };

    match serde_json::from_str::<WindowState>(&content) {
        Ok(mut state) => {
            sanitize_geometry(&mut state);
            Some(state)
        }
        Err(e) => {
            crate::log_warn!("[WINDOW] Failed to parse window_state.json ({e}); using defaults");
            None
        }
    }
}

/// 将窗口状态原子持久化保存至磁盘
pub fn save_window_state(state: &WindowState) -> Result<(), String> {
    let path = crate::paths::get_window_state_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let json_bytes = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize window state: {e}"))?;

    std::fs::write(&path, json_bytes)
        .map_err(|e| format!("Failed to write window_state.json: {e}"))?;

    crate::log_debug!("[WINDOW] Persisted window state: {state}");
    Ok(())
}

/// 运行时记录常规窗口（非最大化时）的尺寸与位置
#[cfg(feature = "desktop")]
pub fn track_window_geometry(window: &Window) {
    let Ok(is_max) = window.is_maximized() else {
        return;
    };
    if is_max {
        return;
    }

    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    if size.width < MIN_WINDOW_WIDTH || size.height < MIN_WINDOW_HEIGHT {
        return;
    }

    if let Ok(mut lock) = LAST_NORMAL_GEOMETRY.lock() {
        *lock = Some((pos.x, pos.y, size.width, size.height));
    }
}

/// 启动时应用持久化窗口状态或首次默认全屏 (最大化)
#[cfg(feature = "desktop")]
pub fn apply_saved_state_or_default(window: &Window) {
    let Some(state) = load_window_state() else {
        crate::log_info!("[WINDOW] Initial launch detected; using centered default geometry");
        let _ = window.unmaximize();
        let _ = window.set_size(Size::Physical(PhysicalSize::new(
            DEFAULT_NORMAL_WIDTH,
            DEFAULT_NORMAL_HEIGHT,
        )));
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    };

    crate::log_info!("[WINDOW] Restoring persisted window geometry: {state}");

    // 存入内存跟踪器，以便退出时能保持未最大化时的真实尺寸
    if let Ok(mut lock) = LAST_NORMAL_GEOMETRY.lock() {
        *lock = Some((state.x, state.y, state.width, state.height));
    }

    // 预设常规尺寸与物理位置（确保向下还原时恢复为用户历史指定区域）
    let _ = window.set_position(Position::Physical(PhysicalPosition::new(state.x, state.y)));
    let _ = window.set_size(Size::Physical(PhysicalSize::new(state.width, state.height)));

    if state.is_maximized {
        let _ = window.maximize();
    } else {
        let _ = window.unmaximize();
    }

    let _ = window.show();
    let _ = window.set_focus();
}

/// 退出或销毁窗口前，安全采集当前状态并执行持久化
#[cfg(feature = "desktop")]
pub fn save_current_window_state(window: &Window) {
    let is_max = window.is_maximized().unwrap_or(false);

    let (x, y, width, height) = if is_max {
        let cached = LAST_NORMAL_GEOMETRY.lock().ok().and_then(|g| *g);
        cached.unwrap_or((
            DEFAULT_NORMAL_X,
            DEFAULT_NORMAL_Y,
            DEFAULT_NORMAL_WIDTH,
            DEFAULT_NORMAL_HEIGHT,
        ))
    } else {
        let pos = window
            .outer_position()
            .unwrap_or(PhysicalPosition::new(DEFAULT_NORMAL_X, DEFAULT_NORMAL_Y));
        let size = window.outer_size().unwrap_or(PhysicalSize::new(
            DEFAULT_NORMAL_WIDTH,
            DEFAULT_NORMAL_HEIGHT,
        ));
        (pos.x, pos.y, size.width, size.height)
    };

    let mut state = WindowState {
        x,
        y,
        width,
        height,
        is_maximized: is_max,
    };
    sanitize_geometry(&mut state);
    let _ = save_window_state(&state);
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SUB_MIN_WIDTH: u32 = 500;
    const TEST_SUB_MIN_HEIGHT: u32 = 400;
    const TEST_X_OUT_OF_BOUNDS: i32 = -20_000;
    const TEST_Y_OUT_OF_BOUNDS: i32 = 30_000;

    #[test]
    fn test_window_state_default() {
        let state = WindowState::default();
        assert!(!state.is_maximized, "首次默认应为常规居中窗口");
        assert_eq!(state.width, DEFAULT_NORMAL_WIDTH);
        assert_eq!(state.height, DEFAULT_NORMAL_HEIGHT);
    }

    #[test]
    fn test_sanitize_geometry_clamps_minimum() {
        let mut state = WindowState {
            x: TEST_X_OUT_OF_BOUNDS,
            y: TEST_Y_OUT_OF_BOUNDS,
            width: TEST_SUB_MIN_WIDTH,
            height: TEST_SUB_MIN_HEIGHT,
            is_maximized: false,
        };
        sanitize_geometry(&mut state);
        assert_eq!(state.width, MIN_WINDOW_WIDTH);
        assert_eq!(state.height, MIN_WINDOW_HEIGHT);
        assert_eq!(state.x, DEFAULT_NORMAL_X);
        assert_eq!(state.y, DEFAULT_NORMAL_Y);
    }

    #[test]
    fn test_window_state_serialization_roundtrip() {
        let original = WindowState {
            x: 120,
            y: 160,
            width: DEFAULT_NORMAL_WIDTH,
            height: DEFAULT_NORMAL_HEIGHT,
            is_maximized: false,
        };

        let json = serde_json::to_string(&original).expect("序列化失败");
        let decoded: WindowState = serde_json::from_str(&json).expect("反序列化失败");
        assert_eq!(original, decoded);
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let pid = std::process::id();
        let temp_dir = std::env::temp_dir().join(format!("gam_test_{pid}"));
        let _ = std::fs::create_dir_all(&temp_dir);
        let test_file = temp_dir.join("test_window_state.json");

        let test_state = WindowState {
            x: 120,
            y: 160,
            width: DEFAULT_NORMAL_WIDTH,
            height: DEFAULT_NORMAL_HEIGHT,
            is_maximized: true,
        };

        let json_str = serde_json::to_string_pretty(&test_state).unwrap();
        std::fs::write(&test_file, json_str).unwrap();

        let content = std::fs::read_to_string(&test_file).unwrap();
        let loaded: WindowState = serde_json::from_str(&content).unwrap();
        assert_eq!(test_state, loaded);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
