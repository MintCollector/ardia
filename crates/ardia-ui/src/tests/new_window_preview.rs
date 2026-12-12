use ardia_state::model::TabLayout;
use ardia_state::windows::WindowKind;
use ardia_state::{Action, TabId};
use gpui::AppContext as _;
use gpui::{
    Bounds, InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, point, px, size,
};

use super::support::{Browser, tab_row};
use crate::content::new_window_preview::{HEIGHT, WIDTH};

const PREVIEW: &str = "new-window-preview";
const PICTURE: &str = "new-window-preview-page";
const GLASSES: &str = "new-window-preview-incognito";
const COUNT: &str = "new-window-preview-count";
const ROW_LABEL: &str = "drag-ghost-row-face";
const CHIP_LABEL: &str = "tab-drag-ghost";

fn window_with_two_tabs(cx: &mut TestAppContext, kind: WindowKind) -> (Browser, TabId) {
    let browser = Browser::open_kind(cx, kind, |_| {});
    let kept = browser.active();
    let dragged = browser.new_tab(cx, "https://torn.test/");
    browser.act(cx, Action::ActivateTab { tab: kept });
    browser.redraw(cx);
    browser.settle_rows(cx);
    (browser, dragged)
}

fn drag_to(
    browser: &Browser,
    cx: &mut TestAppContext,
    from: Point<Pixels>,
    path: &[Point<Pixels>],
) {
    let press = MouseDownEvent {
        position: from,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    };
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.dispatch_event(press.to_platform_input(), cx);
    })
    .expect("open");
    move_to(browser, cx, from + point(px(12.), px(2.)));
    for at in path {
        move_to(browser, cx, *at);
    }
}

fn move_to(browser: &Browser, cx: &mut TestAppContext, at: Point<Pixels>) {
    cx.update_window(browser.handle.into(), |_, window, cx| {
        for position in [at - point(px(1.), px(1.)), at] {
            let moved = MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::none(),
            };
            window.dispatch_event(moved.to_platform_input(), cx);
            window.draw(cx).clear(cx);
        }
        assert!(cx.has_active_drag(), "the tab is still held");
    })
    .expect("open");
}

fn let_go(browser: &Browser, cx: &mut TestAppContext, at: Point<Pixels>) {
    let release = MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 1,
    };
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.dispatch_event(release.to_platform_input(), cx);
        window.draw(cx).clear(cx);
    })
    .expect("open");
    cx.run_until_parked();
}

fn page(browser: &Browser, cx: &mut TestAppContext) -> Bounds<Pixels> {
    browser.bounds(cx, "page").expect("the page")
}

fn outside(page: Bounds<Pixels>) -> Point<Pixels> {
    point(page.right() + px(400.), page.center().y)
}

fn let_popups_leave_the_window(browser: &Browser, cx: &mut TestAppContext) {
    cx.update_window(browser.handle.into(), |_, window, _| {
        window.simulate_popup_room(Some(Bounds::new(
            point(px(-2000.), px(-2000.)),
            size(px(6000.), px(6000.)),
        )));
    })
    .expect("open");
}

fn assert_previewed(browser: &Browser, cx: &mut TestAppContext, kind: WindowKind, label: &str) {
    let label: &'static str = Box::leak(label.to_owned().into_boxed_str());
    assert!(
        browser.bounds(cx, PREVIEW).is_some(),
        "{kind:?}: the little window shows"
    );
    assert_eq!(
        browser.bounds(cx, GLASSES).is_some(),
        kind == WindowKind::Incognito,
        "{kind:?}: only a private one wears the glasses"
    );
    assert!(
        browser.bounds(cx, label).is_none(),
        "{kind:?}: the tab's label makes way for it"
    );
}

fn use_top_tabs(browser: &Browser, cx: &mut TestAppContext) {
    browser.act(
        cx,
        Action::SetTabLayout {
            window: Some(browser.window.clone()),
            layout: TabLayout::Top,
        },
    );
    browser.redraw(cx);
}

fn chip(browser: &Browser, cx: &mut TestAppContext, tab: &TabId) -> Point<Pixels> {
    let selector: &'static str = Box::leak(format!("strip-tab:{tab}").into_boxed_str());
    browser.bounds(cx, selector).expect("the chip").center()
}

fn a_row_over_the_page_middle(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, tab) = window_with_two_tabs(cx, kind);
    let row = tab_row(&browser, cx, &tab).center();
    let middle = page(&browser, cx).center();
    drag_to(&browser, cx, row, &[middle]);
    assert_previewed(&browser, cx, kind, ROW_LABEL);
}

fn a_row_outside(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, tab) = window_with_two_tabs(cx, kind);
    let_popups_leave_the_window(&browser, cx);
    let row = tab_row(&browser, cx, &tab).center();
    let page = page(&browser, cx);
    let at = outside(page);
    drag_to(&browser, cx, row, &[at]);
    assert_previewed(&browser, cx, kind, ROW_LABEL);
    let shown = browser.bounds(cx, PREVIEW).expect("the little window");
    assert!(
        shown.contains(&at) && shown.left() > page.right(),
        "{kind:?}: it follows the pointer past the window's edge: {shown:?}"
    );
}

fn a_chip_outside(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, tab) = window_with_two_tabs(cx, kind);
    let_popups_leave_the_window(&browser, cx);
    use_top_tabs(&browser, cx);
    let from = chip(&browser, cx, &tab);
    let at = outside(page(&browser, cx));
    drag_to(&browser, cx, from, &[at]);
    assert_previewed(&browser, cx, kind, CHIP_LABEL);
}

fn a_chip_over_the_page_middle(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, tab) = window_with_two_tabs(cx, kind);
    use_top_tabs(&browser, cx);
    let from = chip(&browser, cx, &tab);
    let middle = page(&browser, cx).center();
    drag_to(&browser, cx, from, &[middle]);
    assert_previewed(&browser, cx, kind, CHIP_LABEL);
}

#[gpui::test]
fn a_regular_row_over_the_page_middle_shows_the_new_window(cx: &mut TestAppContext) {
    a_row_over_the_page_middle(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_row_over_the_page_middle_shows_a_private_window(cx: &mut TestAppContext) {
    a_row_over_the_page_middle(cx, WindowKind::Incognito);
}

#[gpui::test]
fn a_regular_row_outside_shows_the_new_window(cx: &mut TestAppContext) {
    a_row_outside(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_row_outside_shows_a_private_window(cx: &mut TestAppContext) {
    a_row_outside(cx, WindowKind::Incognito);
}

#[gpui::test]
fn a_regular_strip_chip_outside_shows_the_new_window(cx: &mut TestAppContext) {
    a_chip_outside(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_strip_chip_outside_shows_a_private_window(cx: &mut TestAppContext) {
    a_chip_outside(cx, WindowKind::Incognito);
}

#[gpui::test]
fn a_regular_strip_chip_over_the_page_middle_shows_the_new_window(cx: &mut TestAppContext) {
    a_chip_over_the_page_middle(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_strip_chip_over_the_page_middle_shows_a_private_window(cx: &mut TestAppContext) {
    a_chip_over_the_page_middle(cx, WindowKind::Incognito);
}

#[gpui::test]
fn the_preview_shows_exactly_where_letting_go_opens_a_window(cx: &mut TestAppContext) {
    for top in [false, true] {
        let stage = |cx: &mut TestAppContext| {
            let (browser, tab) = window_with_two_tabs(cx, WindowKind::Main);
            let_popups_leave_the_window(&browser, cx);
            if top {
                use_top_tabs(&browser, cx);
            }
            (browser, tab)
        };
        for spot in 0..12 {
            let (browser, tab) = stage(cx);
            let from = if top {
                chip(&browser, cx, &tab)
            } else {
                tab_row(&browser, cx, &tab).center()
            };
            let page = page(&browser, cx);
            let middle = page.center();
            let at = match spot {
                0 => middle,
                1 => point(page.left() + px(30.), middle.y),
                2 => point(page.right() - px(30.), middle.y),
                3 => point(middle.x, page.top() + px(30.)),
                4 => point(middle.x, page.bottom() - px(30.)),
                5 => outside(page),
                6 => point(middle.x, px(-300.)),
                7 => point(px(-300.), middle.y),
                8 => point(middle.x, page.bottom() + px(300.)),
                9 => from + point(px(4.), px(4.)),
                10 => from + point(px(30.), px(60.)),
                _ => point(middle.x + page.size.width * 0.1, middle.y),
            };
            drag_to(&browser, cx, from, &[middle, outside(page), at]);
            let shown = browser.bounds(cx, PREVIEW).is_some();
            let_go(&browser, cx, at);
            let opened = browser.state().windows.len() == 2;
            assert_eq!(shown, opened, "top tabs {top}, spot {spot} at {at:?}");
            assert!(
                browser.bounds(cx, PREVIEW).is_none(),
                "letting go puts it away"
            );
        }
    }
}

#[gpui::test]
fn back_over_the_tab_list_the_label_returns(cx: &mut TestAppContext) {
    let (browser, tab) = window_with_two_tabs(cx, WindowKind::Main);
    let row = tab_row(&browser, cx, &tab).center();
    let page = page(&browser, cx);
    drag_to(&browser, cx, row, &[outside(page)]);
    assert!(browser.bounds(cx, PREVIEW).is_some());
    move_to(&browser, cx, row + point(px(4.), px(8.)));
    assert!(browser.bounds(cx, PREVIEW).is_none());
    assert!(browser.bounds(cx, ROW_LABEL).is_some());
}

#[gpui::test]
fn over_its_own_tab_list_the_label_stays_while_macos_reports_the_window_covered(
    cx: &mut TestAppContext,
) {
    let (browser, tab) = window_with_two_tabs(cx, WindowKind::Main);
    let_popups_leave_the_window(&browser, cx);
    crate::sidebar::strip_drag::note_window_visibility(&browser.window, false);
    let row = tab_row(&browser, cx, &tab).center();
    let page = page(&browser, cx);
    drag_to(&browser, cx, row, &[row + point(px(0.), px(14.))]);
    assert!(browser.bounds(cx, PREVIEW).is_none());
    move_to(&browser, cx, outside(page));
    assert!(browser.bounds(cx, PREVIEW).is_some());
}

#[gpui::test]
fn a_windows_only_tab_never_shows_it(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, WindowKind::Main, |_| {});
    let_popups_leave_the_window(&browser, cx);
    browser.settle_rows(cx);
    let tab = browser.active();
    let row = tab_row(&browser, cx, &tab).center();
    let page = page(&browser, cx);
    for at in [outside(page), page.center()] {
        drag_to(&browser, cx, row, &[at]);
        assert!(browser.bounds(cx, PREVIEW).is_none(), "at {at:?}");
        let_go(&browser, cx, at);
        assert_eq!(browser.state().windows.len(), 1);
    }
}

fn drag_selection_outside(cx: &mut TestAppContext, spare: bool) -> (Browser, usize, Point<Pixels>) {
    let (browser, first) = window_with_two_tabs(cx, WindowKind::Main);
    let second = browser.new_tab(cx, "https://also.test/");
    if spare {
        browser.new_tab(cx, "https://spare.test/");
    }
    browser.act(cx, Action::ActivateTab { tab: first.clone() });
    browser.redraw(cx);
    browser.settle_rows(cx);
    let kept = browser
        .state()
        .window(browser.window.as_str())
        .expect("the window")
        .tab_ids
        .iter()
        .find(|tab| **tab != first && **tab != second)
        .expect("the first tab")
        .clone();
    let others = if spare {
        vec![&second]
    } else {
        vec![&second, &kept]
    };
    for tab in others {
        let at = tab_row(&browser, cx, tab).center();
        select_with_command(&browser, cx, at);
    }
    let row = tab_row(&browser, cx, &first).center();
    let at = outside(page(&browser, cx));
    drag_to(&browser, cx, row, &[at]);
    let moving = crate::sidebar::drag::with_drag(browser.window.as_str(), |s| s.moving.len());
    (browser, moving, at)
}

#[gpui::test]
fn a_selection_outside_says_how_many_tabs_move(cx: &mut TestAppContext) {
    let (browser, moving, at) = drag_selection_outside(cx, true);
    assert_eq!(moving, 2, "the selection moves together");
    assert!(browser.bounds(cx, PREVIEW).is_some());
    assert!(browser.bounds(cx, COUNT).is_some());
    let_go(&browser, cx, at);
    assert_eq!(browser.state().windows.len(), 2);
}

#[gpui::test]
fn a_selection_of_every_tab_never_shows_it(cx: &mut TestAppContext) {
    let (browser, moving, at) = drag_selection_outside(cx, false);
    assert_eq!(moving, 3, "every tab is held");
    assert!(browser.bounds(cx, PREVIEW).is_none());
    let_go(&browser, cx, at);
    assert_eq!(browser.state().windows.len(), 1);
}

fn select_with_command(browser: &Browser, cx: &mut TestAppContext, at: Point<Pixels>) {
    let modifiers = Modifiers::command();
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.dispatch_event(
            MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                position: at,
                button: MouseButton::Left,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.draw(cx).clear(cx);
    })
    .expect("open");
    cx.run_until_parked();
}

#[gpui::test]
fn it_is_centred_on_the_pointer_at_full_size_from_the_first_frame(cx: &mut TestAppContext) {
    let (browser, tab) = window_with_two_tabs(cx, WindowKind::Main);
    let page = page(&browser, cx);
    let edge = point(page.right() + px(20.), page.center().y);
    cx.update_window(browser.handle.into(), |_, window, _| {
        window.simulate_popup_room(Some(Bounds::new(
            point(px(0.), px(0.)),
            size(edge.x + px(10.), page.bottom()),
        )));
    })
    .expect("open");
    let row = tab_row(&browser, cx, &tab).center();
    drag_to(&browser, cx, row, &[]);
    for at in [page.center(), edge] {
        move_to(&browser, cx, at);
        let shown = browser.bounds(cx, PREVIEW).expect("the little window");
        assert_eq!(shown.size, size(px(WIDTH), px(HEIGHT)));
        assert_eq!(shown.center(), at);
    }
}

#[gpui::test]
fn it_shows_the_picture_of_the_dragged_page(cx: &mut TestAppContext) {
    let (browser, tab) = window_with_two_tabs(cx, WindowKind::Main);
    let row = tab_row(&browser, cx, &tab).center();
    let middle = page(&browser, cx).center();
    drag_to(&browser, cx, row, &[middle]);
    assert!(browser.host.remembered_pictures().contains(&tab));
    assert!(browser.bounds(cx, PICTURE).is_none());
    let pixel = image::RgbaImage::from_pixel(4, 3, image::Rgba([90, 120, 200, 255]));
    let picture = gpui::RenderImage::new([image::Frame::new(pixel)]);
    browser
        .host
        .set_tab_picture(&tab, std::sync::Arc::new(picture));
    cx.run_until_parked();
    browser.redraw(cx);
    assert!(browser.bounds(cx, PICTURE).is_some());
}
