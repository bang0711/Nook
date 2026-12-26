//! Experiment: one page rendered by Servo, the Rust browser engine, in a plain window.
//! Based on servo's `winit_minimal` example, plus: URL from the command line, mouse clicks,
//! scrolling at the pointer, and the page title as the window title. No address bar or tabs:
//! this measures the engine (size, memory, which sites work), not Nook's interface.
//!
//! Run: cargo run --release -- https://example.com

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    DevicePoint, EventLoopWaker, InputEvent, Modifiers, MouseButton, MouseButtonAction, MouseButtonEvent,
    MouseMoveEvent, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder, WheelDelta, WheelEvent,
    WheelMode, WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider().install_default().expect("crypto provider");
    let url = std::env::args().nth(1).unwrap_or_else(|| "https://duckduckgo.com".into());
    let url = Url::parse(&url)?;
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::Starting { url, waker: Waker(event_loop.create_proxy()) };
    Ok(event_loop.run_app(&mut app)?)
}

struct State {
    window: Window,
    servo: Servo,
    context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
    cursor: Cell<DevicePoint>,
}

impl servo::WebViewDelegate for State {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.window.set_title(&format!("{} — Nook (Servo)", title.unwrap_or_default()));
    }
}

enum App {
    Starting { url: Url, waker: Waker },
    Running(Rc<State>),
}

impl ApplicationHandler<WakeUp> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let App::Starting { url, waker } = self else { return };
        let window = event_loop
            .create_window(Window::default_attributes().with_title("Nook (Servo)"))
            .expect("window");
        let context = Rc::new(
            WindowRenderingContext::new(
                event_loop.display_handle().expect("display handle"),
                window.window_handle().expect("window handle"),
                window.inner_size(),
            )
            .expect("rendering context"),
        );
        let _ = context.make_current();
        let servo = ServoBuilder::default().event_loop_waker(Box::new(waker.clone())).build();
        servo.setup_logging();

        let state = Rc::new(State {
            window,
            servo,
            context,
            webview: RefCell::new(None),
            cursor: Cell::new(DevicePoint::zero()),
        });
        let webview = WebViewBuilder::new(&state.servo, state.context.clone())
            .url(url.clone())
            .hidpi_scale_factor(Scale::new(state.window.scale_factor() as f32))
            .delegate(state.clone())
            .build();
        *state.webview.borrow_mut() = Some(webview);
        *self = App::Running(state);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: WakeUp) {
        if let App::Running(state) = self {
            state.servo.spin_event_loop();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let App::Running(state) = self else { return };
        state.servo.spin_event_loop();
        let webview = state.webview.borrow();
        let Some(webview) = webview.as_ref() else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                webview.paint();
                state.context.present();
            }
            WindowEvent::Resized(size) => webview.resize(size),
            WindowEvent::CursorMoved { position, .. } => {
                let point = DevicePoint::new(position.x as f32, position.y as f32);
                state.cursor.set(point);
                webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point.into())));
            }
            WindowEvent::MouseInput { state: pressed, button, .. } => {
                let button = match button {
                    winit::event::MouseButton::Left => MouseButton::Primary,
                    winit::event::MouseButton::Right => MouseButton::Secondary,
                    winit::event::MouseButton::Middle => MouseButton::Auxiliary,
                    winit::event::MouseButton::Back => MouseButton::Back,
                    winit::event::MouseButton::Forward => MouseButton::Forward,
                    winit::event::MouseButton::Other(n) => MouseButton::Other(n),
                };
                let action = match pressed {
                    ElementState::Pressed => MouseButtonAction::Down,
                    ElementState::Released => MouseButtonAction::Up,
                };
                let point = state.cursor.get().into();
                webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, point)));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y, mode) = match delta {
                    MouseScrollDelta::LineDelta(dx, dy) => ((dx * 76.0) as f64, (dy * 76.0) as f64, WheelMode::DeltaLine),
                    MouseScrollDelta::PixelDelta(d) => (d.x, d.y, WheelMode::DeltaPixel),
                };
                let delta = WheelDelta { x, y, z: 0.0, mode };
                let point = state.cursor.get().into();
                webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(delta, point, Modifiers::default())));
            }
            _ => {}
        }
    }
}

/// Lets Servo's threads wake the winit event loop.
#[derive(Clone)]
struct Waker(EventLoopProxy<WakeUp>);

#[derive(Debug)]
struct WakeUp;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        let _ = self.0.send_event(WakeUp);
    }
}
