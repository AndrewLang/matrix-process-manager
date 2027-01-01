use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

// Bootstrap Icons (MIT) used by the original Prism interface; see assets/bi/LICENSE.
const ICONS: &[(&str, &[u8])] = &[
    ("img/app-icon.png", include_bytes!("../../assets/img/app-icon.png")),
    ("img/logo.png", include_bytes!("../../assets/img/logo.png")),
    ("bi/activity.svg", include_bytes!("../../assets/bi/activity.svg")),
    ("bi/app-indicator.svg", include_bytes!("../../assets/bi/app-indicator.svg")),
    ("bi/apple.svg", include_bytes!("../../assets/bi/apple.svg")),
    ("bi/arrow-clockwise.svg", include_bytes!("../../assets/bi/arrow-clockwise.svg")),
    ("bi/arrow-down.svg", include_bytes!("../../assets/bi/arrow-down.svg")),
    ("bi/arrow-repeat.svg", include_bytes!("../../assets/bi/arrow-repeat.svg")),
    ("bi/arrow-up.svg", include_bytes!("../../assets/bi/arrow-up.svg")),
    ("bi/arrows-collapse.svg", include_bytes!("../../assets/bi/arrows-collapse.svg")),
    ("bi/arrows-expand.svg", include_bytes!("../../assets/bi/arrows-expand.svg")),
    ("bi/box-arrow-up-right.svg", include_bytes!("../../assets/bi/box-arrow-up-right.svg")),
    ("bi/box-seam.svg", include_bytes!("../../assets/bi/box-seam.svg")),
    ("bi/braces.svg", include_bytes!("../../assets/bi/braces.svg")),
    ("bi/browser-chrome.svg", include_bytes!("../../assets/bi/browser-chrome.svg")),
    ("bi/chat-dots.svg", include_bytes!("../../assets/bi/chat-dots.svg")),
    ("bi/check-circle-fill.svg", include_bytes!("../../assets/bi/check-circle-fill.svg")),
    ("bi/check.svg", include_bytes!("../../assets/bi/check.svg")),
    ("bi/check2.svg", include_bytes!("../../assets/bi/check2.svg")),
    ("bi/chevron-down.svg", include_bytes!("../../assets/bi/chevron-down.svg")),
    ("bi/chevron-expand.svg", include_bytes!("../../assets/bi/chevron-expand.svg")),
    ("bi/chevron-left.svg", include_bytes!("../../assets/bi/chevron-left.svg")),
    ("bi/chevron-right.svg", include_bytes!("../../assets/bi/chevron-right.svg")),
    ("bi/chevron-up.svg", include_bytes!("../../assets/bi/chevron-up.svg")),
    ("bi/circle-fill.svg", include_bytes!("../../assets/bi/circle-fill.svg")),
    ("bi/circle.svg", include_bytes!("../../assets/bi/circle.svg")),
    ("bi/clipboard-data.svg", include_bytes!("../../assets/bi/clipboard-data.svg")),
    ("bi/clipboard.svg", include_bytes!("../../assets/bi/clipboard.svg")),
    ("bi/cloud-arrow-down.svg", include_bytes!("../../assets/bi/cloud-arrow-down.svg")),
    ("bi/cloud.svg", include_bytes!("../../assets/bi/cloud.svg")),
    ("bi/code-square.svg", include_bytes!("../../assets/bi/code-square.svg")),
    ("bi/copy.svg", include_bytes!("../../assets/bi/copy.svg")),
    ("bi/cpu.svg", include_bytes!("../../assets/bi/cpu.svg")),
    ("bi/dash.svg", include_bytes!("../../assets/bi/dash.svg")),
    ("bi/database.svg", include_bytes!("../../assets/bi/database.svg")),
    ("bi/device-hdd.svg", include_bytes!("../../assets/bi/device-hdd.svg")),
    ("bi/device-ssd.svg", include_bytes!("../../assets/bi/device-ssd.svg")),
    ("bi/download.svg", include_bytes!("../../assets/bi/download.svg")),
    ("bi/eraser.svg", include_bytes!("../../assets/bi/eraser.svg")),
    ("bi/ethernet.svg", include_bytes!("../../assets/bi/ethernet.svg")),
    ("bi/exclamation-circle.svg", include_bytes!("../../assets/bi/exclamation-circle.svg")),
    ("bi/exclamation-triangle.svg", include_bytes!("../../assets/bi/exclamation-triangle.svg")),
    ("bi/folder.svg", include_bytes!("../../assets/bi/folder.svg")),
    ("bi/folder2-open.svg", include_bytes!("../../assets/bi/folder2-open.svg")),
    ("bi/funnel.svg", include_bytes!("../../assets/bi/funnel.svg")),
    ("bi/gear.svg", include_bytes!("../../assets/bi/gear.svg")),
    ("bi/github.svg", include_bytes!("../../assets/bi/github.svg")),
    ("bi/gpu-card.svg", include_bytes!("../../assets/bi/gpu-card.svg")),
    ("bi/grip-vertical.svg", include_bytes!("../../assets/bi/grip-vertical.svg")),
    ("bi/hash.svg", include_bytes!("../../assets/bi/hash.svg")),
    ("bi/hdd-network.svg", include_bytes!("../../assets/bi/hdd-network.svg")),
    ("bi/info-circle.svg", include_bytes!("../../assets/bi/info-circle.svg")),
    ("bi/journal-text.svg", include_bytes!("../../assets/bi/journal-text.svg")),
    ("bi/key.svg", include_bytes!("../../assets/bi/key.svg")),
    ("bi/laptop.svg", include_bytes!("../../assets/bi/laptop.svg")),
    ("bi/layout-split.svg", include_bytes!("../../assets/bi/layout-split.svg")),
    ("bi/list-task.svg", include_bytes!("../../assets/bi/list-task.svg")),
    ("bi/memory.svg", include_bytes!("../../assets/bi/memory.svg")),
    ("bi/music-note-beamed.svg", include_bytes!("../../assets/bi/music-note-beamed.svg")),
    ("bi/pc-display.svg", include_bytes!("../../assets/bi/pc-display.svg")),
    ("bi/people-fill.svg", include_bytes!("../../assets/bi/people-fill.svg")),
    ("bi/play-fill.svg", include_bytes!("../../assets/bi/play-fill.svg")),
    ("bi/plus-lg.svg", include_bytes!("../../assets/bi/plus-lg.svg")),
    ("bi/puzzle.svg", include_bytes!("../../assets/bi/puzzle.svg")),
    ("bi/rocket-takeoff.svg", include_bytes!("../../assets/bi/rocket-takeoff.svg")),
    ("bi/router.svg", include_bytes!("../../assets/bi/router.svg")),
    ("bi/scissors.svg", include_bytes!("../../assets/bi/scissors.svg")),
    ("bi/search.svg", include_bytes!("../../assets/bi/search.svg")),
    ("bi/send.svg", include_bytes!("../../assets/bi/send.svg")),
    ("bi/slash-circle.svg", include_bytes!("../../assets/bi/slash-circle.svg")),
    ("bi/sliders.svg", include_bytes!("../../assets/bi/sliders.svg")),
    ("bi/sort-down.svg", include_bytes!("../../assets/bi/sort-down.svg")),
    ("bi/sort-up.svg", include_bytes!("../../assets/bi/sort-up.svg")),
    ("bi/speedometer2.svg", include_bytes!("../../assets/bi/speedometer2.svg")),
    ("bi/square.svg", include_bytes!("../../assets/bi/square.svg")),
    ("bi/stars.svg", include_bytes!("../../assets/bi/stars.svg")),
    ("bi/stop-fill.svg", include_bytes!("../../assets/bi/stop-fill.svg")),
    ("bi/terminal-plus.svg", include_bytes!("../../assets/bi/terminal-plus.svg")),
    ("bi/terminal.svg", include_bytes!("../../assets/bi/terminal.svg")),
    ("bi/text-left.svg", include_bytes!("../../assets/bi/text-left.svg")),
    ("bi/text-right.svg", include_bytes!("../../assets/bi/text-right.svg")),
    ("bi/three-dots-vertical.svg", include_bytes!("../../assets/bi/three-dots-vertical.svg")),
    ("bi/toggle-off.svg", include_bytes!("../../assets/bi/toggle-off.svg")),
    ("bi/toggle-on.svg", include_bytes!("../../assets/bi/toggle-on.svg")),
    ("bi/trash3.svg", include_bytes!("../../assets/bi/trash3.svg")),
    ("bi/window-stack.svg", include_bytes!("../../assets/bi/window-stack.svg")),
    ("bi/window.svg", include_bytes!("../../assets/bi/window.svg")),
    ("bi/windows.svg", include_bytes!("../../assets/bi/windows.svg")),
    ("bi/x-circle.svg", include_bytes!("../../assets/bi/x-circle.svg")),
    ("bi/x-lg.svg", include_bytes!("../../assets/bi/x-lg.svg")),
    ("bi/x-octagon.svg", include_bytes!("../../assets/bi/x-octagon.svg")),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = ICONS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| (*name).into())
            .collect();
        items.extend(gpui_component_assets::Assets.list(path)?);
        Ok(items)
    }
}

pub fn icon(name: &str) -> gpui::Svg {
    gpui::svg().path(SharedString::from(format!("bi/{name}.svg")))
}
