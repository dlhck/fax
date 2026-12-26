mod accounts;
mod assets;
mod attach;
mod attachments;
mod autosave;
mod calendar;
mod capture_pasteboard;
mod compose;
mod config;
mod contacts;
mod control;
mod demo;
mod drafts;
mod editor;
mod filters;
mod focus_guard;
mod gmail;
mod hold;
mod ics;
mod imap_idle;
mod jev;
mod key_log;
mod logos;
mod mail_html;
mod mail_quote;
mod mail_store;
mod markdown;
mod menu;
mod mime;
mod net;
mod notifications;
mod oauth;
mod panic_log;
mod quick_look;
mod recipients;
mod reply;
mod schedule;
mod signature;
mod signatures;
mod smart;
mod setup_file;
mod share;
mod smart_log;
mod smart_suggest;
mod smart_sync;
mod still;
mod store;
mod templates;
mod theme;
mod ui;
mod update;

use std::path::PathBuf;

use gpui_kit::*;

use ui::scenes::{self, Scene};

/// `--demo <scene> [--light] [--screenshot <file>]` starts the app with
/// fixture data instead of the Gmail account. `--scenes` lists the scenes.
/// See `AGENTS.md`.
struct Demo {
    scene: &'static Scene,
    light: bool,
    screenshot: Option<PathBuf>,
}

fn demo_args() -> Option<Demo> {
    let mut args = std::env::args().skip(1);
    let mut demo = None;
    let (mut light, mut screenshot) = (false, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => demo = args.next(),
            "--light" => light = true,
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            "--scenes" => {
                scenes::all().for_each(|scene| println!("{}\t{}", scene.name, scene.about));
                std::process::exit(0);
            }
            _ => {}
        }
    }
    let name = demo?;
    let Some(scene) = scenes::find(&name) else {
        eprintln!("No scene {name:?}. `--scenes` lists them.");
        std::process::exit(2);
    };
    Some(Demo {
        scene,
        light,
        screenshot,
    })
}

/// The window opens zoomed to the visible frame of its display. AppKit
/// keeps `bounds` as the size after the user zooms out. A capture keeps
/// `bounds`, because each scene needs 1280 × 800 points.
fn start_bounds(bounds: Bounds<Pixels>, capture: bool) -> WindowBounds {
    if capture {
        WindowBounds::Windowed(bounds)
    } else {
        WindowBounds::Maximized(bounds)
    }
}

fn main() {
    panic_log::install();
    let demo = demo_args();
    // A capture runs in the background: no Dock icon, no focus, no window
    // on a display.
    let background = demo.as_ref().is_some_and(|demo| demo.screenshot.is_some());
    let mut app = gpui_kit::application().with_assets(assets::Assets);
    if background {
        app = app.with_windowing(WindowingRequest::Headless);
    }
    // Finder opens a setup file with the app. Demo mode and a capture take no
    // file of this Mac.
    let (opened, opened_urls) = gpui_kit::base::async_util::unbounded::<Vec<String>>();
    if demo.is_none() {
        app.on_open_urls(move |urls| {
            let _ = opened.try_send(urls);
        });
    }
    app.run(move |cx| {
        // Before the first window and the first web view. See `focus_guard`.
        if background {
            focus_guard::forbid_activation();
            capture_pasteboard::install();
        }
        gpui_kit::init(cx);
        key_log::install(cx);
        // A capture has no menu bar.
        if !background {
            menu::set(cx);
        }
        theme::load_fonts(cx);
        if let Some(demo) = &demo {
            cx.set_window_appearance(Some(if demo.light {
                WindowAppearance::Light
            } else {
                WindowAppearance::Dark
            }));
        }
        // Demo mode reads no configuration.
        let scheme = if demo.is_some() { Default::default() } else { config::scheme() };
        theme::apply(scheme, cx.window_appearance(), cx);

        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(start_bounds(bounds, background)),
            window_min_size: Some(size(px(900.), px(560.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Fax".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(17.), px(17.))),
            }),
            // The desktop shows through the sidebar. See `Palette::window`.
            window_background: WindowBackgroundAppearance::Blurred,
            show: !background,
            focus: !background,
            ..Default::default()
        };
        if let Some(demo) = demo {
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                if background {
                    let ns_window = scenes::ns_window(window).expect("an AppKit window");
                    focus_guard::forbid_key(ns_window);
                }
                cx.new(|cx| ui::Fax::demo(demo.scene, demo.screenshot, window, cx))
            });
            cx.spawn(async move |_| {
                opening.await.expect("the window opens");
            })
            .detach();
        } else {
            let opening = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| {
                    let mut accounts = ui::accounts::Accounts::new(window, cx);
                    accounts.start(window, cx);
                    accounts
                })
            });
            // Install it before the window opens: macOS gives the click that
            // started the app only to a delegate that is there at launch.
            let clicks = notifications::install();
            cx.spawn(async move |cx| {
                let (window, accounts) = opening.await.expect("the window opens");
                share::remove_expired();
                // A click on a notification for new mail. See `notifications`.
                if let Some(clicks) = clicks {
                    let accounts = accounts.clone();
                    cx.spawn(async move |cx| {
                        while let Ok(id) = clicks.recv().await {
                            let _ = window.update(cx, |_, window, cx| {
                                cx.activate(true);
                                accounts.update(cx, |accounts, cx| {
                                    accounts.open_notified(&id, window, cx)
                                })
                            });
                        }
                    })
                    .detach();
                }
                while let Ok(urls) = opened_urls.recv().await {
                    let _ = window.update(cx, |_, window, cx| {
                        accounts.update(cx, |accounts, cx| accounts.open_urls(urls, window, cx))
                    });
                }
            })
            .detach();
        }
        if !background {
            cx.activate(true);
            // The file of an open Quick Look panel stays until here.
            cx.on_app_quit(|_| {
                attachments::remove_previews();
                async {}
            })
            .detach();
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
    });
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use gpui_kit::{Bounds, WindowBounds, point, px, size};

    use super::start_bounds;

    #[test]
    fn start_bounds_zoom_the_app_and_keep_a_capture_at_its_size() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(800.)));
        assert_eq!(start_bounds(bounds, false), WindowBounds::Maximized(bounds));
        assert_eq!(start_bounds(bounds, true), WindowBounds::Windowed(bounds));
    }
}
