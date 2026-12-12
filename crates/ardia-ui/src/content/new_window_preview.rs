use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ardia_state::model::EffectiveLayout;
use ardia_state::omnibox::url::{display_host, host_of};
use ardia_state::windows::{BrowserWindow, WindowKind};
use ardia_state::{TabId, WindowId};
use gpui::prelude::*;
use gpui::{
    App, Div, FontWeight, Hsla, ObjectFit, RenderImage, SharedString, Window, anchored, deferred,
    div, img, linear_color_stop, linear_gradient,
};

use crate::host::UiHost;
use crate::look::Palette;
use crate::primitives::controls::{BadgeTone, badge, shadow};
use crate::primitives::favicon::{Favicon, render_favicon};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::sidebar::{drag, strip_drag};
use crate::window::caption_buttons::{Control, light_art};
use crate::window::chrome::{Chrome, TabDrag};

pub const WIDTH: f32 = 264.0;
pub const HEIGHT: f32 = 172.0;
const RADIUS: f32 = 10.0;
const RIM: f32 = 0.5;
const SHADOW: (f32, f32, f32) = (0.4, 24.0, 8.0);
const INSET: f32 = 5.0;
const SIDEBAR: f32 = 82.0;
const STRIP: f32 = 25.0;
const CARD_RADIUS: f32 = 6.0;
const TOOLBAR: f32 = 18.0;
const LIGHT: f32 = 6.0;
const LIGHT_GAP: f32 = 4.0;
const TAB_HEIGHT: f32 = 19.0;
const TAB_RADIUS: f32 = 5.0;
const TEXT: f32 = 9.0;
const NAV: f32 = 7.0;
const PLACEHOLDER: f32 = 28.0;
const GLASSES: f32 = 64.0;

crate::window::forget::window_state! {
    static OVER_PAGE: HashMap<String, TabId>;
    static SHOWN: HashSet<String>;
    static PICTURED: HashMap<String, TabId>;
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
    SHOWN.with_borrow(|shown| shown.contains(window))
}

fn note_shown(window: &str, showing: bool) {
    SHOWN.with_borrow_mut(|shown| {
        if showing {
            shown.insert(window.to_owned());
        } else {
            shown.remove(window);
        }
    });
}

fn lifted_now(window: &str, tab: Option<&TabId>) -> bool {
    PICTURED.with_borrow_mut(|pictured| {
        if pictured.get(window) == tab {
            return false;
        }
        match tab {
            Some(tab) => pictured.insert(window.to_owned(), tab.clone()),
            None => pictured.remove(window),
        };
        tab.is_some()
    })
}

#[derive(IntoElement)]
pub struct NewWindowPreview {
    source: Arc<BrowserWindow>,
    order: Arc<Vec<WindowId>>,
    host: Arc<dyn UiHost>,
    frame: Frame,
}

impl NewWindowPreview {
    pub fn new(c: &Chrome, source: Arc<BrowserWindow>) -> Self {
        NewWindowPreview {
            source,
            order: c.state.focus_order.clone(),
            host: Arc::clone(c.host),
            frame: Frame::new(c),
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

    fn face(self, drag: TabDrag, count: usize) -> Face {
        let state = self.host.store().snapshot();
        let site = state
            .tab(drag.tab.as_str())
            .map(|tab| display_host(&host_of(&tab.url)))
            .unwrap_or_default();
        Face {
            title: drag.title,
            favicon: drag.favicon,
            site: site.into(),
            page: if self.source.kind == WindowKind::Incognito {
                Page::Incognito
            } else {
                Page::Regular(self.host.tab_picture(&drag.tab))
            },
            count,
            frame: self.frame,
        }
    }
}

impl RenderOnce for NewWindowPreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.source.id.as_str();
        let drag = cx.active_drag_value::<TabDrag>().cloned();
        let lifted = drag
            .as_ref()
            .map(|drag| &drag.tab)
            .filter(|tab| self.source.tab_ids.contains(tab));
        if lifted_now(key, lifted)
            && let Some(tab) = lifted
        {
            self.host.remember_tab_picture(tab);
        }
        let opening = drag.and_then(|drag| Some((self.tabs(&drag)?.len(), drag)));
        note_shown(key, opening.is_some());
        let Some((count, drag)) = opening else {
            return div().into_any_element();
        };
        let face = self.face(drag, count).render();
        deferred(
            anchored().position(window.mouse_position()).child(
                div().relative().size_0().child(
                    face.absolute()
                        .left(px(-WIDTH / 2.0))
                        .top(px(-HEIGHT / 2.0)),
                ),
            ),
        )
        .with_priority(3)
        .beyond_window()
        .into_any_element()
    }
}

#[derive(Clone, Copy)]
struct Frame {
    p: Palette,
    tint: [Hsla; 2],
    card: Hsla,
    tab: Hsla,
    layout: EffectiveLayout,
    trailing: bool,
}

impl Frame {
    fn new(c: &Chrome) -> Self {
        let [top, bottom] = c.look.theme.window_tint.map(|tint| tint.opaque());
        Frame {
            p: *c.p,
            tint: [hsla(top), hsla(bottom)],
            card: hsla(c.look.treatment.content_fill.over(top)),
            tab: drag::ghost_fill(c),
            layout: c.layout.layout,
            trailing: c.layout.trailing,
        }
    }

    fn lights(&self) -> Div {
        let controls = [
            Control::CloseLight,
            Control::MinimizeLight,
            Control::ZoomLight,
        ];
        div()
            .flex_none()
            .flex()
            .gap(px(LIGHT_GAP))
            .children(controls.map(|control| {
                let art = light_art(control, self.p.dark);
                div()
                    .size(px(LIGHT))
                    .rounded_full()
                    .border(px(RIM))
                    .border_color(art.rim)
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(art.top, 0.0),
                        linear_color_stop(art.bottom, 1.0),
                    ))
            }))
    }
}

enum Page {
    Regular(Option<Arc<RenderImage>>),
    Incognito,
}

struct Face {
    title: SharedString,
    favicon: Favicon,
    site: SharedString,
    page: Page,
    count: usize,
    frame: Frame,
}

impl Face {
    fn tab(&self) -> Div {
        let p = &self.frame.p;
        div()
            .flex_none()
            .h(px(TAB_HEIGHT))
            .px(px(5.))
            .rounded(px(TAB_RADIUS))
            .bg(self.frame.tab)
            .border(px(RIM))
            .border_color(p.tab_selected_border)
            .shadow(vec![shadow(gpui::black().opacity(0.12), 1.0, 3.0)])
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(TEXT))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_selected)
            .child(render_favicon(&self.favicon, 10., p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.title.clone()),
            )
    }

    fn toolbar(&self) -> Div {
        let p = &self.frame.p;
        let nav = |mark: Icon, ink: Hsla| icon(mark, NAV, ink);
        div()
            .flex_none()
            .h(px(TOOLBAR))
            .px(px(7.))
            .border_b(px(RIM))
            .border_color(p.hairline)
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(TEXT - 1.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(nav(Icon::ChevronLeft, p.icon_disabled))
            .child(nav(Icon::ChevronRight, p.icon_disabled))
            .child(nav(Icon::Reload, p.icon))
            .child(div().flex_1().min_w_0().truncate().child(self.site.clone()))
    }

    fn page(&self) -> Div {
        let p = &self.frame.p;
        let grey = |lightness| gpui::hsla(0.0, 0.0, lightness, 1.0);
        let page = div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();
        match &self.page {
            Page::Incognito => page.bg(grey(0.04)).child(
                div()
                    .debug_selector(|| "new-window-preview-incognito".into())
                    .child(icon(Icon::Incognito, GLASSES, gpui::white())),
            ),
            Page::Regular(Some(picture)) => page.child(
                div()
                    .debug_selector(|| "new-window-preview-page".into())
                    .size_full()
                    .child(
                        img(Arc::clone(picture))
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    ),
            ),
            Page::Regular(None) => page
                .bg(if p.dark { grey(0.12) } else { grey(1.0) })
                .child(render_favicon(&self.favicon, PLACEHOLDER, p)),
        }
    }

    fn card(&self) -> Div {
        let card = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .bg(self.frame.card)
            .flex()
            .flex_col();
        if self.frame.layout == EffectiveLayout::ArcSidebar {
            card.child(self.page())
        } else {
            card.child(self.toolbar()).child(self.page())
        }
    }

    fn chrome(&self) -> Div {
        if self.frame.layout == EffectiveLayout::TopStrip {
            let strip = div()
                .flex_none()
                .h(px(STRIP - INSET))
                .pl(px(4.))
                .pb(px(1.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(self.frame.lights())
                .child(self.tab().w(px(WIDTH * 0.4)));
            return div().flex().flex_col().child(strip).child(self.card());
        }
        let sidebar = div()
            .flex_none()
            .w(px(SIDEBAR - INSET))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().pt(px(5.)).pl(px(4.)).child(self.frame.lights()))
            .child(self.tab());
        let row = div().flex().gap(px(INSET));
        if self.frame.trailing {
            row.child(self.card()).child(sidebar)
        } else {
            row.child(sidebar).child(self.card())
        }
    }

    fn render(self) -> Div {
        let p = self.frame.p;
        let [top, bottom] = self.frame.tint;
        let (alpha, blur, y) = SHADOW;
        div()
            .debug_selector(|| "new-window-preview".into())
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .rounded(px(RADIUS))
            .shadow(vec![shadow(gpui::black().opacity(alpha), y, blur)])
            .child(
                self.chrome()
                    .size_full()
                    .p(px(INSET))
                    .rounded(px(RADIUS))
                    .overflow_hidden()
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(top, 0.0),
                        linear_color_stop(bottom, 1.0),
                    ))
                    .border(px(RIM))
                    .border_color(if p.dark {
                        gpui::white().opacity(0.28)
                    } else {
                        gpui::black().opacity(0.2)
                    }),
            )
            .when(self.count > 1, |card| {
                card.child(
                    div()
                        .absolute()
                        .top(px(-7.))
                        .right(px(-7.))
                        .debug_selector(|| "new-window-preview-count".into())
                        .child(badge(self.count.to_string(), &p).tone(BadgeTone::Accent)),
                )
            })
    }
}
