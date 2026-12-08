//! Firefox 右键菜单数据（按场景归类）
//!
//! 数据来源：
//! - `browser/omni.ja` → `chrome/browser/content/browser/browser.xhtml`
//!   中 `<menupopup id="contentAreaContextMenu">` 的完整标记（顺序、分隔线、默认 hidden）
//! - 同包 `localization/zh-CN/browser/browserContext.ftl`、`textActions.ftl`
//!   等 244 个中文语言包文件解析出的 label
//! - `chrome/browser/content/browser/nsContextMenu.sys.mjs` 里
//!   `this.showItem("context-…", 条件)` 的显示条件
//!
//! 对应版本：Firefox 161.0.1（2026-11-30 构建），数据提取于 2026-12-09。

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 可点击的菜单项
    Item,
    /// 带子菜单的项
    Menu,
    /// 分隔线
    Sep,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Page,
    Link,
    Image,
    Video,
    Audio,
    Selection,
    Edit,
    Password,
    Frame,
    Pdf,
    ViewSource,
    Dev,
}

impl Scene {
    pub const ALL: [Scene; 12] = [
        Scene::Page,
        Scene::Link,
        Scene::Image,
        Scene::Video,
        Scene::Audio,
        Scene::Selection,
        Scene::Edit,
        Scene::Password,
        Scene::Frame,
        Scene::Pdf,
        Scene::ViewSource,
        Scene::Dev,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Scene::Page => "页面 / 空白处",
            Scene::Link => "链接",
            Scene::Image => "图片",
            Scene::Video => "视频",
            Scene::Audio => "音频",
            Scene::Selection => "选中文字",
            Scene::Edit => "输入框 / 可编辑区",
            Scene::Password => "密码框",
            Scene::Frame => "iframe 框架",
            Scene::Pdf => "PDF 文档",
            Scene::ViewSource => "查看源代码窗口",
            Scene::Dev => "开发者项（检查）",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Scene::Page => "在网页空白处右键：导航、另存页面、截图、查看源代码等",
            Scene::Link => "右键落在链接上：打开方式、另存链接、复制链接",
            Scene::Image => "右键落在图片（含 CSS 背景图、canvas）上",
            Scene::Video => "右键落在 <video> 或视频播放器上",
            Scene::Audio => "右键落在 <audio> 上",
            Scene::Selection => "框选了文字后右键",
            Scene::Edit => "输入框、文本域、contenteditable 区域内右键",
            Scene::Password => "密码输入框内右键",
            Scene::Frame => "右键落在 iframe 内部时出现的“此框架”子菜单",
            Scene::Pdf => "内置 PDF 阅读器里的右键（pdf.js 自己的一套菜单项）",
            Scene::ViewSource => "查看源代码窗口里右键（只有三个视图选项）",
            Scene::Dev => "与开发者工具相关，需先打开过检查器才会出现",
        }
    }
}

pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub scenes: &'static [Scene],
    pub note: &'static str,
}

macro_rules! item {
    ($id:expr, $label:expr, $kind:expr, [$($s:expr),*], $note:expr) => {
        Item {
            id: $id,
            label: $label,
            kind: $kind,
            scenes: &[$($s),*],
            note: $note,
        }
    };
}

use Kind::{Item as I, Menu as M, Sep as S};
use Scene::*;

/// 顺序严格等于 Firefox 161 contentAreaContextMenu 的 DOM 顺序，
/// 方便你在“全部菜单项”视图里对照真实菜单逐条排查。
pub const ITEMS: &[Item] = &[
    // ---------- 导航组 ----------
    item!("context-navigation", "后退 / 前进 组", M, [Page], "整组容器的 id，隐藏它等于一次去掉后退、前进、重新加载、停止、加书签"),
    item!("context-back", "后退", I, [Page], "仅当当前标签有上一页"),
    item!("context-forward", "前进", I, [Page], "仅当有下一页"),
    item!("context-reload", "重新加载", I, [Page], "与“停止”互斥：加载完成时显示重新加载"),
    item!("context-stop", "停止", I, [Page], "与“重新加载”互斥：加载中显示停止"),
    item!("context-bookmarkpage", "为页面添加书签…", I, [Page], "页面未收藏时显示“添加书签”，已收藏显示“编辑书签”"),
    item!("context-sep-navigation", "（分隔线）导航组之后", S, [Page], "隐藏导航组时这条也要一起隐藏"),
    // ---------- 查看源代码窗口 ----------
    item!("context-viewsource-goToLine", "转到行…", I, [ViewSource], "只在“查看源代码”窗口里出现"),
    item!("context-viewsource-wrapLongLines", "自动换行", I, [ViewSource], "只在查看源代码窗口"),
    item!("context-viewsource-highlightSyntax", "高亮语法", I, [ViewSource], "只在查看源代码窗口"),
    item!("context-sep-viewsource-commands", "（分隔线）源代码视图命令之后", S, [ViewSource], "只在查看源代码窗口"),
    // ---------- 拼写检查（输入框） ----------
    item!("spell-no-suggestions", "无拼写建议", I, [Edit], "拼错的单词没有候选词时出现"),
    item!("spell-add-to-dictionary", "添加到字典", I, [Edit], "拼写检查命中时出现在候选词下方"),
    item!("spell-undo-add-to-dictionary", "撤销添加到字典", I, [Edit], "刚把某个词加入字典后才会出现"),
    item!("spell-suggestions-separator", "（分隔线）拼写候选之后", S, [Edit], "拼写建议区的分隔线"),
    // ---------- 链接 ----------
    item!("context-openlinkincurrent", "打开链接", I, [Link], "仅纯文本 URL（非 <a> 标签）时用它在当前标签打开"),
    item!("context-openlinkincontainertab", "新建容器标签页打开链接", I, [Link], "启用“容器标签页”扩展后出现，文案带容器名"),
    item!("context-openlinkintab", "新建标签页打开链接", I, [Link], "常规链接都会有"),
    item!("context-openlinkinsplitview", "分屏打开链接", I, [Link], "浏览器支持分屏视图时出现（161 起默认可用）"),
    item!("context-openlinkinusercontext-menu", "新建身份标签页打开链接", I, [Link], "启用容器身份时是带子菜单的项"),
    item!("context-openlink", "新建窗口打开链接", I, [Link], "隐私窗口里会被隐藏"),
    item!("context-openlinkprivate", "新建隐私窗口打开链接", I, [Link], "隐私窗口里不显示"),
    item!("context-openlinksmartwindow", "新建智能窗口打开链接", I, [Link], "智能窗口（AI Window）功能开启时才出现"),
    item!("context-previewlink", "预览链接", I, [Link], "链接预览功能开启时出现"),
    item!("context-sep-open", "（分隔线）打开方式之后", S, [Link], ""),
    item!("context-bookmarklink", "为链接添加书签…", I, [Link], ""),
    item!("context-savelink", "从链接另存文件为…", I, [Link], ""),
    item!("context-copyemail", "复制邮件地址", I, [Link], "仅 mailto: 链接"),
    item!("context-copyphone", "复制电话号码", I, [Link], "仅 tel: 链接"),
    item!("context-copylink", "复制链接", I, [Link], ""),
    item!("context-stripOnShareLink", "复制无跟踪参数链接", I, [Link], "链接带 utm_ 等跟踪参数时才出现（默认隐藏）"),
    item!("context-sep-copylink", "（分隔线）复制链接之后", S, [Link], ""),
    item!("context-sendlinktodevice", "发送链接到设备", I, [Link], "登录 Firefox 账号并开启同步后出现"),
    item!("context-sep-sendlinktodevice", "（分隔线）发送链接之后", S, [Link], "随“发送链接到设备”一起显示，隐藏时通常要一起隐藏"),
    // ---------- 媒体播放控制 ----------
    item!("context-media-play", "播放", I, [Video, Audio], "媒体处于暂停状态时出现"),
    item!("context-media-pause", "暂停", I, [Video, Audio], "媒体播放中时出现，与“播放”互斥"),
    item!("context-media-mute", "静音", I, [Video, Audio], "当前未静音时出现"),
    item!("context-media-unmute", "恢复声音", I, [Video, Audio], "当前已静音时出现，与“静音”互斥"),
    item!("context-media-playbackrate", "速度", M, [Video, Audio], "子菜单：0.5× / 1.0× / 1.25× / 1.5× / 2×"),
    item!("context-media-playbackrate-050x", "0.5×", I, [Video, Audio], "速度子菜单项"),
    item!("context-media-playbackrate-100x", "1.0×", I, [Video, Audio], "速度子菜单项，默认选中"),
    item!("context-media-playbackrate-125x", "1.25×", I, [Video, Audio], "速度子菜单项"),
    item!("context-media-playbackrate-150x", "1.5×", I, [Video, Audio], "速度子菜单项"),
    item!("context-media-playbackrate-200x", "2×", I, [Video, Audio], "速度子菜单项"),
    item!("context-media-loop", "循环", I, [Video, Audio], "勾选型菜单项"),
    item!("context-leave-dom-fullscreen", "退出全屏", I, [Video], "网页元素全屏时才出现"),
    item!("context-video-fullscreen", "全屏", I, [Video], "非全屏时出现"),
    item!("context-media-hidecontrols", "隐藏控制界面", I, [Video], "原生控件显示时出现"),
    item!("context-media-showcontrols", "显示控制界面", I, [Video], "原生控件隐藏时出现，与上一条互斥"),
    item!("context-media-sep-video-commands", "（分隔线）媒体控制之后", S, [Video], ""),
    item!("context-viewvideo", "新建标签页打开视频", I, [Video], ""),
    item!("context-video-pictureinpicture", "画中画观看", I, [Video], "画中画不可用时自动隐藏"),
    item!("context-media-sep-commands", "（分隔线）媒体项之后", S, [Video, Audio], ""),
    // ---------- 图片 ----------
    item!("context-reloadimage", "重新加载图像", I, [Image], ""),
    item!("context-viewimage", "新建标签页打开图像", I, [Image], ""),
    item!("context-saveimage", "另存图像为…", I, [Image], ""),
    item!("context-video-saveimage", "视频截图…", I, [Video], "视频元素专用"),
    item!("context-savevideo", "另存视频为…", I, [Video], ""),
    item!("context-saveaudio", "另存音频为…", I, [Audio], ""),
    item!("context-copyimage-contents", "复制图像", I, [Image], "把图片本身放进剪贴板；canvas 也会出现"),
    item!("context-copyimage", "复制图像链接", I, [Image], ""),
    item!("context-copyvideourl", "复制视频链接", I, [Video], ""),
    item!("context-copyaudiourl", "复制音频链接", I, [Audio], ""),
    item!("context-sendimage", "用邮件发送图像…", I, [Image], "取决于系统邮件客户端配置"),
    item!("context-sendvideo", "用邮件发送视频…", I, [Video], "取决于系统邮件客户端配置"),
    item!("context-sendaudio", "用邮件发送音频…", I, [Audio], "取决于系统邮件客户端配置"),
    item!("context-imagetext", "复制图像内文字", I, [Image], "OCR 可用时出现"),
    item!("context-viewimageinfo", "查看图像信息", I, [Image], "图片尺寸较小时才出现（默认隐藏）"),
    item!("context-viewimagedesc", "查看描述", I, [Image], "图片带 alt / 长描述时出现"),
    item!("context-visual-search", "用 Google 镜头搜索图片", I, [Image], "视觉搜索功能开启时出现（默认隐藏）"),
    item!("context-sep-setbackground", "（分隔线）设为背景之前", S, [Image], ""),
    item!("context-setDesktopBackground", "将图像设为桌面背景…", I, [Image], "仅 Windows 桌面版出现"),
    item!("context-sep-sharing", "（分隔线）共享组之前", S, [Image, Page], ""),
    item!("context-savepage", "另存页面为…", I, [Page], ""),
    // ---------- 密码框 ----------
    item!("fill-login", "填写登录信息", I, [Password], "主密码解锁且记住了该站点账号时出现"),
    item!("fill-login-generated-password", "建议高强度密码…", I, [Password], "注册/改密场景才出现"),
    item!("use-relay-mask", "使用 Relay 马甲邮箱", I, [Password], "安装并登录 Firefox Relay 后出现"),
    item!("manage-saved-logins", "管理密码", I, [Password], "有已保存账号时出现"),
    item!("passwordmgr-items-separator", "（分隔线）密码项之后", S, [Password], ""),
    // ---------- 文本编辑 ----------
    item!("context-undo", "撤销", I, [Edit], "输入框内有可撤销操作时"),
    item!("context-redo", "重做", I, [Edit], ""),
    item!("context-sep-redo", "（分隔线）撤销/重做之后", S, [Edit], ""),
    item!("context-cut", "剪切", I, [Edit], ""),
    item!("context-copy", "复制", I, [Edit, Selection], "选中文字或可编辑区域里都会出现"),
    item!("context-paste", "粘贴", I, [Edit], ""),
    item!("context-paste-no-formatting", "粘贴为无格式文本", I, [Edit], "designMode/富文本编辑器里才出现"),
    item!("context-delete", "删除", I, [Edit], ""),
    item!("context-selectall", "全选", I, [Edit, Selection], ""),
    item!("context-pdfjs-comment-selection", "为选中部分添加批注", I, [Pdf], "PDF 阅读器且选中文字"),
    item!("context-pdfjs-highlight-selection", "高亮选中部分", I, [Pdf], "PDF 阅读器且选中文字"),
    item!("context-reveal-password", "显示密码", I, [Password], "密码框且已输入内容（勾选型）"),
    item!("context-print-selection", "打印选中内容…", I, [Selection], "选中文字（含输入框内选中）"),
    item!("context-sep-selectall", "（分隔线）全选之后", S, [Selection, Edit], ""),
    // ---------- 选中文字 -> 高亮片段 ----------
    item!("context-copy-link-to-highlight", "复制指向选中部分的链接", I, [Selection], "仅当选中的文字来自页面高亮片段功能"),
    item!("context-copy-clean-link-to-highlight", "复制指向选中部分的无跟踪参数链接", I, [Selection], "同上，去掉跟踪参数"),
    item!("context-remove-highlight", "移除高亮", I, [Selection], "选中的是高亮片段时出现"),
    item!("context-sep-highlights", "（分隔线）高亮项之后", S, [Selection], "高亮组整体隐藏时这条要一起隐藏"),
    // ---------- PDF ----------
    item!("context-pdfjs-undo", "撤销（PDF）", I, [Pdf], "PDF 批注编辑态"),
    item!("context-pdfjs-redo", "重做（PDF）", I, [Pdf], ""),
    item!("context-sep-pdfjs-redo", "（分隔线）PDF 撤销/重做之后", S, [Pdf], ""),
    item!("context-pdfjs-cut", "剪切（PDF）", I, [Pdf], ""),
    item!("context-pdfjs-copy", "复制（PDF）", I, [Pdf], ""),
    item!("context-pdfjs-paste", "粘贴（PDF）", I, [Pdf], ""),
    item!("context-pdfjs-delete", "删除（PDF）", I, [Pdf], ""),
    item!("context-pdfjs-select-all", "全选（PDF）", I, [Pdf], ""),
    item!("context-sep-pdfjs-select-all", "（分隔线）PDF 全选之后", S, [Pdf], ""),
    item!("context-pdfjs-copy-page", "复制页面", I, [Pdf], "页面级操作"),
    item!("context-pdfjs-cut-page", "剪切页面", I, [Pdf], "页面级操作"),
    item!("context-pdfjs-delete-page", "删除页面", I, [Pdf], "页面级操作"),
    item!("context-pdfjs-save-page", "另存选中内容为…", I, [Pdf], ""),
    item!("context-sep-pdfjs-save-page", "（分隔线）PDF 页面操作之后", S, [Pdf], ""),
    // ---------- 页面级工具 ----------
    item!("context-take-screenshot", "截图", I, [Page], "内置截图工具"),
    item!("context-use-mini-window", "选择区域移至迷你窗口", I, [Page], "迷你窗口功能开启时"),
    item!("context-sep-screenshots", "（分隔线）截图项之后", S, [Page], ""),
    item!("context-add-engine", "添加搜索引擎…", I, [Selection, Page], "页面上有可识别的搜索框且选中其文字时"),
    item!("context-searchselect", "用 XX 搜索“…”", I, [Selection], "文案由默认搜索引擎动态生成，所以只能按 id 隐藏"),
    item!("context-searchselect-private", "在隐私窗口搜索“…”", I, [Selection], "隐私窗口相关设置开启时出现"),
    item!("context-translate-selection", "翻译选中内容", I, [Selection], "翻译功能可用且语言可识别"),
    item!("context-turn-on-highlight-menu", "打开操作菜单", I, [Selection], "默认隐藏；用于开启选中文字浮动工具栏"),
    item!("context-ask-chat", "询问 AI（如 Gemini）", M, [Selection], "文案随所配 AI 服务变化，子菜单里是具体助手"),
    item!("context-create-aitab", "用 AI 新建标签页", I, [Selection], "AI 标签页功能开启时出现"),
    // ---------- iframe 框架 ----------
    item!("frame-sep", "（分隔线）框架菜单之前", S, [Frame], ""),
    item!("frame", "此框架", M, [Frame], "“此框架”子菜单容器"),
    item!("context-showonlythisframe", "仅显示此框架", I, [Frame], "srcdoc 框架里不显示"),
    item!("context-openframeintab", "新建标签页打开框架", I, [Frame], ""),
    item!("context-openframe", "新建窗口打开框架", I, [Frame], ""),
    item!("open-frame-sep", "（分隔线）打开框架之后", S, [Frame], ""),
    item!("context-reloadframe", "重新加载框架", I, [Frame], ""),
    item!("context-bookmarkframe", "为框架添加书签…", I, [Frame], ""),
    item!("context-saveframe", "另存框架为…", I, [Frame], ""),
    item!("context-printframe", "打印框架…", I, [Frame], "打印功能可用时"),
    item!("print-frame-sep", "（分隔线）打印框架之后", S, [Frame], ""),
    item!("context-viewframesource", "查看框架源代码", I, [Frame], ""),
    item!("context-viewframeinfo", "查看框架信息", I, [Frame], ""),
    // ---------- 拼写检查主菜单 ----------
    item!("spell-separator", "（分隔线）拼写检查区之前", S, [Edit], ""),
    item!("spell-check-enabled", "拼写检查", I, [Edit], "勾选型，开关该输入框的拼写检查"),
    item!("spell-add-dictionaries-main", "添加字典…", I, [Edit], ""),
    item!("spell-dictionaries", "语言", M, [Edit], "子菜单：可选拼写检查语言"),
    item!("spell-language-separator", "（分隔线）语言之后", S, [Edit], ""),
    item!("spell-add-dictionaries", "添加字典…（输入框底部）", I, [Edit], "未安装字典时出现在底部"),
    // ---------- 双向文字 ----------
    item!("context-sep-bidi", "（分隔线）双向文字之前", S, [Page], "只有 RTL 相关条件满足时才显示"),
    item!("context-bidi-text-direction-toggle", "切换文字方向", I, [Page], "默认隐藏，可编辑区域且允许切换时出现"),
    item!("context-bidi-page-direction-toggle", "切换页面方向", I, [Page], "默认隐藏，页面可切换方向时出现"),
    // ---------- 开发者 ----------
    item!("inspect-separator", "（分隔线）开发者项之前", S, [Dev], "默认隐藏"),
    item!("context-viewpartialsource-selection", "查看选中部分源代码", I, [Selection], "选中文字后出现"),
    item!("context-viewsource", "查看页面源代码", I, [Page], ""),
    item!("context-inspect-a11y", "检查无障碍属性", I, [Dev], "默认隐藏，需开启无障碍检查"),
    item!("context-inspect", "检查", I, [Dev], "默认隐藏，本次会话打开过开发者工具后才显示"),
    item!("context-sep-sendpagetodevice", "（分隔线）发送页面之前", S, [Page], "随“发送页面到设备”一起"),
    item!("context-sendpagetodevice", "发送页面到设备", I, [Page], "登录同步后出现"),
    item!("context-media-eme-separator", "（分隔线）DRM 之前", S, [Video, Audio], "默认隐藏"),
    item!("context-media-eme-learnmore", "详细了解数字版权管理（DRM）…", I, [Video, Audio], "DRM 加密媒体才出现"),
    // ---------- 画中画开关 ----------
    item!("context_HidePictureInPictureToggle", "隐藏画中画开关", I, [Video], "鼠标悬停视频时的小开关菜单项"),
    item!("context_MovePictureInPictureToggle", "移动画中画开关", I, [Video], "同上，调整开关位置"),
];

pub const DATA_NOTE: &str = "提取自 Firefox 161.0.1 的 browser.xhtml / zh-CN 语言包 / nsContextMenu.sys.mjs";
