// Prints "idled" once the seat has had no input for the given number of seconds (60 by default)
// and "resumed" at the next input, one line each, through ext-idle-notify-v1.
// Usage: idle-events [SECONDS]

use std::io::Write;
use std::process::exit;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{
    self, ExtIdleNotificationV1,
};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let line = match event {
            ext_idle_notification_v1::Event::Idled => "idled",
            ext_idle_notification_v1::Event::Resumed => "resumed",
            _ => return,
        };
        let mut out = std::io::stdout().lock();
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            exit(0);
        }
    }
}

fn fail(what: &str) -> ! {
    eprintln!("idle-events: {what}");
    exit(1)
}

fn main() {
    let seconds: u32 = match std::env::args().nth(1) {
        None => 60,
        Some(arg) => arg
            .parse()
            .ok()
            .filter(|s| (1..=4_000_000).contains(s))
            .unwrap_or_else(|| fail("usage: idle-events [SECONDS]")),
    };

    let conn = Connection::connect_to_env()
        .unwrap_or_else(|e| fail(&format!("no Wayland display: {e}")));
    let (globals, mut queue) = registry_queue_init::<State>(&conn)
        .unwrap_or_else(|e| fail(&format!("cannot read the Wayland globals: {e}")));
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals
        .bind(&qh, 1..=1, ())
        .unwrap_or_else(|_| fail("the compositor has no wl_seat"));
    let notifier: ExtIdleNotifierV1 = globals
        .bind(&qh, 1..=2, ())
        .unwrap_or_else(|_| fail("the compositor has no ext_idle_notifier_v1"));

    // Version 2 counts input alone, so a video that holds an idle inhibitor does not hide it.
    let ms = seconds * 1000;
    if notifier.version() >= 2 {
        notifier.get_input_idle_notification(ms, &seat, &qh, ());
    } else {
        notifier.get_idle_notification(ms, &seat, &qh, ());
    }

    let mut state = State;
    loop {
        if let Err(e) = queue.blocking_dispatch(&mut state) {
            fail(&format!("lost the Wayland connection: {e}"));
        }
    }
}
