//! Springs and a frame clock in step with the display, for everything that moves.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateEventW, CreateWaitableTimerExW, GetCurrentThread, INFINITE, SetEvent, SetThreadPriority,
    SetWaitableTimer, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::PCWSTR;

// Apple's spring model: response in seconds, damping fraction (1 = no overshoot).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f32,
    pub damping: f32,
}

impl Spring {
    pub const LAYOUT: Spring = Spring { response: 0.42, damping: 0.9 };
    pub const HOVER: Spring = Spring { response: 0.26, damping: 0.82 };
    pub const PRESS: Spring = Spring { response: 0.2, damping: 0.72 };
    pub const APPEAR: Spring = Spring { response: 0.38, damping: 0.76 };
    pub const FADE: Spring = Spring { response: 0.24, damping: 1.0 };
    pub const HOP: Spring = Spring { response: 0.42, damping: 0.42 };

    // Solved in closed form: any dt is stable, a late frame never jumps.
    pub fn step(self, x: f32, v: f32, dt: f32) -> (f32, f32) {
        let (x, v, t) = (x as f64, v as f64, dt.max(0.0) as f64);
        let w = std::f64::consts::TAU / (self.response.max(0.001) as f64);
        let z = self.damping.max(0.0) as f64;
        let (x1, v1) = if (z - 1.0).abs() < 1e-4 {
            let e = (-w * t).exp();
            let c = v + w * x;
            ((x + c * t) * e, (v - w * c * t) * e)
        } else if z < 1.0 {
            let (a, b) = (z * w, w * (1.0 - z * z).sqrt());
            let (e, cos, sin) = ((-a * t).exp(), (b * t).cos(), (b * t).sin());
            (e * (x * cos + (v + a * x) / b * sin), e * (v * cos - (a * v + w * w * x) / b * sin))
        } else {
            let r = (z * z - 1.0).sqrt();
            let (r1, r2) = (-w * (z - r), -w * (z + r));
            let c2 = (v - r1 * x) / (r2 - r1);
            let c1 = x - c2;
            let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
            (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
        };
        (x1 as f32, v1 as f32)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Value {
    value: f32,
    velocity: f32,
    target: f32,
    spring: Spring,
    precision: f32,
}

impl Value {
    pub const fn new(v: f32, spring: Spring) -> Value {
        Value { value: v, velocity: 0.0, target: v, spring, precision: 0.001 }
    }

    pub const fn dip(v: f32, spring: Spring) -> Value {
        Value { value: v, velocity: 0.0, target: v, spring, precision: 0.01 }
    }

    pub const fn precise(v: f32, spring: Spring, precision: f32) -> Value {
        Value { value: v, velocity: 0.0, target: v, spring, precision }
    }

    pub fn get(&self) -> f32 {
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    pub fn set(&mut self, target: f32) {
        self.target = target;
    }

    pub fn set_with(&mut self, target: f32, spring: Spring) {
        self.target = target;
        self.spring = spring;
    }

    pub fn snap(&mut self, v: f32) {
        (self.value, self.target, self.velocity) = (v, v, 0.0);
    }

    pub fn kick(&mut self, velocity: f32) {
        self.velocity += velocity;
    }

    pub fn moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving() {
            return false;
        }
        let (x, v) = self.spring.step(self.value - self.target, self.velocity, dt);
        if x.abs() < self.precision && v.abs() < self.precision * 20.0 {
            self.snap(self.target);
            return false;
        }
        (self.value, self.velocity) = (self.target + x, v);
        true
    }
}

// When the frame being drawn will be shown: the next vblank, in seconds on the QPC clock.
pub fn frame_time() -> f64 {
    let r = refresh();
    if r.period > 0 { r.next as f64 / r.freq } else { r.now as f64 / r.freq }
}

struct Refresh {
    next: i64,
    period: i64,
    now: i64,
    freq: f64,
}

fn refresh() -> Refresh {
    let (mut freq, mut now) = (0i64, 0i64);
    unsafe {
        _ = QueryPerformanceFrequency(&mut freq);
        _ = QueryPerformanceCounter(&mut now);
    }
    let freq = freq.max(1) as f64;
    let mut info = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    if unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.is_ok() && info.qpcRefreshPeriod > 0 {
        let (vblank, period) = (info.qpcVBlank as i64, info.qpcRefreshPeriod as i64);
        // DWM may report the last vblank or the next one: step to the first one after now.
        let next = vblank + ((now - vblank).div_euclid(period) + 1) * period;
        if next - now <= period {
            return Refresh { next, period, now, freq };
        }
    }
    Refresh { next: now, period: 0, now, freq }
}

// Posts msg once per display frame, the next one only after frame_done: a slow frame skips a vblank.
pub struct Ticker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    hwnd: isize,
    msg: u32,
    running: AtomicBool,
    pending: AtomicBool,
    quit: AtomicBool,
    wake: isize,
}

impl Shared {
    fn signal(&self) {
        unsafe { _ = SetEvent(HANDLE(self.wake as _)) };
    }
}

impl Ticker {
    pub fn new(hwnd: HWND, msg: u32) -> Option<Ticker> {
        let wake = unsafe { CreateEventW(None, false, false, None) }.ok()?;
        let shared = Arc::new(Shared {
            hwnd: hwnd.0 as isize,
            msg,
            running: AtomicBool::new(false),
            pending: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            wake: wake.0 as isize,
        });
        let s = shared.clone();
        match std::thread::Builder::new().name("atelier-frames".into()).spawn(move || tick(&s)) {
            Ok(thread) => Some(Ticker { shared, thread: Some(thread) }),
            Err(_) => {
                unsafe { _ = CloseHandle(wake) };
                None
            }
        }
    }

    pub fn start(&self) {
        if !self.shared.running.swap(true, Ordering::AcqRel) {
            self.shared.signal();
        }
    }

    pub fn stop(&self) {
        self.shared.running.store(false, Ordering::Release);
    }

    pub fn running(&self) -> bool {
        self.shared.running.load(Ordering::Acquire)
    }

    pub fn frame_done(&self) {
        self.shared.pending.store(false, Ordering::Release);
        self.shared.signal();
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Release);
        self.shared.signal();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        unsafe { _ = CloseHandle(HANDLE(self.shared.wake as _)) };
    }
}

fn sleep_100ns(timer: Option<HANDLE>, ticks: i64) {
    if ticks <= 0 {
        return;
    }
    if let Some(t) = timer {
        let due = -ticks; // negative: relative time
        if unsafe { SetWaitableTimer(t, &due, 0, None, None, false) }.is_ok() {
            unsafe { WaitForSingleObject(t, 100) };
            return;
        }
    }
    std::thread::sleep(Duration::from_nanos(ticks as u64 * 100));
}

fn tick(s: &Shared) {
    unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let wake = HANDLE(s.wake as _);
    // A high-resolution timer, not DwmFlush: DWM stalls that when it thinks it is idle.
    let timer = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }.ok();
    let mut last = Instant::now();
    let mut posted_for = 0i64;
    loop {
        if s.quit.load(Ordering::Acquire) {
            break;
        }
        let running = s.running.load(Ordering::Acquire);
        if !running || s.pending.load(Ordering::Acquire) {
            unsafe { WaitForSingleObject(wake, if running { 50 } else { INFINITE }) };
            // A frame lost for 250 ms is given up, so frames never stop for good.
            if running && s.pending.load(Ordering::Acquire) && last.elapsed() > Duration::from_millis(250) {
                s.pending.store(false, Ordering::Release);
            }
            continue;
        }
        let r = refresh();
        if r.period > 0 {
            // Wake 0.3 ms after the next vblank: one frame per refresh, drawn early in its period.
            let target = if r.next == posted_for { r.next + r.period } else { r.next };
            let ticks = ((target - r.now) as f64 / r.freq * 1e7) as i64 + 3_000;
            sleep_100ns(timer, ticks.min(400_000));
            posted_for = target;
        } else {
            unsafe { _ = DwmFlush() };
        }
        let since = last.elapsed();
        if since < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(2) - since);
        }
        last = Instant::now();
        if s.running.load(Ordering::Acquire) && !s.quit.load(Ordering::Acquire) && !s.pending.swap(true, Ordering::AcqRel) {
            let posted = unsafe { PostMessageW(Some(HWND(s.hwnd as _)), s.msg, WPARAM(0), LPARAM(0)) };
            if posted.is_err() {
                s.pending.store(false, Ordering::Release);
            }
        }
    }
    if let Some(t) = timer {
        unsafe { _ = CloseHandle(t) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(mut v: Value, dt: f32) -> (Value, f32, f32) {
        let (mut t, mut peak) = (0.0, f32::MIN);
        while v.step(dt) {
            t += dt;
            peak = peak.max(v.get());
            assert!(t < 5.0, "never settled");
        }
        (v, t, peak)
    }

    #[test]
    fn critically_damped_never_overshoots() {
        let mut v = Value::dip(0.0, Spring { response: 0.4, damping: 1.0 });
        v.set(100.0);
        let (v, t, peak) = settle(v, 1.0 / 60.0);
        assert_eq!(v.get(), 100.0);
        assert!(peak <= 100.0 + 0.01, "overshot to {peak}");
        assert!(t > 0.2 && t < 1.5, "settled in {t}s");
    }

    #[test]
    fn underdamped_overshoots_a_little() {
        let mut v = Value::dip(0.0, Spring::APPEAR);
        v.set(100.0);
        let (_, _, peak) = settle(v, 1.0 / 60.0);
        assert!(peak > 100.5 && peak < 106.0, "peak {peak}");
    }

    #[test]
    fn frame_rate_does_not_change_the_motion() {
        let run = |hz: f32| {
            let mut v = Value::dip(0.0, Spring::LAYOUT);
            v.set(50.0);
            let steps = (0.25 * hz).round() as usize;
            for _ in 0..steps {
                v.step(1.0 / hz);
            }
            v.get()
        };
        assert!((run(60.0) - run(144.0)).abs() < 0.05);
        let mut a = Value::dip(0.0, Spring::HOVER);
        a.set(10.0);
        a.step(0.1);
        let mut b = Value::dip(0.0, Spring::HOVER);
        b.set(10.0);
        for _ in 0..10 {
            b.step(0.01);
        }
        assert!((a.get() - b.get()).abs() < 1e-3);
    }

    #[test]
    fn retarget_keeps_velocity() {
        let mut v = Value::dip(0.0, Spring::LAYOUT);
        v.set(100.0);
        for _ in 0..6 {
            v.step(1.0 / 60.0);
        }
        let speed = v.velocity();
        assert!(speed > 0.0);
        v.set(0.0);
        let before = v.get();
        v.step(1.0 / 60.0);
        assert!(v.get() > before, "reversed instantly");
        assert_eq!(v.velocity().signum(), speed.signum());
    }

    #[test]
    fn overdamped_and_huge_steps_are_stable() {
        let mut v = Value::new(0.0, Spring { response: 0.3, damping: 2.0 });
        v.set(1.0);
        let (_, _, peak) = settle(v, 1.0 / 60.0);
        assert!(peak <= 1.0 + 1e-3);
        let mut w = Value::new(0.0, Spring::HOP);
        w.set(1.0);
        w.step(10.0);
        assert!(!w.moving() && w.get() == 1.0);
    }

    #[test]
    fn kick_hops_and_comes_back() {
        let mut v = Value::dip(0.0, Spring::HOP);
        v.kick(-160.0);
        let mut low = 0.0f32;
        while v.step(1.0 / 120.0) {
            low = low.min(v.get());
        }
        assert!(low < -4.0 && low > -12.0, "hop height {low}");
        assert_eq!(v.get(), 0.0);
    }
}
