use ardia_state::model::TabLayout;
use ardia_state::windows::WindowKind;
use ardia_state::{Action, TabId, WindowId};
use gpui::AppContext as _;
use gpui::{
    InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, TestAppContext, point, px,
};

use super::support::{Browser, tab_row};

const KEPT: &str = "https://example.com/docs/start";
const TORN: &str = "https://torn.test/";

fn drag_and_release(
    browser: &Browser,
    cx: &mut TestAppContext,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    let press = MouseDownEvent {
        position: from,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    };
    let moved = |position| MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    };
    let release = MouseUpEvent {
        position: to,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 1,
    };
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.dispatch_event(press.to_platform_input(), cx);
        for position in [
            from + point(px(12.), px(2.)),
            to - point(px(1.), px(1.)),
            to,
        ] {
            window.dispatch_event(moved(position).to_platform_input(), cx);
            window.draw(cx).clear(cx);
        }
        assert!(cx.has_active_drag(), "the press lifts the tab");
        window.dispatch_event(release.to_platform_input(), cx);
        assert!(!cx.has_active_drag(), "the release ends the drag");
    })
    .expect("open");
    cx.run_until_parked();
}

fn window_with_two_tabs(cx: &mut TestAppContext, kind: WindowKind) -> (Browser, TabId) {
    let browser = Browser::open_kind(cx, kind, |_| {});
    let kept = browser.active();
    let torn = browser.new_tab(cx, TORN);
    browser.act(cx, Action::ActivateTab { tab: kept });
    browser.redraw(cx);
    browser.settle_rows(cx);
    (browser, torn)
}

fn urls(browser: &Browser, window: &WindowId) -> Vec<String> {
    let state = browser.state();
    state
        .window(window.as_str())
        .expect("the window")
        .tab_ids
        .iter()
        .map(|id| state.tab(id.as_str()).expect("a tab").url.clone())
        .collect()
}

fn assert_torn_off(browser: &Browser, torn: &TabId, kind: WindowKind) {
    let state = browser.state();
    assert_eq!(state.windows.len(), 2, "{kind:?}: a new window opens");
    let made = state.tab(torn.as_str()).expect("the tab").window_id.clone();
    assert_ne!(made, browser.window, "{kind:?}: the tab left its window");
    assert_eq!(
        state.window(made.as_str()).expect("the new window").kind,
        kind,
        "the new window is the same kind as the one the tab came from"
    );
    assert_eq!(urls(browser, &made), [TORN]);
    assert_eq!(urls(browser, &browser.window), [KEPT]);
}

fn drop_row_in_the_page_middle(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, torn) = window_with_two_tabs(cx, kind);
    let row = tab_row(&browser, cx, &torn).center();
    let middle = browser.bounds(cx, "page").expect("the page").center();
    drag_and_release(&browser, cx, row, middle);
    assert_torn_off(&browser, &torn, kind);
}

fn drop_row_outside_the_window(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, torn) = window_with_two_tabs(cx, kind);
    let row = tab_row(&browser, cx, &torn).center();
    let page = browser.bounds(cx, "page").expect("the page");
    let outside = point(page.right() + px(400.), page.center().y);
    drag_and_release(&browser, cx, row, outside);
    assert_torn_off(&browser, &torn, kind);
}

fn drop_strip_chip_outside_the_window(cx: &mut TestAppContext, kind: WindowKind) {
    let (browser, torn) = window_with_two_tabs(cx, kind);
    browser.act(
        cx,
        Action::SetTabLayout {
            window: Some(browser.window.clone()),
            layout: TabLayout::Top,
        },
    );
    browser.redraw(cx);
    let selector: &'static str = Box::leak(format!("strip-tab:{torn}").into_boxed_str());
    let chip = browser.bounds(cx, selector).expect("the chip").center();
    let page = browser.bounds(cx, "page").expect("the page");
    let outside = point(page.right() + px(400.), page.center().y);
    drag_and_release(&browser, cx, chip, outside);
    assert_torn_off(&browser, &torn, kind);
}

#[gpui::test]
fn a_regular_row_dropped_in_the_page_middle_opens_a_window(cx: &mut TestAppContext) {
    drop_row_in_the_page_middle(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_row_dropped_in_the_page_middle_opens_a_private_window(cx: &mut TestAppContext) {
    drop_row_in_the_page_middle(cx, WindowKind::Incognito);
}

#[gpui::test]
fn a_regular_row_dropped_outside_the_window_opens_a_window(cx: &mut TestAppContext) {
    drop_row_outside_the_window(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_row_dropped_outside_the_window_opens_a_private_window(cx: &mut TestAppContext) {
    drop_row_outside_the_window(cx, WindowKind::Incognito);
}

#[gpui::test]
fn a_regular_strip_chip_dropped_outside_the_window_opens_a_window(cx: &mut TestAppContext) {
    drop_strip_chip_outside_the_window(cx, WindowKind::Main);
}

#[gpui::test]
fn a_private_strip_chip_dropped_outside_the_window_opens_a_private_window(cx: &mut TestAppContext) {
    drop_strip_chip_outside_the_window(cx, WindowKind::Incognito);
}
