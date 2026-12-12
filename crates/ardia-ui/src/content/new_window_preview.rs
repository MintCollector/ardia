use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ardia_state::windows::{BrowserWindow, WindowKind};
use ardia_state::{TabId, WindowId};
use gpui::prelude::*;
use gpui::{App, FontWeight, Hsla, SharedString, Window, anchored, deferred, div, point};

use crate::look::Palette;
use crate::primitives::controls::{BadgeTone, badge, shadow};
use crate::primitives::favicon::{Favicon, render_favicon};
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::sidebar::{drag, motion_clock, strip_drag};
use crate::window::chrome::{Chrome, TabDrag};

pub const WIDTH: f32 = 220.0;
pub const HEIGHT: f32 = 144.0;
pub const BAR: f32 = 28.0;
const RADIUS: f32 = 9.0;
const RIM: f32 = 0.5;
const SHADOW: (f32, f32, f32) = (0.35, 18.0, 6.0);
const GRAB: (f32, f32) = (14.0, 14.0);
const LIGHT: f32 = 7.0;
const GLASSES: f32 = 56.0;
const APPEAR: Duration = Duration::from_millis(90);
const APPEAR_FROM: f32 = 0.82;

crate::window::forget::window_state! {
    static OVER_PAGE: HashMap<String, TabId>;
    static SHOWN: HashMap<String, Instant>;
}

pub fn can_open(source: &BrowserWindow, tabs: &[TabId]) -> bool {
    matches!(source.kind, WindowKind::Main | WindowKind::Incognito)
        && !tabs.is_empty()
        && !source.tab_ids.iter().all(|tab| tabs.contains(tab))
}

pub fn note_page(window: &str, opens: Option<&TabId>) -> bool {
    OVER_PAGE.with_borrow_mut(|over| {
        if over.get(window) == opens {
            return false;
        }
        match opens {
            Some(tab) => over.insert(window.to_owned(), tab.clone()),
            None => over.remove(window),
        };
        true
    })
}

pub fn shown(window: &str) -> bool {
    SHOWN.with_borrow(|shown| shown.contains_key(window))
}

fn note_shown(window: &str, showing: bool, now: Instant) -> Option<Instant> {
    SHOWN.with_borrow_mut(|shown| {
        if !showing {
            shown.remove(window);
            return None;
        }
        Some(*shown.entry(window.to_owned()).or_insert(now))
    })
}

fn appeared(since: Instant, now: Instant, still: bool) -> f32 {
    if still {
        return 1.0;
    }
    let t = now.saturating_duration_since(since).as_secs_f32() / APPEAR.as_secs_f32();
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[derive(IntoElement)]
pub struct NewWindowPreview {
    source: Arc<BrowserWindow>,
    order: Arc<Vec<WindowId>>,
}

impl NewWindowPreview {
    pub fn new(c: &Chrome, source: Arc<BrowserWindow>) -> Self {
        NewWindowPreview {
            source,
            order: c.state.focus_order.clone(),
        }
    }

    fn tabs(&self, drag: &TabDrag) -> Option<Vec<TabId>> {
        let window = &self.source.id;
        let over_page = OVER_PAGE
            .with_borrow(|over| over.get(window.as_str()).cloned())
            .filter(|tab| tab == drag.dragged());
        let tabs = match over_page {
            Some(tab) => vec![tab],
            None => drag::carried_out(window, &strip_drag::outside(window, &self.order)?),
        };
        can_open(&self.source, &tabs).then_some(tabs)
    }
}

impl RenderOnce for NewWindowPreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = motion_clock::now();
        let opening = cx
            .active_drag_value::<TabDrag>()
            .and_then(|drag| Some((self.tabs(drag)?.len(), drag.clone())));
        let since = note_shown(self.source.id.as_str(), opening.is_some(), now);
        let Some(((count, drag), since)) = opening.zip(since) else {
            return div().into_any_element();
        };
        let progress = appeared(since, now, motion_clock::still());
        if progress < 1.0 {
            window.request_animation_frame();
        }
        let face = Face {
            title: drag.title,
            favicon: drag.favicon,
            private: self.source.kind == WindowKind::Incognito,
            count,
            p: drag.p,
        };
        deferred(
            anchored()
                .position(window.mouse_position())
                .offset(point(px(-GRAB.0), px(-GRAB.1)))
                .snap_to_window()
                .child(face.render(progress)),
        )
        .with_priority(3)
        .beyond_window()
        .into_any_element()
    }
}

pub struct Face {
    pub title: SharedString,
    pub favicon: Favicon,
    pub private: bool,
    pub count: usize,
    pub p: Palette,
}

struct Colours {
    bar: Hsla,
    page: Hsla,
    ink: Hsla,
    rim: Hsla,
}

impl Colours {
    fn of(private: bool, dark: bool) -> Self {
        let grey = |lightness| gpui::hsla(0.0, 0.0, lightness, 1.0);
        match (private, dark) {
            (true, _) => Colours {
                bar: grey(0.13),
                page: grey(0.04),
                ink: gpui::white(),
                rim: gpui::white().opacity(0.28),
            },
            (false, true) => Colours {
                bar: grey(0.2),
                page: grey(0.12),
                ink: gpui::white(),
                rim: gpui::white().opacity(0.28),
            },
            (false, false) => Colours {
                bar: grey(0.93),
                page: gpui::white(),
                ink: gpui::black(),
                rim: gpui::black().opacity(0.22),
            },
        }
    }
}

impl Face {
    pub fn render(self, progress: f32) -> gpui::Div {
        let colours = Colours::of(self.private, self.p.dark);
        let scale = APPEAR_FROM + (1.0 - APPEAR_FROM) * progress;
        let (alpha, blur, y) = SHADOW;
        let lights = div()
            .flex_none()
            .flex()
            .gap(px(4.))
            .children((0..3).map(|_| {
                div()
                    .size(px(LIGHT))
                    .rounded_full()
                    .bg(colours.ink.opacity(0.24))
            }));
        let bar = div()
            .flex_none()
            .h(px(BAR))
            .px(px(9.))
            .bg(colours.bar)
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(crate::primitives::tokens::type_size::small()))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colours.ink.opacity(0.9))
            .child(lights)
            .child(render_favicon(&self.favicon, 14., &self.p))
            .child(div().flex_1().min_w_0().truncate().child(self.title));
        let page = div()
            .flex_1()
            .bg(colours.page)
            .flex()
            .items_center()
            .justify_center()
            .when(self.private, |page| {
                page.child(
                    div()
                        .debug_selector(|| "new-window-preview-incognito".into())
                        .child(icon(Icon::Incognito, GLASSES, colours.ink)),
                )
            });
        div()
            .debug_selector(|| "new-window-preview".into())
            .relative()
            .w(px(WIDTH * scale))
            .h(px(HEIGHT * scale))
            .opacity(progress)
            .rounded(px(RADIUS))
            .shadow(vec![shadow(gpui::black().opacity(alpha), y, blur)])
            .child(
                div()
                    .size_full()
                    .rounded(px(RADIUS))
                    .overflow_hidden()
                    .border(px(RIM))
                    .border_color(colours.rim)
                    .bg(colours.page)
                    .flex()
                    .flex_col()
                    .child(bar)
                    .child(page),
            )
            .when(self.count > 1, |card| {
                card.child(
                    div()
                        .absolute()
                        .top(px(-7.))
                        .right(px(-7.))
                        .debug_selector(|| "new-window-preview-count".into())
                        .child(badge(self.count.to_string(), &self.p).tone(BadgeTone::Accent)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_grows_in_at_once_or_over_ninety_ms() {
        let now = Instant::now();
        assert_eq!(appeared(now, now, false), 0.0);
        assert_eq!(appeared(now, now, true), 1.0);
        assert_eq!(appeared(now, now + APPEAR, false), 1.0);
        let mid = appeared(now, now + APPEAR / 2, false);
        assert!(mid > 0.5 && mid < 1.0, "{mid}");
    }
}
