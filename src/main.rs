#![cfg_attr(all(not(debug_assertions), not(feature = "console")), windows_subsystem = "windows")]

//! Firefox 右键菜单编辑器
//!
//! 勾选 = 菜单项保留；取消勾选 = 生成 `display: none !important` 写进
//! Firefox 配置目录下的 chrome/userChrome.css。
//!
//! 数据对应 Firefox 161.0.1，详见 src/data.rs 顶部说明。

mod data;

use data::{Item, Kind, Scene, DATA_NOTE, ITEMS};
use eframe::egui::{self, Color32, RichText};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const FF_VERSION: &str = "161.0.1";

/// 菜单数据逐项比对过的 Firefox 版本（由 tools/fetch_menu_ids.ps1 跨版本扫描得出）。
/// 只要本机版本在这份清单里，菜单结构就与 ITEMS 一致，不必再按字符串相等告警。
const VALIDATED_VERSIONS: &[&str] = &[
    "153.0", "155.0", "157.0", "158.0", "159.0", "160.0", "161.0", "161.0.1", "162.0",
];

const BEGIN: &str = "/* ===== Firefox 右键菜单编辑器 BEGIN ===== */";
const END: &str = "/* ===== Firefox 右键菜单编辑器 END ===== */";
const APP_DIR: &str = "firefox-context-menu-editor";

// ---------------------------------------------------------------- 配置读取

#[derive(Clone)]
struct Profile {
    name: String,
    path: PathBuf,
}

fn firefox_root() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Mozilla").join("Firefox"))
}

fn read_ini(path: &Path) -> Vec<(String, Vec<(String, String)>)> {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let Ok(text) = fs::read_to_string(path) else {
        return sections;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            sections.push((line[1..line.len() - 1].to_string(), Vec::new()));
        } else if let Some(eq) = line.find('=') {
            if let Some(last) = sections.last_mut() {
                last.1.push((
                    line[..eq].trim().to_string(),
                    line[eq + 1..].trim().to_string(),
                ));
            }
        }
    }
    sections
}

fn find_profiles() -> Vec<Profile> {
    let Some(root) = firefox_root() else {
        return Vec::new();
    };
    let sections = read_ini(&root.join("profiles.ini"));
    let mut default_path: Option<String> = None;
    for (name, kv) in &sections {
        if name.starts_with("Install") {
            if let Some((_, v)) = kv.iter().find(|(k, _)| k == "Default") {
                default_path = Some(v.clone());
            }
        }
    }
    let mut list: Vec<Profile> = Vec::new();
    for (name, kv) in &sections {
        if !name.starts_with("Profile") {
            continue;
        }
        let get = |key: &str| {
            kv.iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        let pname = get("Name");
        let ppath = get("Path");
        if ppath.is_empty() {
            continue;
        }
        let relative = get("IsRelative") != "0";
        let full = if relative {
            root.join(&ppath)
        } else {
            PathBuf::from(&ppath)
        };
        if !full.exists() {
            continue;
        }
        list.push(Profile {
            name: if pname.is_empty() { ppath } else { pname },
            path: full,
        });
    }
    if let Some(def) = default_path {
        if let Some(pos) = list.iter().position(|p| {
            p.path
                .file_name()
                .map(|n| n.to_string_lossy() == def.as_str())
                .unwrap_or(false)
                || p.path.to_string_lossy().ends_with(def.as_str())
        }) {
            let p = list.remove(pos);
            list.insert(0, p);
        }
    }
    list
}

fn detect_version(profile: &Profile) -> Option<String> {
    let text = fs::read_to_string(profile.path.join("compatibility.ini")).ok()?;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("LastVersion=") {
            return Some(v.split('_').next().unwrap_or(v).to_string());
        }
    }
    None
}

fn settings_file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    let dir = PathBuf::from(base).join(APP_DIR);
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.json"))
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Settings {
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    profile: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    /// 用户已点过「忽略此版本」的 Firefox 版本号
    #[serde(default)]
    ignore_version: Option<String>,
}

// ---------------------------------------------------------------- CSS 生成

fn strip_managed(text: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in text.lines() {
        if line.contains("Firefox 右键菜单编辑器 BEGIN") {
            skip = true;
            continue;
        }
        if line.contains("Firefox 右键菜单编辑器 END") {
            skip = false;
            continue;
        }
        if !skip {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn build_css(hidden: &BTreeSet<String>) -> String {
    let mut s = String::new();
    s.push_str(BEGIN);
    s.push('\n');
    s.push_str(&format!(
        "/* Firefox {FF_VERSION} · 共隐藏 {} 项 · 未勾选的菜单项在此隐藏 */\n",
        hidden.len()
    ));
    s.push_str("/* 本段由 firefox-context-menu-editor 维护，重新生成会整段替换，段外内容不受影响 */\n");

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for scene in Scene::ALL {
        let picked: Vec<&Item> = ITEMS
            .iter()
            .filter(|i| {
                i.scenes.contains(&scene) && hidden.contains(i.id) && !seen.contains(i.id)
            })
            .collect();
        if picked.is_empty() {
            continue;
        }
        s.push_str(&format!("\n/* ---- {} ---- */\n", scene.label()));
        for it in picked {
            seen.insert(it.id);
            s.push_str(&format!(
                "#{} {{ display: none !important; }} /* {} */\n",
                it.id, it.label
            ));
        }
    }

    // 兜底：配置里残留了当前数据集中不存在的 id，也照样输出
    let leftovers: Vec<&String> = hidden.iter().filter(|id| !seen.contains(id.as_str())).collect();
    if !leftovers.is_empty() {
        s.push_str("\n/* ---- 其他（当前数据表里没有的 id） ---- */\n");
        for id in leftovers {
            s.push_str(&format!("#{id} {{ display: none !important; }}\n"));
        }
    }

    s.push_str(END);
    s.push('\n');
    s
}

fn now_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}

// ---------------------------------------------------------------- 主题

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ThemeId {
    Midnight,
    Paper,
    Graphite,
    Mint,
}

impl ThemeId {
    const ALL: [ThemeId; 4] = [Self::Midnight, Self::Paper, Self::Graphite, Self::Mint];

    fn key(self) -> &'static str {
        match self {
            Self::Midnight => "midnight",
            Self::Paper => "paper",
            Self::Graphite => "graphite",
            Self::Mint => "mint",
        }
    }

    fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == s)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Midnight => "午夜蓝（深色）",
            Self::Paper => "纸白（浅色）",
            Self::Graphite => "石墨（深灰 + 橙）",
            Self::Mint => "薄荷（浅绿）",
        }
    }

    fn short_name(self) -> &'static str {
        match self {
            Self::Midnight => "午夜蓝",
            Self::Paper => "纸白",
            Self::Graphite => "石墨",
            Self::Mint => "薄荷",
        }
    }

    fn spec(self) -> Theme {
        match self {
            Self::Midnight => Theme {
                dark: true,
                bg: Color32::from_rgb(0x0e, 0x11, 0x17),
                panel: Color32::from_rgb(0x14, 0x19, 0x22),
                card: Color32::from_rgb(0x1c, 0x22, 0x2e),
                card_hover: Color32::from_rgb(0x25, 0x2d, 0x3c),
                stroke: Color32::from_rgb(0x2a, 0x33, 0x44),
                text: Color32::from_rgb(0xe8, 0xed, 0xf6),
                weak: Color32::from_rgb(0x8c, 0x97, 0xaa),
                accent: Color32::from_rgb(0x4c, 0x8d, 0xff),
                danger: Color32::from_rgb(0xff, 0x6b, 0x6b),
                warn: Color32::from_rgb(0xf0, 0xb4, 0x29),
            },
            Self::Paper => Theme {
                dark: false,
                bg: Color32::from_rgb(0xf1, 0xef, 0xe9),
                panel: Color32::from_rgb(0xfa, 0xf9, 0xf6),
                card: Color32::from_rgb(0xff, 0xff, 0xff),
                card_hover: Color32::from_rgb(0xf2, 0xf6, 0xff),
                stroke: Color32::from_rgb(0xe2, 0xdf, 0xd6),
                text: Color32::from_rgb(0x22, 0x26, 0x2c),
                weak: Color32::from_rgb(0x7b, 0x78, 0x70),
                accent: Color32::from_rgb(0x2f, 0x6f, 0xeb),
                danger: Color32::from_rgb(0xd6, 0x45, 0x45),
                warn: Color32::from_rgb(0xb0, 0x74, 0x0a),
            },
            Self::Graphite => Theme {
                dark: true,
                bg: Color32::from_rgb(0x16, 0x16, 0x16),
                panel: Color32::from_rgb(0x1e, 0x1e, 0x1e),
                card: Color32::from_rgb(0x27, 0x27, 0x27),
                card_hover: Color32::from_rgb(0x31, 0x31, 0x31),
                stroke: Color32::from_rgb(0x36, 0x36, 0x36),
                text: Color32::from_rgb(0xf1, 0xf1, 0xf1),
                weak: Color32::from_rgb(0x9b, 0x9b, 0x9b),
                accent: Color32::from_rgb(0xff, 0x8a, 0x3d),
                danger: Color32::from_rgb(0xff, 0x5c, 0x5c),
                warn: Color32::from_rgb(0xf2, 0xb8, 0x3c),
            },
            Self::Mint => Theme {
                dark: false,
                bg: Color32::from_rgb(0xe9, 0xf2, 0xee),
                panel: Color32::from_rgb(0xf7, 0xfb, 0xf9),
                card: Color32::from_rgb(0xff, 0xff, 0xff),
                card_hover: Color32::from_rgb(0xec, 0xf8, 0xf3),
                stroke: Color32::from_rgb(0xd3, 0xe4, 0xdc),
                text: Color32::from_rgb(0x16, 0x33, 0x2b),
                weak: Color32::from_rgb(0x6b, 0x85, 0x7c),
                accent: Color32::from_rgb(0x12, 0xa3, 0x7b),
                danger: Color32::from_rgb(0xd9, 0x53, 0x4f),
                warn: Color32::from_rgb(0xb0, 0x74, 0x0a),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    bg: Color32,
    panel: Color32,
    card: Color32,
    card_hover: Color32,
    stroke: Color32,
    text: Color32,
    weak: Color32,
    accent: Color32,
    danger: Color32,
    warn: Color32,
}

/// "161.0.1" -> "161.0"
fn major_minor(v: &str) -> String {
    let mut it = v.split('.');
    match (it.next(), it.next()) {
        (Some(a), Some(b)) => format!("{a}.{b}"),
        _ => v.to_string(),
    }
}

/// 版本是否在已验证清单里（精确命中，或主.次版本命中同一分支）
fn version_validated(v: &str) -> bool {
    if VALIDATED_VERSIONS.contains(&v) {
        return true;
    }
    let mm = major_minor(v);
    VALIDATED_VERSIONS.iter().any(|x| major_minor(x) == mm)
}

fn text_on(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l > 150.0 {
        Color32::from_rgb(20, 22, 26)
    } else {
        Color32::WHITE
    }
}

fn apply_theme(ctx: &egui::Context, t: Theme) {
    let mut v = if t.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.override_text_color = Some(t.text);
    v.panel_fill = t.panel;
    v.window_fill = t.panel;
    v.extreme_bg_color = t.bg;
    v.faint_bg_color = t.card_hover;
    v.window_stroke = egui::Stroke::new(1.0_f32, t.stroke);
    v.window_rounding = egui::Rounding::same(14.0);
    v.menu_rounding = egui::Rounding::same(10.0);
    v.selection.bg_fill = t.accent.gamma_multiply(0.30);
    v.selection.stroke = egui::Stroke::new(1.0_f32, t.accent);
    v.hyperlink_color = t.accent;
    v.striped = true;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.panel;
    w.noninteractive.weak_bg_fill = t.panel;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, t.stroke);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, t.text);
    w.noninteractive.rounding = egui::Rounding::same(8.0);

    w.inactive.bg_fill = t.card;
    w.inactive.weak_bg_fill = t.card;
    w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, t.stroke);
    w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, t.text);
    w.inactive.rounding = egui::Rounding::same(8.0);

    w.hovered.bg_fill = t.card_hover;
    w.hovered.weak_bg_fill = t.card_hover;
    w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, t.accent.gamma_multiply(0.7));
    w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, t.text);
    w.hovered.rounding = egui::Rounding::same(8.0);

    w.active.bg_fill = t.accent;
    w.active.weak_bg_fill = t.accent;
    w.active.bg_stroke = egui::Stroke::new(1.0_f32, t.accent);
    w.active.fg_stroke = egui::Stroke::new(1.0_f32, text_on(t.accent));
    w.active.rounding = egui::Rounding::same(8.0);

    let mut style = (*ctx.style()).clone();
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(13.0, 7.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.scroll.bar_width = 8.0;
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::proportional(19.0),
    );
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::monospace(12.5),
    );
    ctx.set_style(style);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    ShowAll,
    HideAll,
}

// ---------------------------------------------------------------- 应用状态

struct App {
    hidden: BTreeSet<String>,
    scene: Option<Scene>,
    search: String,
    only_hidden: bool,
    show_seps: bool,
    show_ids: bool,
    profiles: Vec<Profile>,
    profile_idx: usize,
    installed_version: Option<String>,
    ignore_version: Option<String>,
    version_popup: bool,
    version_chip_rect: Option<egui::Rect>,
    css: String,
    preview_open: bool,
    status: String,
    theme: ThemeId,
    applied_theme: Option<ThemeId>,
    pending: Option<Pending>,
    shot: Option<PathBuf>,
    frames: u32,
    shot_done: bool,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        theme: Option<ThemeId>,
        shot: Option<PathBuf>,
        pending: Option<Pending>,
    ) -> Self {
        setup_fonts(&cc.egui_ctx);
        let mut app = Self {
            hidden: BTreeSet::new(),
            scene: None,
            search: String::new(),
            only_hidden: false,
            show_seps: true,
            show_ids: true,
            profiles: find_profiles(),
            profile_idx: 0,
            installed_version: None,
            ignore_version: None,
            version_popup: false,
            version_chip_rect: None,
            css: String::new(),
            preview_open: false,
            status: String::new(),
            theme: theme.unwrap_or(ThemeId::Midnight),
            applied_theme: None,
            pending,
            shot,
            frames: 0,
            shot_done: false,
        };
        app.load_settings();
        if let Some(t) = theme {
            app.theme = t;
        }
        app.installed_version = app
            .profiles
            .get(app.profile_idx)
            .and_then(detect_version);
        if app.profiles.is_empty() {
            app.status = "没有在 %APPDATA%\\Mozilla\\Firefox\\profiles.ini 里找到配置目录".into();
        } else {
            app.status = format!("已检测到 {} 个配置目录", app.profiles.len());
        }
        app
    }

    fn load_settings(&mut self) {
        let Some(path) = settings_file() else { return };
        let Ok(text) = fs::read_to_string(path) else { return };
        let Ok(s) = serde_json::from_str::<Settings>(&text) else { return };
        self.hidden = s.hidden.into_iter().collect();
        if let Some(t) = s.theme.as_deref().and_then(ThemeId::from_key) {
            self.theme = t;
        }
        self.ignore_version = s.ignore_version;
        if let Some(name) = s.profile {
            if let Some(pos) = self.profiles.iter().position(|p| p.name == name) {
                self.profile_idx = pos;
            }
        }
    }

    fn save_settings(&self) {
        let Some(path) = settings_file() else { return };
        let s = Settings {
            hidden: self.hidden.iter().cloned().collect(),
            profile: self.profiles.get(self.profile_idx).map(|p| p.name.clone()),
            theme: Some(self.theme.key().to_string()),
            ignore_version: self.ignore_version.clone(),
        };
        if let Ok(text) = serde_json::to_string_pretty(&s) {
            let _ = fs::write(path, text);
        }
    }

    fn toggle(&mut self, id: &'static str, visible: bool) {
        if visible {
            self.hidden.remove(id);
        } else {
            self.hidden.insert(id.to_string());
        }
        self.save_settings();
    }

    fn css_target(&self) -> Option<PathBuf> {
        self.profiles
            .get(self.profile_idx)
            .map(|p| p.path.join("chrome").join("userChrome.css"))
    }

    fn apply(&mut self) {
        let Some(target) = self.css_target() else {
            self.status = "没有可用的 Firefox 配置目录".into();
            return;
        };
        let Some(dir) = target.parent() else { return };
        if let Err(e) = fs::create_dir_all(dir) {
            self.status = format!("创建 chrome 目录失败：{e}");
            return;
        }
        let old = fs::read_to_string(&target).unwrap_or_default();
        if target.exists() {
            let bak = dir.join(format!("userChrome.css.bak-{}", now_stamp()));
            let _ = fs::copy(&target, &bak);
        }
        let rest = strip_managed(&old);
        let mut out = rest.trim_end().to_string();
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&build_css(&self.hidden));
        match fs::write(&target, out) {
            Ok(_) => {
                self.status = format!(
                    "已写入 {}（隐藏 {} 项）。重启 Firefox 后生效。",
                    target.display(),
                    self.hidden.len()
                )
            }
            Err(e) => self.status = format!("写入失败：{e}"),
        }
    }
}

/// 找一个能显示中文的系统字体。三个平台各有一批常见位置，
/// 直连路径都失败时再扫字体目录里名字带 CJK 关键字的文件。
///
/// 顺序参照 uulan：Windows 上用 Microsoft YaHei UI（msyh.ttc 里就带这个 face），
/// 而不是等线 Deng —— 等线笔画偏细偏方，中文长段落观感差一档。
fn find_cjk_font() -> Option<Vec<u8>> {
    let hardcoded = [
        // Windows：雅黑优先，等线/黑体/宋体依次兜底
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyh.ttf",
        "C:/Windows/Fonts/msyhl.ttc",
        "C:/Windows/Fonts/Deng.ttf",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/simsun.ttc",
        // macOS
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
        "/Library/Fonts/Arial Unicode.ttf",
        // Linux
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/truetype/arphic/uming.ttc",
    ];
    for path in hardcoded {
        if let Ok(bytes) = fs::read(path) {
            if bytes.len() > 100_000 {
                return Some(bytes);
            }
        }
    }

    const KEYS: [&str; 12] = [
        "cjk", "noto", "msyh", "simhei", "pingfang", "hiragino", "heiti", "songti", "wqy",
        "sourcehan", "droidsansfallback", "uming",
    ];
    let mut dirs: Vec<std::path::PathBuf> = vec![
        "/usr/share/fonts".into(),
        "/usr/local/share/fonts".into(),
        "/System/Library/Fonts".into(),
        "/Library/Fonts".into(),
    ];
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        dirs.push(std::path::PathBuf::from(home).join(".local/share/fonts"));
    }

    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
        if depth > 4 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, depth + 1, out);
            } else if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                let lower = name.to_lowercase();
                if lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc") {
                    out.push(p);
                }
            }
        }
    }

    let mut files = Vec::new();
    for d in &dirs {
        walk(d, 0, &mut files);
    }
    files.sort();
    for f in files {
        let name = f
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if KEYS.iter().any(|k| name.contains(k)) {
            if let Ok(bytes) = fs::read(&f) {
                if bytes.len() > 100_000 {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn read_any(paths: &[&str]) -> Option<Vec<u8>> {
    paths
        .iter()
        .find_map(|p| fs::read(p).ok().filter(|b| b.len() > 10_000))
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut prop: Vec<String> = Vec::new();
    let mut mono: Vec<String> = Vec::new();

    // 参照 uulan 的字体栈：拉丁字母/数字走系统 UI 字体（Windows 是 Segoe UI），
    // 汉字接在它后面用 Microsoft YaHei UI。混排时字形粗细和系统原生控件一致。
    if let Some(bytes) = read_any(&[
        "C:/Windows/Fonts/segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]) {
        fonts
            .font_data
            .insert("ui".to_owned(), egui::FontData::from_owned(bytes).into());
        prop.push("ui".to_owned());
    }
    if let Some(bytes) = read_any(&[
        "C:/Windows/Fonts/consola.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ]) {
        fonts
            .font_data
            .insert("mono".to_owned(), egui::FontData::from_owned(bytes).into());
        mono.push("mono".to_owned());
    }
    if let Some(bytes) = find_cjk_font() {
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
        prop.push("cjk".to_owned());
        mono.push("cjk".to_owned());
    }

    let p = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    for (i, name) in prop.into_iter().enumerate() {
        p.insert(i, name);
    }
    let m = fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default();
    for (i, name) in mono.into_iter().enumerate() {
        m.insert(i, name);
    }

    ctx.set_fonts(fonts);
}

fn hover_text(it: &Item) -> String {
    let scenes: Vec<&str> = it.scenes.iter().map(|s| s.label()).collect();
    format!(
        "#{}\n出现场景：{}\n\n{}",
        it.id,
        scenes.join("、"),
        if it.note.is_empty() {
            "无额外条件"
        } else {
            it.note
        }
    )
}

// ---------------------------------------------------------------- UI

fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::proportional(11.0), fg);
    let pad = egui::vec2(8.0, 3.0);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::hover());
    ui.painter().rect_filled(rect, 999.0, bg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label)).min_size(egui::vec2(0.0, 30.0)))
}

fn solid_button(ui: &mut egui::Ui, label: &str, fill: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(text_on(fill)).strong())
            .fill(fill)
            .min_size(egui::vec2(0.0, 30.0)),
    )
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != Some(self.theme) {
            apply_theme(ctx, self.theme());
            self.applied_theme = Some(self.theme);
        }
        self.handle_shot(ctx);

        self.top_bar(ctx);
        self.version_popup_ui(ctx);
        self.bottom_bar(ctx);
        self.side_bar(ctx);
        self.center(ctx);
        self.preview_window(ctx);
        self.confirm_dialog(ctx);
    }
}

impl App {
    fn theme(&self) -> Theme {
        self.theme.spec()
    }

    fn handle_shot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        if self.shot_done {
            return;
        }
        self.frames += 1;
        if self.frames == 3 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        if self.frames > 3 {
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                match save_bmp(&path, &img) {
                    Ok(_) => self.status = format!("已保存截图 {}", path.display()),
                    Err(e) => self.status = format!("截图失败：{e}"),
                }
                self.shot_done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::none()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0_f32, t.stroke))
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("勾选 = 在菜单里显示 · 取消勾选 = 隐藏")
                            .size(12.0)
                            .color(t.weak),
                    )
                    .on_hover_text(DATA_NOTE);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for id in ThemeId::ALL.into_iter().rev() {
                            self.theme_chip(ui, id);
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("皮肤").size(11.0).color(t.weak));
                    });
                });

                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("目标配置").size(11.5).color(t.weak));
                    if self.profiles.is_empty() {
                        ui.colored_label(t.danger, "未检测到 Firefox 配置目录");
                    } else {
                        let current = self.profiles[self.profile_idx].name.clone();
                        egui::ComboBox::from_id_salt("profile-combo")
                            .selected_text(current)
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                for (i, p) in self.profiles.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            self.profile_idx == i,
                                            p.name.clone(),
                                        )
                                        .clicked()
                                    {
                                        self.profile_idx = i;
                                        self.installed_version =
                                            self.profiles.get(i).and_then(detect_version);
                                        self.ignore_version = None;
                                        self.version_popup = false;
                                        self.save_settings();
                                    }
                                }
                            });
                        if ghost_button(ui, "重新检测").clicked() {
                            self.profiles = find_profiles();
                            self.profile_idx = 0;
                            self.installed_version =
                                self.profiles.first().and_then(detect_version);
                            self.ignore_version = None;
                            self.version_popup = false;
                            self.status =
                                format!("重新检测到 {} 个配置目录", self.profiles.len());
                        }
                    }

                    ui.add_space(10.0);
                    self.version_chip(ui);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.status.is_empty() {
                            ui.label(RichText::new(&self.status).size(11.5).color(t.weak));
                        }
                    });
                });

                if let Some(target) = self.css_target() {
                    ui.label(
                        RichText::new(target.display().to_string())
                            .monospace()
                            .size(11.0)
                            .color(t.weak.gamma_multiply(0.9)),
                    );
                }
            });
    }

    /// 皮肤选择：带色点和名字的胶囊按钮，点一下就整套换色并记住
    fn theme_chip(&mut self, ui: &mut egui::Ui, id: ThemeId) {
        let t = self.theme();
        let spec = id.spec();
        let selected = self.theme == id;

        let fg = if selected {
            t.text
        } else {
            t.text.gamma_multiply(0.88)
        };
        let galley = ui.painter().layout_no_wrap(
            id.short_name().to_owned(),
            egui::FontId::proportional(11.5),
            fg,
        );
        let w = galley.size().x + 36.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 26.0), egui::Sense::click());
        let p = ui.painter().with_clip_rect(ui.clip_rect());

        let fill = if selected {
            spec.accent.gamma_multiply(0.22)
        } else if resp.hovered() {
            t.card_hover
        } else {
            t.card
        };
        let stroke = if selected {
            egui::Stroke::new(1.3_f32, spec.accent)
        } else {
            egui::Stroke::new(1.0_f32, t.stroke)
        };
        p.rect(rect.shrink2(egui::vec2(0.0, 1.0)), 13.0, fill, stroke);
        p.circle_filled(
            egui::pos2(rect.left() + 13.0, rect.center().y),
            4.5,
            spec.accent,
        );
        p.galley(
            egui::pos2(
                rect.left() + 22.0,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );

        if resp.clicked() {
            self.theme = id;
            self.save_settings();
        }
        resp.on_hover_text(id.name());
    }

    /// 版本状态胶囊：圆点 + 短语，表示"数据是否覆盖到当前 Firefox"
    fn version_chip(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let installed = self.installed_version.clone();
        let ignored = installed
            .as_deref()
            .is_some_and(|v| self.ignore_version.as_deref() == Some(v));
        let validated = installed.as_deref().is_some_and(version_validated);

        let (dot, label, hover, clickable) = match (&installed, ignored, validated) {
            (None, _, _) => (
                t.weak.gamma_multiply(0.7),
                "未检测到版本".to_string(),
                "读不到配置目录里的 compatibility.ini，可能还没用这个配置启动过 Firefox".to_string(),
                false,
            ),
            (Some(v), true, _) => (
                t.weak,
                format!("{v} · 已忽略"),
                "该版本的提示已忽略；切换配置目录或点「重新检测」可恢复".to_string(),
                false,
            ),
            (Some(v), false, true) => (
                t.accent,
                format!("{v} · 已适配"),
                format!(
                    "菜单数据基准 Firefox {FF_VERSION}，共 {} 项；{v} 的菜单结构与数据逐项一致（已覆盖 153.0–162.0）",
                    ITEMS.len()
                ),
                false,
            ),
            (Some(v), false, false) => (
                t.warn,
                format!("{v} · 未验证"),
                "这个版本没做过逐项比对，菜单可能与内置数据有出入；点击查看处理方式".to_string(),
                true,
            ),
        };

        let fg = t.text.gamma_multiply(0.85);
        let galley =
            ui.painter()
                .layout_no_wrap(label, egui::FontId::proportional(11.5), fg);
        let pad = egui::vec2(9.0, 4.0);
        let dot_box = 14.0;
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(
                galley.size().x + pad.x * 2.0 + dot_box,
                galley.size().y + pad.y * 2.0,
            ),
            if clickable {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );

        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let fill = if clickable && resp.hovered() {
            t.card_hover
        } else {
            t.card
        };
        p.rect(
            rect.shrink2(egui::vec2(0.0, 1.0)),
            999.0,
            fill,
            egui::Stroke::new(1.0_f32, t.stroke),
        );
        p.circle_filled(
            egui::pos2(rect.left() + pad.x + 3.0, rect.center().y),
            3.0,
            dot,
        );
        p.galley(
            egui::pos2(
                rect.left() + pad.x + dot_box,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );

        self.version_chip_rect = Some(rect);
        if clickable && resp.clicked() {
            self.version_popup = !self.version_popup;
        }
        resp.on_hover_text(hover);
    }

    /// 未验证版本的说明浮层：说清后果，并给出「忽略此版本」
    fn version_popup_ui(&mut self, ctx: &egui::Context) {
        if !self.version_popup {
            return;
        }
        let (Some(rect), Some(v)) = (self.version_chip_rect, self.installed_version.clone())
        else {
            self.version_popup = false;
            return;
        };
        let t = self.theme();
        let width = 340.0;
        let x = rect
            .left()
            .min(ctx.screen_rect().right() - width - 16.0)
            .max(8.0);

        let mut close = false;
        let mut ignore_now = false;

        let ir = egui::Area::new(egui::Id::new("version-popup"))
            .order(egui::Order::Tooltip)
            .fixed_pos(egui::pos2(x, rect.bottom() + 8.0))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0_f32, t.stroke))
                    .rounding(egui::Rounding::same(12.0))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 8.0),
                        blur: 24.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(if t.dark { 150 } else { 70 }),
                    })
                    .inner_margin(egui::Margin::same(16.0))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.label(
                            RichText::new(format!("Firefox {v} 未做过比对"))
                                .size(13.5)
                                .strong()
                                .color(t.text),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "内置菜单数据基于 Firefox {FF_VERSION}（{} 项）。版本升级可能增删菜单项或改 id：隐藏规则照旧生效，只是可能漏掉新增项，或对已消失的 id 生成无效规则，不会弄坏浏览器。",
                                ITEMS.len()
                            ))
                            .size(12.0)
                            .color(t.weak)
                            .line_height(Some(18.0)),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ghost_button(ui, "知道了").clicked() {
                                close = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if solid_button(ui, "忽略此版本", t.accent).clicked() {
                                        ignore_now = true;
                                    }
                                },
                            );
                        });
                    });
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if ctx.input(|i| i.pointer.any_click()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !ir.response.rect.contains(pos) && !rect.contains(pos) {
                    close = true;
                }
            }
        }

        if ignore_now {
            self.ignore_version = Some(v.clone());
            self.save_settings();
            self.status = format!("已忽略 {v} 的版本提示");
            close = true;
        }
        if close {
            self.version_popup = false;
        }
    }

    fn bottom_bar(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        egui::TopBottomPanel::bottom("bottom")
            .frame(
                egui::Frame::none()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0_f32, t.stroke))
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if solid_button(ui, "写入 Firefox", t.accent).clicked() {
                        self.apply();
                    }
                    if ghost_button(ui, "预览 CSS").clicked() {
                        self.css = build_css(&self.hidden);
                        self.preview_open = true;
                    }
                    if ghost_button(ui, "保存配置").clicked() {
                        self.save_settings();
                        self.status = "配置已保存".into();
                    }

                    ui.add_space(10.0);

                    if ghost_button(ui, "全部显示").clicked() {
                        self.pending = Some(Pending::ShowAll);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("全部隐藏").color(t.danger).strong(),
                            )
                            .fill(t.card)
                            .stroke(egui::Stroke::new(1.0_f32, t.danger.gamma_multiply(0.6)))
                            .min_size(egui::vec2(0.0, 30.0)),
                        )
                        .clicked()
                    {
                        self.pending = Some(Pending::HideAll);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "已隐藏 {} / {}",
                                self.hidden.len(),
                                ITEMS.len()
                            ))
                            .size(12.0)
                            .color(t.text),
                        );
                        ui.label(RichText::new("重启 Firefox 后生效").size(11.0).color(t.weak));
                    });
                });
            });
    }

    fn side_bar(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        egui::SidePanel::left("left")
            .resizable(false)
            .exact_width(252.0)
            .frame(
                egui::Frame::none()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0_f32, t.stroke))
                    .inner_margin(egui::Margin::symmetric(10.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("搜索菜单名或 #id")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new("场景").size(10.5).color(t.weak));
                        ui.add_space(2.0);

                        if self.scene_row(ui, None, "全部菜单项", self.hidden.len(), ITEMS.len()) {
                            self.scene = None;
                        }
                        for scene in Scene::ALL {
                            let total = ITEMS.iter().filter(|i| i.scenes.contains(&scene)).count();
                            let hidden = ITEMS
                                .iter()
                                .filter(|i| i.scenes.contains(&scene) && self.hidden.contains(i.id))
                                .count();
                            if self.scene_row(ui, Some(scene), scene.label(), hidden, total) {
                                self.scene = Some(scene);
                            }
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("过滤").size(10.5).color(t.weak));
                        ui.checkbox(&mut self.only_hidden, "只看已隐藏");
                        ui.checkbox(&mut self.show_seps, "显示分隔线");
                        ui.checkbox(&mut self.show_ids, "显示 id");

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("勾选 = 保留，不勾 = 隐藏；同一项在多个场景共用同一个状态。")
                                .size(10.5)
                                .color(t.weak.gamma_multiply(0.9)),
                        );
                        ui.add_space(8.0);
                    });
            });
    }

    /// 场景行：右侧显示「已隐藏 / 总数」，如 `3/19`
    fn scene_row(
        &mut self,
        ui: &mut egui::Ui,
        scene: Option<Scene>,
        label: &str,
        hidden: usize,
        total: usize,
    ) -> bool {
        let t = self.theme();
        let selected = self.scene == scene;
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
        let p = ui.painter();
        let fill = if selected {
            t.accent.gamma_multiply(0.16)
        } else if resp.hovered() {
            t.card_hover
        } else {
            Color32::TRANSPARENT
        };
        p.rect(
            rect.shrink2(egui::vec2(0.0, 1.0)),
            8.0,
            fill,
            egui::Stroke::NONE,
        );
        if selected {
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 1.0, rect.top() + 7.0),
                egui::vec2(3.0, rect.height() - 14.0),
            );
            p.rect_filled(bar, 1.5, t.accent);
        }
        p.circle_filled(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            3.5,
            if selected {
                t.accent
            } else {
                t.weak.gamma_multiply(0.7)
            },
        );
        p.text(
            egui::pos2(rect.left() + 32.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            if selected { t.text } else { t.text.gamma_multiply(0.9) },
        );
        // 右侧「已隐藏/总数」：隐藏数为 0 时用弱色，非 0 用危险色，一眼看出哪些场景被动过
        let mono = egui::FontId::monospace(11.0);
        let right = rect.right() - 10.0;
        let top = rect.center().y - 7.0;
        let total_txt = format!("/{total}");
        let gt = ui
            .painter()
            .layout_no_wrap(total_txt, mono.clone(), t.weak);
        let gt_w = gt.size().x;
        ui.painter()
            .galley(egui::pos2(right - gt_w, top), gt, t.weak);

        let hid_color = if hidden > 0 {
            t.danger.gamma_multiply(if t.dark { 0.95 } else { 0.9 })
        } else {
            t.weak.gamma_multiply(0.75)
        };
        let gh = ui
            .painter()
            .layout_no_wrap(hidden.to_string(), mono, hid_color);
        let gh_w = gh.size().x;
        ui.painter().galley(
            egui::pos2(right - gt_w - gh_w, top),
            gh,
            hid_color,
        );

        resp.on_hover_text(format!("已隐藏 {hidden} 项，共 {total} 项"))
            .clicked()
    }

    fn center(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        let scene = self.scene;
        let list = self.make_list(scene);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(t.bg)
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let title = match scene {
                        None => "全部菜单项".to_string(),
                        Some(s) => s.label().to_string(),
                    };
                    ui.label(RichText::new(title).size(14.0).strong().color(t.text));
                    pill(
                        ui,
                        &format!("{} 项", list.len()),
                        t.weak,
                        t.card,
                    );
                    if let Some(s) = scene {
                        ui.label(RichText::new(s.hint()).size(11.0).color(t.weak));
                    }
                });
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if list.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("没有匹配的菜单项").color(t.weak));
                            });
                            return;
                        }
                        for it in list {
                            self.row(ui, it);
                        }
                        ui.add_space(16.0);
                    });
            });
    }

    fn preview_window(&mut self, ctx: &egui::Context) {
        if !self.preview_open {
            return;
        }
        let t = self.theme();
        let mut open = self.preview_open;
        egui::Window::new("CSS 预览")
            .open(&mut open)
            .default_size([780.0, 560.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ghost_button(ui, "重新生成").clicked() {
                        self.css = build_css(&self.hidden);
                    }
                    if ghost_button(ui, "复制").clicked() {
                        ui.ctx().output_mut(|o| o.copied_text = self.css.clone());
                        self.status = "CSS 已复制到剪贴板".into();
                    }
                    ui.label(
                        RichText::new(format!("{} 行", self.css.lines().count()))
                            .size(11.0)
                            .color(t.weak),
                    );
                });
                ui.separator();
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.monospace(self.css.as_str());
                    });
            });
        self.preview_open = open;
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.pending else { return };
        let t = self.theme();
        let screen = ctx.screen_rect();

        // 遮罩用图层画笔直接铺满窗口；Area 只负责吞掉点击，避免误触到底下的列表
        let dim = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("dim-layer"),
        ));
        dim.rect_filled(
            screen,
            0.0,
            Color32::from_black_alpha(if t.dark { 160 } else { 100 }),
        );
        egui::Area::new(egui::Id::new("dim-blocker"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_exact_size(screen.size(), egui::Sense::click());
            });

        let (title, body, confirm_label, confirm_fill) = match kind {
            Pending::ShowAll => (
                "恢复全部显示？",
                format!(
                    "当前有 {} 项被隐藏，确认后会全部恢复勾选，右键菜单变回完整状态。",
                    self.hidden.len()
                ),
                "恢复全部",
                t.accent,
            ),
            Pending::HideAll => (
                "隐藏全部菜单项？",
                format!(
                    "会把全部 {} 项都标记为隐藏，右键菜单将几乎变成空白，只能靠快捷键操作。这一步可撤销，但要自己逐项勾回来。",
                    ITEMS.len()
                ),
                "全部隐藏",
                t.danger,
            ),
        };

        let mut decision: Option<bool> = None;
        // 关键：遮罩在 Foreground，弹窗必须再高一层（Tooltip），否则会被遮罩盖住并抢走点击
        egui::Area::new(egui::Id::new("confirm-dialog"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0_f32, t.stroke))
                    .rounding(egui::Rounding::same(14.0))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 10.0),
                        blur: 30.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(if t.dark { 160 } else { 80 }),
                    })
                    .inner_margin(egui::Margin::same(20.0))
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.label(RichText::new(title).size(16.0).strong().color(t.text));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(body)
                                .size(12.5)
                                .color(t.weak)
                                .line_height(Some(19.0)),
                        );
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            if ghost_button(ui, "取消").clicked() {
                                decision = Some(false);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if solid_button(ui, confirm_label, confirm_fill).clicked() {
                                        decision = Some(true);
                                    }
                                },
                            );
                        });
                    });
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            decision = Some(false);
        }

        match decision {
            Some(true) => {
                match kind {
                    Pending::ShowAll => {
                        let n = self.hidden.len();
                        self.hidden.clear();
                        self.save_settings();
                        self.status = format!("已恢复全部显示（清除了 {n} 项隐藏）");
                    }
                    Pending::HideAll => {
                        self.hidden = ITEMS.iter().map(|i| i.id.to_string()).collect();
                        self.save_settings();
                        self.status = format!("已隐藏全部 {} 项", ITEMS.len());
                    }
                }
                self.pending = None;
            }
            Some(false) => self.pending = None,
            None => {}
        }
    }

    fn make_list(&self, scene: Option<Scene>) -> Vec<&'static Item> {
        let q = self.search.trim().to_lowercase();
        ITEMS
            .iter()
            .filter(|it| match scene {
                Some(s) => it.scenes.contains(&s),
                None => true,
            })
            .filter(|it| self.show_seps || it.kind != Kind::Sep)
            .filter(|it| !self.only_hidden || self.hidden.contains(it.id))
            .filter(|it| {
                q.is_empty()
                    || it.label.to_lowercase().contains(&q)
                    || it.id.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn row(&mut self, ui: &mut egui::Ui, it: &'static Item) {
        let t = self.theme();
        let visible = !self.hidden.contains(it.id);
        let is_sep = it.kind == Kind::Sep;
        let h = if is_sep { 18.0 } else { 38.0 };
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), h),
            egui::Sense::click(),
        );
        let hovered = resp.hovered();
        let p = ui.painter().with_clip_rect(ui.clip_rect());

        if is_sep {
            let y = rect.center().y;
            p.hline(
                rect.x_range().shrink(6.0),
                y,
                egui::Stroke::new(1.0_f32, t.stroke.gamma_multiply(0.8)),
            );
        } else {
            let fill = if hovered {
                t.card_hover
            } else if visible {
                t.card
            } else {
                t.card.gamma_multiply(if t.dark { 0.55 } else { 0.98 })
            };
            let stroke = if hovered {
                egui::Stroke::new(1.0_f32, t.accent.gamma_multiply(0.55))
            } else {
                egui::Stroke::new(1.0_f32, t.stroke.gamma_multiply(0.7))
            };
            p.rect(rect.shrink2(egui::vec2(0.0, 2.0)), 9.0, fill, stroke);

            let center = egui::pos2(rect.left() + 21.0, rect.center().y);
            let br = egui::Rect::from_center_size(center, egui::vec2(16.0, 16.0));
            if visible {
                p.rect(
                    br,
                    4.5,
                    t.accent,
                    egui::Stroke::new(1.0_f32, t.accent),
                );
                let s = egui::Stroke::new(2.0_f32, text_on(t.accent));
                p.line_segment(
                    [egui::pos2(br.left() + 4.0, br.center().y), egui::pos2(br.center().x - 0.5, br.bottom() - 4.5)],
                    s,
                );
                p.line_segment(
                    [egui::pos2(br.center().x - 0.5, br.bottom() - 4.5), egui::pos2(br.right() - 4.0, br.top() + 4.5)],
                    s,
                );
            } else {
                p.rect(
                    br,
                    4.5,
                    Color32::TRANSPARENT,
                    egui::Stroke::new(1.4_f32, t.weak.gamma_multiply(0.75)),
                );
            }

            let text_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 42.0, rect.top()),
                egui::pos2(rect.right() - 12.0, rect.bottom()),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );

            let mut text = RichText::new(it.label).size(13.5);
            if it.kind == Kind::Menu {
                text = text.strong();
            }
            text = text.color(if visible { t.text } else { t.weak });
            if !visible {
                text = text.strikethrough();
            }
            child
                .add(egui::Label::new(text).truncate())
                .on_hover_text(hover_text(it));

            let show_ids = self.show_ids;
            let scenes_txt = if self.scene.is_none() {
                let v: Vec<&str> = it.scenes.iter().map(|s| s.label()).collect();
                v.join(" / ")
            } else {
                String::new()
            };
            child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if show_ids {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("#{}", it.id))
                            .monospace()
                            .size(11.0)
                            .color(t.weak.gamma_multiply(0.85)),
                    );
                }
                if !scenes_txt.is_empty() {
                    ui.add_space(4.0);
                    pill(ui, &scenes_txt, t.weak, t.card_hover);
                }
            });
        }

        // 点整行切换：把「切换后的状态」传给 toggle。
        // 之前这里传的是当前状态，导致 toggle 里 remove/insert 都落在同一侧，
        // 表现就是勾选框点了没反应。
        if resp.clicked() && !is_sep {
            let currently_hidden = self.hidden.contains(it.id);
            self.toggle(it.id, currently_hidden);
        }
    }
}

// ---------------------------------------------------------------- 命令行自检

fn dump_table() {
    eprintln!("# {DATA_NOTE}");
    println!("scene\tkind\tid\tlabel");
    for it in ITEMS {
        let kind = match it.kind {
            Kind::Item => "item",
            Kind::Menu => "menu",
            Kind::Sep => "sep",
        };
        for s in it.scenes {
            println!("{}\t{}\t{}\t{}", s.label(), kind, it.id, it.label);
        }
    }
}

fn selftest() {
    let mut hidden = BTreeSet::new();
    hidden.insert("context-previewlink".to_string());
    hidden.insert("context-media-play".to_string());
    hidden.insert("context-inspect".to_string());
    hidden.insert("not-exist-id".to_string());
    let css = build_css(&hidden);
    println!("{css}");
    let rules = css.matches("display: none").count();
    println!("--- selftest: items={}, rules={} ---", ITEMS.len(), rules);
    assert!(css.contains(BEGIN) && css.contains(END));
    assert!(rules == 4, "expected 4 rules, got {rules}");
    assert!(css.contains("#context-media-play"));
    println!("selftest OK");
}

fn save_bmp(path: &Path, img: &egui::ColorImage) -> std::io::Result<()> {
    let (w, h) = (img.size[0] as u32, img.size[1] as u32);
    let row = (w * 3 + 3) & !3;
    let data_len = row * h;
    let mut out: Vec<u8> = Vec::with_capacity((54 + data_len) as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + data_len).to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    let pad = vec![0u8; (row - w * 3) as usize];
    for y in (0..h).rev() {
        for x in 0..w {
            let c = img.pixels[(y * w + x) as usize];
            out.extend_from_slice(&[c.b(), c.g(), c.r()]);
        }
        out.extend_from_slice(&pad);
    }
    fs::write(path, out)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--selftest") {
        selftest();
        return;
    }
    if args.iter().any(|a| a == "--dump") {
        dump_table();
        return;
    }

    let arg_value = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let theme = arg_value("--theme").and_then(|s| ThemeId::from_key(&s));
    let shot = arg_value("--shot").map(PathBuf::from);
    let pending = match arg_value("--pending").as_deref() {
        Some("hide") => Some(Pending::HideAll),
        Some("show") => Some(Pending::ShowAll),
        _ => None,
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("Firefox 右键菜单编辑器"),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Firefox 右键菜单编辑器",
        native_options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, theme, shot, pending)))),
    );
}
