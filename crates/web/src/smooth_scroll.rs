//! Eased mouse-wheel scrolling, as the Lenis 1.3 library did with its default
//! settings. Touch, keyboard and scrollbar scrolling stay native.
use crate::browser;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{window, AddEventListenerOptions, Element, WheelEvent, Window};

const LERP: f64 = 0.1;

#[derive(Default)]
struct Motion {
    running: bool,
    value: f64,
    target: f64,
    time: Option<f64>,
}

fn height(w: &Window) -> f64 {
    w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or_default()
}

fn width(w: &Window) -> f64 {
    w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or_default()
}

type Frame = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

fn request(frame: &Frame) {
    if let (Some(w), Some(f)) = (window(), frame.borrow().as_ref()) {
        let _ = w.request_animation_frame(f.as_ref().unchecked_ref());
    }
}

pub fn start() {
    let Some(w) = window() else { return };

    let motion = Rc::new(RefCell::new(Motion::default()));
    let reduced = Rc::new(Cell::new(false));
    let frame: Frame = Rc::new(RefCell::new(None));

    let step = {
        let (motion, frame, reduced) = (motion.clone(), frame.clone(), reduced.clone());
        Closure::<dyn FnMut(f64)>::new(move |time: f64| {
            let Some(w) = window() else { return };
            let value = {
                let mut m = motion.borrow_mut();
                // The scrollbar or keyboard moved the page: leave it alone.
                if (w.scroll_y().unwrap_or_default() - m.value).abs() > 2.0 {
                    m.running = false;
                    return;
                }
                let delta = (time - m.time.unwrap_or(time)) / 1000.0;
                m.time = Some(time);
                let lerp: f64 = if reduced.get() { 1.0 } else { LERP };
                let mix = 1.0 - (-lerp * 60.0 * delta).exp();
                m.value = (1.0 - mix) * m.value + mix * m.target;
                if (m.target - m.value).abs() < 0.5 {
                    m.value = m.target;
                    m.running = false;
                }
                m.value
            };
            w.scroll_to_with_x_and_y(w.scroll_x().unwrap_or_default(), value);
            // Browsers round the position; remember what was really set.
            let mut m = motion.borrow_mut();
            m.value = if m.running && (w.scroll_y().unwrap_or(value) - value).abs() <= 2.0 {
                value
            } else {
                w.scroll_y().unwrap_or(value)
            };
            if m.running {
                drop(m);
                request(&frame);
            }
        })
    };
    *frame.borrow_mut() = Some(step);

    let wheel = Closure::<dyn FnMut(WheelEvent)>::new(move |event: WheelEvent| {
        let Some(w) = window() else { return };
        let multiplier = |size: f64| match event.delta_mode() {
            1 => 100.0 / 6.0,
            2 => size,
            _ => 1.0,
        };
        let dy = event.delta_y() * multiplier(height(&w));
        let dx = event.delta_x() * multiplier(width(&w));
        if event.ctrl_key() || event.default_prevented() || dy == 0.0 || dx.abs() > dy.abs() {
            return;
        }
        let inside_own_scroller = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .is_some_and(|e| e.closest("[data-lenis-prevent]").ok().flatten().is_some());
        let Some(root) = browser::root() else { return };
        if inside_own_scroller {
            return;
        }
        event.prevent_default();
        let limit = (f64::from(root.scroll_height()) - height(&w)).max(0.0);
        let begin = {
            let mut m = motion.borrow_mut();
            if !m.running {
                m.value = w.scroll_y().unwrap_or_default();
                m.target = m.value;
            }
            let target = (m.target + dy).clamp(0.0, limit);
            if target == m.target {
                return;
            }
            m.target = target;
            reduced.set(browser::matches("(prefers-reduced-motion: reduce)"));
            let begin = !m.running;
            if begin {
                m.running = true;
                m.time = None;
            }
            begin
        };
        if begin {
            request(&frame);
        }
    });
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    let _ = w.add_event_listener_with_callback_and_add_event_listener_options("wheel", wheel.as_ref().unchecked_ref(), &options);
    wheel.forget();
}
