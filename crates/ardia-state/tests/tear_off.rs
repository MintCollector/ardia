mod common;

use ardia_state::actions::{Action, NewTab};
use ardia_state::model::{Frame, TabPin};
use ardia_state::windows::WindowKind;
use ardia_state::{TabId, WindowId};
use common::{World, check_invariants};

fn counted(counts: &[(&'static str, u64)], field: &str) -> u64 {
    counts
        .iter()
        .filter(|(name, _)| *name == field)
        .map(|(_, n)| n)
        .sum()
}

fn window_with(w: &mut World, urls: &[&str]) -> (WindowId, Vec<TabId>) {
    let win = w.open();
    let tabs = urls.iter().map(|u| w.open_tab(&win, u)).collect();
    (win, tabs)
}

#[test]
fn torn_off_tabs_open_in_a_new_window_at_the_frame_asked_for() {
    let mut w = World::new();
    let (source, tabs) = window_with(
        &mut w,
        &["https://a.com/", "https://b.com/", "https://c.com/"],
    );
    let frame = Frame::new(915.0, -45.0, 1000.0, 800.0);
    let out = w.act(Action::TearOffTabs {
        tabs: vec![tabs[1].clone(), tabs[2].clone()],
        frame: Some(frame),
    });
    let made = out.window.expect("a new window");
    assert_ne!(made, source);
    assert_eq!(w.state.windows[&made].kind, WindowKind::Main);
    assert_eq!(w.state.windows[&made].frame, Some(frame));
    assert_eq!(
        w.urls(&made),
        ["https://b.com/", "https://c.com/"],
        "the tabs in their order, nothing else"
    );
    assert_eq!(w.active(&made), tabs[1], "the first torn-off tab is shown");
    assert_eq!(
        w.state.focus_order.first(),
        Some(&made),
        "and its window comes to the front"
    );
    assert!(w.urls(&source).contains(&"https://a.com/".to_owned()));
    assert_eq!(w.active(&source), tabs[0], "the source shows a tab it kept");
    check_invariants(&w.state);
}

#[test]
fn a_torn_off_window_keeps_its_source_windows_auto_hide_choice() {
    for toggles in [0, 1, 2] {
        let mut w = World::new();
        let (source, tabs) = window_with(&mut w, &["https://a.com/", "https://b.com/"]);
        for _ in 0..toggles {
            w.act(Action::ToggleSidebar {
                window: source.clone(),
            });
        }
        let chosen = w.state.windows[&source].auto_hide_tabs;
        assert_eq!(chosen.is_some(), toggles > 0);
        let out = w.act(Action::TearOffTabs {
            tabs: vec![tabs[1].clone()],
            frame: None,
        });
        let made = out.window.clone().unwrap();
        assert_eq!(w.state.windows[&made].auto_hide_tabs, chosen, "{chosen:?}");
        assert_eq!(
            counted(&out.counts, "torn_off_windows_kept_auto_hide"),
            u64::from(chosen.is_some()),
            "{chosen:?}"
        );
        check_invariants(&w.state);
    }
}

#[test]
fn a_torn_off_window_shows_its_profiles_pins_as_every_new_window_does() {
    let mut w = World::new();
    let (first, tabs) = window_with(&mut w, &["https://pin.com/"]);
    w.act(Action::PinTabs {
        tabs: vec![tabs[0].clone()],
        pin: Some(TabPin::TILE),
    });
    w.act(Action::CloseWindow { window: first });
    let (source, tabs) = window_with(&mut w, &["https://a.com/", "https://b.com/"]);
    let pinned_in_source = w.state.windows[&source]
        .tab_ids
        .iter()
        .filter(|t| w.state.tabs[*t].pin.is_some())
        .count();
    assert_eq!(pinned_in_source, 1, "the new window took the parked pin");
    let made = w
        .act(Action::TearOffTabs {
            tabs: vec![tabs[1].clone()],
            frame: None,
        })
        .window
        .unwrap();
    let (pinned, loose): (Vec<TabId>, Vec<TabId>) = w
        .order(&made)
        .into_iter()
        .partition(|t| w.state.tabs[t].pin.is_some());
    assert_eq!(
        loose
            .iter()
            .map(|t| w.state.tabs[t].url.as_str())
            .collect::<Vec<_>>(),
        ["https://b.com/"],
        "only the torn-off tab, no new blank tab"
    );
    assert_eq!(pinned.len(), 1, "the profile's pin, as in any new window");
    assert!(w.state.persisted.parked_pins.is_empty());
    check_invariants(&w.state);
}

#[test]
fn tabs_of_an_incognito_window_never_tear_off() {
    let mut w = World::new();
    let private = w
        .act(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: None,
            url: Some("https://a.com/".into()),
            frame: None,
        })
        .window
        .unwrap();
    let extra = w
        .act(Action::NewTab {
            window: private,
            tab: NewTab {
                url: Some("https://b.com/".into()),
                ..NewTab::default()
            },
        })
        .tab
        .unwrap();
    let windows = w.state.windows.len();
    assert!(
        w.try_act(Action::TearOffTabs {
            tabs: vec![extra],
            frame: None,
        })
        .is_err()
    );
    assert_eq!(w.state.windows.len(), windows, "nothing opened");
}

#[test]
fn tabs_from_two_windows_never_tear_off_together() {
    let mut w = World::new();
    let (_, a) = window_with(&mut w, &["https://a.com/", "https://a2.com/"]);
    let (_, b) = window_with(&mut w, &["https://b.com/", "https://b2.com/"]);
    let windows = w.state.windows.len();
    assert!(
        w.try_act(Action::TearOffTabs {
            tabs: vec![a[1].clone(), b[1].clone()],
            frame: None,
        })
        .is_err()
    );
    assert_eq!(
        w.state.windows.len(),
        windows,
        "nothing opened, nothing moved"
    );
}

#[test]
fn a_tab_torn_off_while_tabs_are_shared_is_shown_in_the_new_window() {
    let mut w = World::new();
    let (source, tabs) = window_with(&mut w, &["https://a.com/", "https://b.com/"]);
    w.act(Action::UpdateSettings {
        patch: ardia_state::settings::SettingsPatch::new().set("shareTabsAcrossWindows", true),
        from_sync: false,
    });
    let made = w
        .act(Action::TearOffTabs {
            tabs: vec![tabs[1].clone()],
            frame: None,
        })
        .window
        .unwrap();
    let shown = w.active(&made);
    assert_eq!(
        w.state.tabs[&shown].url, "https://b.com/",
        "the torn-off page is shown"
    );
    assert!(
        w.state
            .tabs
            .values()
            .any(|t| t.url == "https://b.com/" && t.window_id == made),
        "the torn-off tab is in the new window"
    );
    assert!(w.state.windows.contains_key(&source));
    check_invariants(&w.state);
}

#[test]
fn a_torn_off_pinned_tile_stays_pinned_in_the_new_window() {
    let mut w = World::new();
    let (_, tabs) = window_with(&mut w, &["https://pin.com/", "https://b.com/"]);
    w.act(Action::PinTabs {
        tabs: vec![tabs[0].clone()],
        pin: Some(TabPin::TILE),
    });
    let made = w
        .act(Action::TearOffTabs {
            tabs: vec![tabs[0].clone()],
            frame: None,
        })
        .window
        .unwrap();
    let shown = w.active(&made);
    assert_eq!(
        w.state.tabs[&shown]
            .pinned_url
            .as_deref()
            .unwrap_or(&w.state.tabs[&shown].url),
        "https://pin.com/"
    );
    assert!(w.state.tabs[&shown].pin.is_some(), "the tile keeps its pin");
    check_invariants(&w.state);
}

fn private_window_with(w: &mut World, urls: &[&str]) -> (WindowId, Vec<TabId>) {
    let win = w
        .act(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: None,
            url: Some(urls[0].into()),
            frame: None,
        })
        .window
        .expect("a private window");
    let mut tabs = vec![w.active(&win)];
    tabs.extend(urls[1..].iter().map(|u| w.open_tab(&win, u)));
    (win, tabs)
}

#[test]
fn private_tabs_tear_off_into_a_new_private_window_of_the_same_profile() {
    let mut w = World::new();
    let (source, tabs) = private_window_with(
        &mut w,
        &["https://a.com/", "https://b.com/", "https://c.com/"],
    );
    let frame = Frame::new(915.0, -45.0, 1000.0, 800.0);
    let made = w
        .act(Action::TearOffTabs {
            tabs: vec![tabs[1].clone(), tabs[2].clone()],
            frame: Some(frame),
        })
        .window
        .expect("a new window");
    assert_ne!(made, source);
    let window = w.state.windows[&made].clone();
    assert_eq!(window.kind, WindowKind::Incognito);
    assert_eq!(window.frame, Some(frame));
    assert_eq!(
        window.profile_id.incognito_original(),
        w.state.windows[&source].profile_id.incognito_original()
    );
    assert_eq!(w.urls(&made), ["https://b.com/", "https://c.com/"]);
    assert_eq!(w.urls(&source), ["https://a.com/"]);
    assert_eq!(w.active(&made), tabs[1], "the first torn-off tab is shown");
    for tab in &tabs[1..] {
        assert_eq!(
            w.state.tabs[tab].profile_id, window.profile_id,
            "a torn-off tab belongs to its new window"
        );
    }
    check_invariants(&w.state);
}

#[test]
fn a_private_tab_moves_to_another_private_window_of_the_same_profile() {
    let mut w = World::new();
    let (from, tabs) = private_window_with(&mut w, &["https://a.com/", "https://b.com/"]);
    let (to, _) = private_window_with(&mut w, &["https://c.com/"]);
    w.act(Action::MoveTab {
        tab: tabs[1].clone(),
        window: to.clone(),
        index: usize::MAX,
    });
    assert_eq!(w.urls(&from), ["https://a.com/"]);
    assert_eq!(w.urls(&to), ["https://c.com/", "https://b.com/"]);
    assert_eq!(w.active(&to), tabs[1], "the moved tab is shown");
    assert_eq!(
        w.state.tabs[&tabs[1]].profile_id,
        w.state.windows[&to].profile_id
    );
    check_invariants(&w.state);
}

#[test]
fn a_torn_off_private_tab_outlives_its_old_window_and_never_reaches_disk() {
    let mut w = World::new();
    let (source, tabs) = private_window_with(&mut w, &["https://a.com/", "https://secret.com/"]);
    let made = w
        .act(Action::TearOffTabs {
            tabs: vec![tabs[1].clone()],
            frame: None,
        })
        .window
        .expect("a new window");
    w.act(Action::CloseWindow { window: source });
    assert_eq!(w.urls(&made), ["https://secret.com/"]);
    let saved = w.state.to_session_value().to_string();
    assert!(
        !saved.contains("secret.com"),
        "a private page is never saved"
    );
    check_invariants(&w.state);
}

#[test]
fn tabs_never_cross_between_private_and_regular_windows_or_private_profiles() {
    let mut w = World::new();
    let (regular, open) = window_with(&mut w, &["https://open.com/", "https://open2.com/"]);
    let (private, secret) = private_window_with(&mut w, &["https://a.com/", "https://b.com/"]);
    let work = w
        .act(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        })
        .profile
        .expect("a profile");
    let other = w
        .act(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: Some(work.clone()),
            url: Some("https://work.com/".into()),
            frame: None,
        })
        .window
        .expect("a private window");
    assert_eq!(
        w.state.windows[&other].profile_id.incognito_original(),
        work
    );
    for (tab, window) in [
        (&secret[1], &regular),
        (&open[1], &private),
        (&secret[1], &other),
    ] {
        let home = w.state.tabs[tab].window_id.clone();
        assert!(
            w.try_act(Action::MoveTab {
                tab: tab.clone(),
                window: window.clone(),
                index: usize::MAX,
            })
            .is_err()
        );
        assert_eq!(w.state.tabs[tab].window_id, home, "the tab stayed put");
    }
    check_invariants(&w.state);
}
