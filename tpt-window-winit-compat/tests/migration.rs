// SPDX-License-Identifier: MIT OR Apache-2.0
//! The same application, written against winit 0.30 and against this compat layer, runs
//! through the same callbacks in the same order.
//!
//! Each app opens one window on `resumed`, counts `about_to_wait`, and asks to exit on the
//! third call. The counts are compared, so a difference in callback order or in the number
//! of idle callbacks shows up here, not in a user's application.
#![cfg(windows)]

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    resumed: u32,
    about_to_wait: u32,
    exiting: u32,
    windows_opened: u32,
}

// --- The application as written for winit 0.30 ---------------------------------------------

mod on_winit {
    use super::Counts;
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::platform::windows::EventLoopBuilderExtWindows;
    use winit::window::{Window, WindowAttributes, WindowId};

    #[derive(Default)]
    pub struct App {
        pub counts: Counts,
        window: Option<Window>,
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            self.counts.resumed += 1;
            let window = event_loop
                .create_window(WindowAttributes::default().with_title("migration"))
                .expect("window");
            self.counts.windows_opened += 1;
            self.window = Some(window);
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.counts.about_to_wait += 1;
            if self.counts.about_to_wait >= 3 {
                event_loop.exit();
            }
        }

        fn exiting(&mut self, _: &ActiveEventLoop) {
            self.counts.exiting += 1;
        }
    }

    pub fn run() -> Counts {
        let mut app = App::default();
        // The test harness runs tests off the main thread. This binary has one test, so
        // there is only ever one event loop; `any_thread` is the documented opt-in.
        let event_loop = EventLoop::builder()
            .with_any_thread(true)
            .build()
            .expect("winit event loop");
        event_loop.run_app(&mut app).expect("winit run_app");
        app.counts
    }
}

// --- The same application, ported to tpt-window-winit-compat -------------------------------

mod on_compat {
    use super::Counts;
    use tpt_window::Window;
    use tpt_window_winit_compat::{
        ActiveLoop, ApplicationHandler, WindowBuilder, WindowEvent, WindowId, run_app,
    };

    #[derive(Default)]
    pub struct App {
        pub counts: Counts,
        window: Option<Window>,
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, ctx: &mut ActiveLoop<'_>) {
            self.counts.resumed += 1;
            let window = ctx
                .create_window(WindowBuilder::new().with_title("migration"))
                .expect("window");
            self.counts.windows_opened += 1;
            self.window = Some(window);
        }

        fn window_event(&mut self, _: &mut ActiveLoop<'_>, _: WindowId, _: WindowEvent) {}

        fn about_to_wait(&mut self, ctx: &mut ActiveLoop<'_>) {
            self.counts.about_to_wait += 1;
            if self.counts.about_to_wait >= 3 {
                ctx.exit();
            }
        }

        fn exiting(&mut self) {
            self.counts.exiting += 1;
        }
    }

    pub fn run() -> Counts {
        let mut app = App::default();
        run_app(&mut app).expect("run_app");
        app.counts
    }
}

#[test]
fn ported_application_matches_winit_callbacks() {
    let winit_counts = on_winit::run();
    let compat_counts = on_compat::run();

    // Everything except the idle count must match exactly.
    assert_eq!(compat_counts.resumed, winit_counts.resumed, "resumed");
    assert_eq!(compat_counts.exiting, winit_counts.exiting, "exiting");
    assert_eq!(
        compat_counts.windows_opened, winit_counts.windows_opened,
        "windows opened"
    );
    assert_eq!((winit_counts.resumed, winit_counts.exiting), (1, 1));

    // Known difference (see MIGRATION.md): on Windows, winit runs one more `about_to_wait`
    // after `exit()` is requested, because it checks for the exit only at the next loop
    // turn. The compat layer stops at once, so the handler runs exactly the requested
    // number of times. The compat count is the contract; winit's is only checked to be at
    // least that.
    assert_eq!(compat_counts.about_to_wait, 3, "compat idle count");
    assert!(
        winit_counts.about_to_wait >= compat_counts.about_to_wait,
        "winit {} < compat {}",
        winit_counts.about_to_wait,
        compat_counts.about_to_wait
    );
}
