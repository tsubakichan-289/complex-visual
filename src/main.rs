use minifb::{InputCallback, Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use num_complex::Complex64;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WIDTH: usize = 800;
const HEIGHT: usize = 800;
const SCALE: usize = 2;
const RENDER_WIDTH: usize = WIDTH / SCALE;
const RENDER_HEIGHT: usize = HEIGHT / SCALE;
const IDLE_HIGH_RES_MS: u64 = 300;
const BASE_VIEW_SCALE: f32 = 1.0;
const VIEW_SCALE_MIN: f32 = 0.2;
const VIEW_SCALE_MAX: f32 = 2.5;
const ETA_TERMS: usize = 40;
const E_SERIES_TERMS: usize = 24;
const E2_TERMS: usize = 40;
const THETA_TERMS: usize = 40;
const FORD_MAX_Q_BASE: u32 = 14;
const FORD_MAX_Q_MAX: u32 = 200;
const FORD_P_RANGE: i32 = 4;
const FORD_LINE_PX: f32 = 1.0;
const FORD_MIN_RADIUS_PX: f32 = 0.55;
const ZETA_TERMS: usize = 80;
const TEXT_SCALE: i32 = 1;

fn main() {
    let mut window = Window::new(
        "Complex Visual: upper half-plane -> unit disk, f(z)=eta(tau)",
        WIDTH,
        HEIGHT,
        WindowOptions::default(),
    )
    .expect("failed to create window");

    let char_queue: Arc<Mutex<VecDeque<char>>> = Arc::new(Mutex::new(VecDeque::new()));
    window.set_input_callback(Box::new(CharCollector::new(char_queue.clone())));

    let mut render_buf = vec![0u32; RENDER_WIDTH * RENDER_HEIGHT];
    let mut buffer = vec![0u32; WIDTH * HEIGHT];
    let mut func = ModularFunc::Eta;
    let mut group = Sl2::identity();
    let mut dirty = true;
    let mut last_tau: Option<Complex64> = None;
    let mut last_input = Instant::now();
    let mut high_res = false;
    let mut view_scale = BASE_VIEW_SCALE;
    let mut expr_text = String::from("z");
    let mut expr = parse_expression(&expr_text).ok();
    let mut expr_error: Option<String> = None;
    let mut input_line = expr_text.clone();
    let mut cursor = input_line.len();
    let mut suggestions: Vec<String> = Vec::new();
    let mut input_started = false;
    let mut input_history: Vec<String> = Vec::new();
    let mut history_idx: Option<usize> = None;
    let mut history_draft: Option<String> = None;

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut input_moved = false;
        if window.get_mouse_down(MouseButton::Left) {
            if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Discard) {
                if let Some(tau) = mouse_to_tau(mx, my, view_scale) {
                    if let Some(prev) = last_tau {
                        let g = if let ModularFunc::Ford = func {
                            Sl2::from_tau(prev).inverse().left_mul(Sl2::from_tau(tau))
                        } else {
                            Sl2::from_tau(tau).inverse().left_mul(Sl2::from_tau(prev))
                        };
                        group = g.left_mul(group);
                        dirty = true;
                        input_moved = true;
                    }
                    last_tau = Some(tau);
                }
            }
        } else {
            last_tau = None;
        }

        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        let keys = window.get_keys_pressed(KeyRepeat::Yes);
        if !keys.is_empty() {
            for key in keys {
                match key {
                Key::F1 => {
                    func = ModularFunc::Eta;
                    dirty = true;
                    input_moved = true;
                    input_started = false;
                }
                Key::F2 => {
                    func = ModularFunc::E4;
                    dirty = true;
                    input_moved = true;
                    input_started = false;
                }
                Key::F3 => {
                    func = ModularFunc::E6;
                    dirty = true;
                    input_moved = true;
                    input_started = false;
                }
                Key::F4 => {
                    func = ModularFunc::J;
                    dirty = true;
                    input_moved = true;
                    input_started = false;
                }
                Key::F5 => {
                    func = ModularFunc::Ford;
                    dirty = true;
                    input_moved = true;
                    input_started = false;
                }
                    Key::F6 => {
                        func = ModularFunc::Custom;
                        dirty = true;
                        input_moved = true;
                        input_started = true;
                    }
                    Key::R if shift => {
                        group = Sl2::identity();
                        dirty = true;
                        input_moved = true;
                    }
                    Key::Left => {
                        if cursor > 0 {
                            cursor -= 1;
                            input_started = true;
                        }
                    }
                    Key::Right => {
                        if cursor < input_line.len() {
                            cursor += 1;
                            input_started = true;
                        }
                    }
                    Key::Up => {
                        if !input_history.is_empty() {
                            if history_idx.is_none() {
                                history_draft = Some(input_line.clone());
                                history_idx = Some(input_history.len() - 1);
                            } else if let Some(i) = history_idx {
                                history_idx = Some(i.saturating_sub(1));
                            }
                            if let Some(i) = history_idx {
                                input_line = input_history[i].clone();
                                cursor = input_line.len();
                                input_started = true;
                            }
                        }
                    }
                    Key::Down => {
                        if let Some(i) = history_idx {
                            if i + 1 < input_history.len() {
                                history_idx = Some(i + 1);
                                input_line = input_history[i + 1].clone();
                                cursor = input_line.len();
                            } else {
                                history_idx = None;
                                if let Some(draft) = history_draft.take() {
                                    input_line = draft;
                                }
                                cursor = input_line.len();
                            }
                            input_started = true;
                        }
                    }
                    Key::Backspace => {
                        if cursor > 0 {
                            let remove_pos = cursor - 1;
                            let removed = input_line.remove(remove_pos);
                            cursor -= 1;
                            if removed == '(' {
                                if cursor < input_line.len()
                                    && input_line.as_bytes()[cursor] == b')'
                                {
                                    input_line.remove(cursor);
                                }
                            }
                            input_started = true;
                        }
                    }
                    Key::Enter => {
                        let trimmed = input_line.trim();
                        if !trimmed.is_empty() {
                            expr_text = trimmed.to_string();
                            apply_expression(
                                &expr_text,
                                &mut expr,
                                &mut expr_error,
                                &mut func,
                                &mut dirty,
                                &mut input_moved,
                            );
                            if input_history.last().map(|s| s.as_str()) != Some(expr_text.as_str())
                            {
                                input_history.push(expr_text.clone());
                            }
                            history_idx = None;
                            history_draft = None;
                            input_started = true;
                        }
                    }
                    Key::Tab => {
                        if let Some((new_line, new_cursor)) =
                            complete_input(&input_line, cursor)
                        {
                            input_line = new_line;
                            cursor = new_cursor;
                            input_started = true;
                        }
                    }
                    _ => {}
                }
            }
            suggestions = suggest_funcs(&input_line, cursor);
        }

        while let Some(ch) = pop_char(&char_queue) {
            if ch.is_control() {
                continue;
            }
            if shift && ch == 'R' && window.is_key_down(Key::R) {
                continue;
            }
            if matches!(
                ch,
                'a'..='z'
                    | 'A'..='Z'
                    | '0'..='9'
                    | '.'
                    | '+'
                    | '-'
                    | '*'
                    | '/'
                    | '^'
                    | '('
                    | ')'
                    | ' '
            ) {
                if ch == '(' {
                    input_line.insert(cursor, '(');
                    cursor += 1;
                    input_line.insert(cursor, ')');
                    history_idx = None;
                    history_draft = None;
                    input_started = true;
                } else if ch == ')' {
                    if cursor < input_line.len() && input_line.as_bytes()[cursor] == b')' {
                        cursor += 1;
                    } else {
                        input_line.insert(cursor, ')');
                        cursor += 1;
                    }
                    history_idx = None;
                    history_draft = None;
                    input_started = true;
                } else {
                    input_line.insert(cursor, ch);
                    cursor += 1;
                    history_idx = None;
                    history_draft = None;
                    input_started = true;
                }
            }
            suggestions = suggest_funcs(&input_line, cursor);
        }

        if input_moved {
            last_input = Instant::now();
            if high_res {
                high_res = false;
                dirty = true;
            }
        } else if !high_res && last_input.elapsed() >= Duration::from_millis(IDLE_HIGH_RES_MS) {
            high_res = true;
            dirty = true;
        }

        if dirty {
            if high_res {
                render_scaled(
                    &mut buffer,
                    func,
                    expr.as_ref(),
                    group,
                    WIDTH,
                    HEIGHT,
                    -view_scale,
                    view_scale,
                    -view_scale,
                    view_scale,
                );
            } else {
                render_scaled(
                    &mut render_buf,
                    func,
                    expr.as_ref(),
                    group,
                    RENDER_WIDTH,
                    RENDER_HEIGHT,
                    -view_scale,
                    view_scale,
                    -view_scale,
                    view_scale,
                );
                upscale(&render_buf, &mut buffer);
            }
            dirty = false;
        }

        let mut frame = buffer.clone();
        let show_input = matches!(func, ModularFunc::Custom) || input_started;
        draw_overlay(
            &mut frame,
            func,
            view_scale,
            group,
            &input_line,
            expr_error.as_deref(),
            show_input,
            cursor,
            &suggestions,
        );
        window
            .update_with_buffer(&frame, WIDTH, HEIGHT)
            .expect("failed to update window");
    }
}

fn render_scaled(
    buffer: &mut [u32],
    func: ModularFunc,
    custom: Option<&Expr>,
    group: Sl2,
    width: usize,
    height: usize,
    re_min: f32,
    re_max: f32,
    im_min: f32,
    im_max: f32,
) {
    let w = width as f32;
    let h = height as f32;
    let re_span = re_max - re_min;
    let im_span = im_max - im_min;

    let (ford_circles, ford_eps) = if let ModularFunc::Ford = func {
        let px = (2.0 * re_span) / w.max(1.0);
        let min_radius = FORD_MIN_RADIUS_PX * px;
        let max_q = ((FORD_MAX_Q_BASE as f32) * (BASE_VIEW_SCALE / (re_span / 2.0)))
            .ceil()
            .clamp(FORD_MAX_Q_BASE as f32, FORD_MAX_Q_MAX as f32) as u32;
        (build_ford_circles(group, max_q, min_radius), FORD_LINE_PX * px)
    } else {
        (Vec::new(), 0.0)
    };

    for y in 0..height {
        let im = im_max - (y as f32 / (h - 1.0)) * im_span;
        for x in 0..width {
            let re = re_min + (x as f32 / (w - 1.0)) * re_span;

            let w_re = re;
            let w_im = im;
            let r2 = w_re * w_re + w_im * w_im;

            if r2 <= 1.0 {
                let (tau_re, tau_im) = inverse_cayley(w_re, w_im);
                let tau = Complex64::new(tau_re as f64, tau_im as f64);
                let tau2 = group.apply(tau);

                if tau2.im <= 0.0 {
                    buffer[y * width + x] = 0x000000;
                    continue;
                }

                if let ModularFunc::Ford = func {
                    let on_circle = is_on_ford_circle_disk(w_re, w_im, &ford_circles, ford_eps);
                    buffer[y * width + x] = if on_circle { 0xffffff } else { 0x000000 };
                } else {
                    let value = match func {
                        ModularFunc::Custom => custom
                            .map(|c| eval_expression(c, tau2))
                            .unwrap_or_else(|| Complex64::new(0.0, 0.0)),
                        _ => modular_value(func, tau2.re, tau2.im),
                    };

                    let mag = value.norm() as f32;
                    let arg = value.im.atan2(value.re) as f32;

                    let hue = (arg + std::f32::consts::PI) / (2.0 * std::f32::consts::PI);
                    let val = (-0.8 * mag).exp();
                    let sat = (1.0 - (mag - 1.0).abs()).clamp(0.0, 1.0);

                    let (r, g, b) = hsv_to_rgb(hue, sat, val.clamp(0.0, 1.0));
                    buffer[y * width + x] = pack_rgb(r, g, b);
                }
            } else {
                buffer[y * width + x] = 0x000000;
            }
        }
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn build_ford_circles(group: Sl2, max_q: u32, min_radius: f32) -> Vec<(f32, f32, f32)> {
    let mut circles = Vec::new();
    for q in 1..=max_q {
        let r = 1.0 / (2.0 * (q as f64) * (q as f64));
        let cy = r;
        let p_limit = FORD_P_RANGE * q as i32;
        for p in -p_limit..=p_limit {
            let ap = p.abs() as u32;
            if gcd(ap, q) != 1 {
                continue;
            }
            let cx = (p as f64) / (q as f64);
            let c = Complex64::new(cx, cy);
            let p1 = Complex64::new(cx + r, cy);
            let p2 = Complex64::new(cx, cy + r);

            let c2 = cayley_complex(group.apply(c));
            let p1_2 = cayley_complex(group.apply(p1));
            let p2_2 = cayley_complex(group.apply(p2));

            if let Some((ccx, ccy, cr)) =
                circle_from_three(c2, p1_2, p2_2)
            {
                let cr_f = cr as f32;
                if cr_f >= min_radius {
                    circles.push((ccx as f32, ccy as f32, cr_f));
                }
            }
        }
    }
    circles
}

fn cayley_complex(tau: Complex64) -> Complex64 {
    let i = Complex64::new(0.0, 1.0);
    (tau - i) / (tau + i)
}

fn circle_from_three(a: Complex64, b: Complex64, c: Complex64) -> Option<(f64, f64, f64)> {
    let ax = a.re;
    let ay = a.im;
    let bx = b.re;
    let by = b.im;
    let cx = c.re;
    let cy = c.im;

    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d.abs() < 1e-12 {
        return None;
    }

    let ax2ay2 = ax * ax + ay * ay;
    let bx2by2 = bx * bx + by * by;
    let cx2cy2 = cx * cx + cy * cy;

    let ux = (ax2ay2 * (by - cy) + bx2by2 * (cy - ay) + cx2cy2 * (ay - by)) / d;
    let uy = (ax2ay2 * (cx - bx) + bx2by2 * (ax - cx) + cx2cy2 * (bx - ax)) / d;
    let r = ((ux - ax).powi(2) + (uy - ay).powi(2)).sqrt();
    Some((ux, uy, r))
}

fn is_on_ford_circle_disk(x: f32, y: f32, circles: &[(f32, f32, f32)], eps: f32) -> bool {
    for &(cx, cy, r) in circles {
        let dx = x - cx;
        let dy = y - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if (dist - r).abs() <= eps {
            return true;
        }
    }
    false
}

fn upscale(src: &[u32], dst: &mut [u32]) {
    for y in 0..RENDER_HEIGHT {
        for x in 0..RENDER_WIDTH {
            let color = src[y * RENDER_WIDTH + x];
            let dx = x * SCALE;
            let dy = y * SCALE;
            for oy in 0..SCALE {
                let row = (dy + oy) * WIDTH;
                for ox in 0..SCALE {
                    dst[row + dx + ox] = color;
                }
            }
        }
    }
}

fn inverse_cayley(w_re: f32, w_im: f32) -> (f32, f32) {
    // z = i * (1 + w) / (1 - w), mapping unit disk -> upper half-plane
    let a_re = 1.0 + w_re;
    let a_im = w_im;
    let b_re = 1.0 - w_re;
    let b_im = -w_im;
    let denom = b_re * b_re + b_im * b_im;

    let div_re = (a_re * b_re + a_im * b_im) / denom;
    let div_im = (a_im * b_re - a_re * b_im) / denom;

    let z_re = -div_im;
    let z_im = div_re;
    (z_re, z_im)
}

#[derive(Copy, Clone)]
enum ModularFunc {
    Eta,
    E4,
    E6,
    J,
    Ford,
    Custom,
}

fn modular_value(func: ModularFunc, tau_re: f64, tau_im: f64) -> Complex64 {
    match func {
        ModularFunc::Eta => dedekind_eta(tau_re, tau_im, ETA_TERMS),
        ModularFunc::E4 => eisenstein_series(4, tau_re, tau_im, E_SERIES_TERMS),
        ModularFunc::E6 => eisenstein_series(6, tau_re, tau_im, E_SERIES_TERMS),
        ModularFunc::J => {
            let e4 = eisenstein_series(4, tau_re, tau_im, E_SERIES_TERMS);
            let e6 = eisenstein_series(6, tau_re, tau_im, E_SERIES_TERMS);
            let delta = (e4 * e4 * e4 - e6 * e6) / 1728.0;
            e4 * e4 * e4 / delta
        }
        ModularFunc::Ford => Complex64::new(0.0, 0.0),
        ModularFunc::Custom => Complex64::new(0.0, 0.0),
    }
}

#[derive(Copy, Clone)]
struct Sl2 {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Sl2 {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
        }
    }

    fn s() -> Self {
        Self {
            a: 0.0,
            b: -1.0,
            c: 1.0,
            d: 0.0,
        }
    }

    fn t() -> Self {
        Self {
            a: 1.0,
            b: 1.0,
            c: 0.0,
            d: 1.0,
        }
    }

    fn from_tau(tau: Complex64) -> Self {
        let y = tau.im;
        if y <= 0.0 {
            return Self::identity();
        }
        let s = y.sqrt();
        Self {
            a: s,
            b: tau.re / s,
            c: 0.0,
            d: 1.0 / s,
        }
    }

    fn rotation(theta: f64) -> Self {
        let (s, c) = theta.sin_cos();
        Self {
            a: c,
            b: -s,
            c: s,
            d: c,
        }
    }

    fn translation(t: f64) -> Self {
        Self {
            a: 1.0,
            b: t,
            c: 0.0,
            d: 1.0,
        }
    }

    fn left_mul(self, other: Self) -> Self {
        Self {
            a: other.a * self.a + other.b * self.c,
            b: other.a * self.b + other.b * self.d,
            c: other.c * self.a + other.d * self.c,
            d: other.c * self.b + other.d * self.d,
        }
    }

    fn inverse(self) -> Self {
        Self {
            a: self.d,
            b: -self.b,
            c: -self.c,
            d: self.a,
        }
    }

    fn apply(self, tau: Complex64) -> Complex64 {
        (Complex64::new(self.a, 0.0) * tau + self.b)
            / (Complex64::new(self.c, 0.0) * tau + self.d)
    }
}

fn dedekind_eta(tau_re: f64, tau_im: f64, terms: usize) -> Complex64 {
    let tau = Complex64::new(tau_re, tau_im);
    let two_pi_i = Complex64::new(0.0, 2.0 * std::f64::consts::PI);
    let q = (two_pi_i * tau).exp();

    let q_pow = (q.ln() / 24.0).exp();
    let mut prod = Complex64::new(1.0, 0.0);
    let mut qn = q;
    for _ in 1..=terms {
        prod *= Complex64::new(1.0, 0.0) - qn;
        qn *= q;
    }
    q_pow * prod
}

fn eisenstein_series(k: u32, tau_re: f64, tau_im: f64, terms: usize) -> Complex64 {
    let tau = Complex64::new(tau_re, tau_im);
    let two_pi_i = Complex64::new(0.0, 2.0 * std::f64::consts::PI);
    let q = (two_pi_i * tau).exp();
    let mut sum = Complex64::new(1.0, 0.0);

    let mut qn = q;
    for n in 1..=terms {
        let sigma = sigma_k(n as u32, k - 1) as f64;
        sum += Complex64::new(2.0 * sigma, 0.0) * qn;
        qn *= q;
    }
    sum
}

fn sigma_k(n: u32, k: u32) -> u64 {
    let mut acc = 0u64;
    let mut d = 1u32;
    while d * d <= n {
        if n % d == 0 {
            acc += (d as u64).pow(k);
            let other = n / d;
            if other != d {
                acc += (other as u64).pow(k);
            }
        }
        d += 1;
    }
    acc
}

fn mouse_to_tau(mx: f32, my: f32, view_scale: f32) -> Option<Complex64> {
    let w = WIDTH as f32;
    let h = HEIGHT as f32;
    let re_min = -view_scale;
    let re_max = view_scale;
    let im_min = -view_scale;
    let im_max = view_scale;
    let re_span = re_max - re_min;
    let im_span = im_max - im_min;

    let w_re = re_min + (mx / (w - 1.0)) * re_span;
    let w_im = im_max - (my / (h - 1.0)) * im_span;
    let r2 = w_re * w_re + w_im * w_im;
    if r2 > 1.0 {
        return None;
    }

    let (tau_re, tau_im) = inverse_cayley(w_re, w_im);
    if tau_im <= 0.0 {
        return None;
    }
    Some(Complex64::new(tau_re as f64, tau_im as f64))
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = (h % 1.0 + 1.0) % 1.0;
    let c = v * s;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());

    let (r1, g1, b1) = if (0.0..1.0).contains(&hp) {
        (c, x, 0.0)
    } else if (1.0..2.0).contains(&hp) {
        (x, c, 0.0)
    } else if (2.0..3.0).contains(&hp) {
        (0.0, c, x)
    } else if (3.0..4.0).contains(&hp) {
        (0.0, x, c)
    } else if (4.0..5.0).contains(&hp) {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    let m = v - c;
    (r1 + m, g1 + m, b1 + m)
}

fn pack_rgb(r: f32, g: f32, b: f32) -> u32 {
    let r = (r * 255.0).clamp(0.0, 255.0) as u32;
    let g = (g * 255.0).clamp(0.0, 255.0) as u32;
    let b = (b * 255.0).clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

struct CharCollector {
    queue: Arc<Mutex<VecDeque<char>>>,
}

impl CharCollector {
    fn new(queue: Arc<Mutex<VecDeque<char>>>) -> Self {
        Self { queue }
    }
}

impl InputCallback for CharCollector {
    fn add_char(&mut self, uni_char: u32) {
        if let Some(ch) = char::from_u32(uni_char) {
            if let Ok(mut q) = self.queue.lock() {
                q.push_back(ch);
            }
        }
    }
}

fn pop_char(queue: &Arc<Mutex<VecDeque<char>>>) -> Option<char> {
    queue.lock().ok().and_then(|mut q| q.pop_front())
}

fn suggest_funcs(input: &str, cursor: usize) -> Vec<String> {
    let token = trailing_ident(&input[..cursor.min(input.len())]);
    if token.is_empty() {
        return Vec::new();
    }
    let funcs = [
        "sin", "cos", "tan", "exp", "log", "sqrt", "sinh", "cosh", "tanh", "asin", "acos",
        "atan", "conj", "gamma", "zeta", "eta", "j", "e2", "e4", "e6", "lambda", "theta2",
        "theta3", "theta4", "abs", "arg", "re", "im",
    ];
    let mut out: Vec<String> = funcs
        .iter()
        .filter(|f| f.starts_with(&token))
        .map(|s| (*s).to_string())
        .collect();
    out.sort();
    out
}

fn trailing_ident(input: &str) -> String {
    let mut chars = input.chars().rev();
    let mut buf = String::new();
    while let Some(c) = chars.next() {
        if c.is_ascii_alphanumeric() {
            buf.push(c.to_ascii_lowercase());
        } else {
            break;
        }
    }
    buf.chars().rev().collect()
}

fn complete_input(line: &str, cursor: usize) -> Option<(String, usize)> {
    let head = &line[..cursor.min(line.len())];
    let token = trailing_ident(head);
    if token.is_empty() {
        return None;
    }
    let funcs = suggest_funcs(line, cursor);
    if funcs.is_empty() {
        return None;
    }
    let common = common_prefix(&funcs);
    if common.len() > token.len() {
        let mut out = line.to_string();
        let start = cursor - token.len();
        out.replace_range(start..cursor, &common);
        return Some((out, start + common.len()));
    }
    if funcs.len() == 1 {
        let mut out = line.to_string();
        let start = cursor - token.len();
        out.replace_range(start..cursor, &funcs[0]);
        return Some((out, start + funcs[0].len()));
    }
    None
}

fn common_prefix(items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut prefix = items[0].clone();
    for s in items.iter().skip(1) {
        let mut new_len = 0usize;
        for (a, b) in prefix.bytes().zip(s.bytes()) {
            if a == b {
                new_len += 1;
            } else {
                break;
            }
        }
        prefix.truncate(new_len);
        if prefix.is_empty() {
            break;
        }
    }
    prefix
}

fn enclosing_paren_pair(bytes: &[u8], cursor: usize) -> Option<(usize, usize)> {
    let mut left: Option<usize> = None;
    let mut depth = 0i32;
    let mut i = cursor.min(bytes.len());
    while i > 0 {
        i -= 1;
        match bytes[i] {
            b')' => depth += 1,
            b'(' => {
                if depth == 0 {
                    left = Some(i);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let left = left?;

    let mut right: Option<usize> = None;
    let mut depth2 = 0i32;
    let mut j = cursor.min(bytes.len());
    while j < bytes.len() {
        match bytes[j] {
            b'(' => depth2 += 1,
            b')' => {
                if depth2 == 0 {
                    right = Some(j);
                    break;
                }
                depth2 -= 1;
            }
            _ => {}
        }
        j += 1;
    }
    right.map(|r| (left, r))
}

fn truncate_with_cursor(input: &str, cursor: usize, max_len: usize) -> (String, usize) {
    if input.len() <= max_len {
        return (input.to_string(), cursor.min(input.len()));
    }
    let keep = max_len.saturating_sub(3);
    let start = input.len().saturating_sub(keep);
    let shown = format!("...{}", &input[start..]);
    let cur = if cursor < start {
        3
    } else {
        3 + (cursor - start)
    };
    let len = shown.len();
    (shown, cur.min(len))
}

fn draw_colored_input_line(
    buffer: &mut [u32],
    x: i32,
    y: i32,
    full: &str,
    cursor: usize,
    shown: &str,
) {
    const FUNC: u32 = 0x00c0c0;
    const PAREN: u32 = 0xffd24a;
    const CONST: u32 = 0xff66cc;
    const VAR: u32 = 0x66ff66;
    const TEXT: u32 = 0xffffff;
    const HI_BG: u32 = 0x3344aa;

    let funcs = [
        "sin", "cos", "tan", "exp", "log", "sqrt", "sinh", "cosh", "tanh", "asin", "acos",
        "atan", "conj", "gamma", "zeta", "eta", "j", "e2", "e4", "e6", "lambda", "theta2",
        "theta3", "theta4", "abs", "arg", "re", "im",
    ];
    let consts = ["i", "pi", "e"];

    let pair = enclosing_paren_pair(full.as_bytes(), cursor);
    let offset = if full.len() > shown.len() {
        full.len().saturating_sub(shown.len().saturating_sub(3))
    } else {
        0
    };

    let mut i = 0usize;
    let bytes = shown.as_bytes();
    while i < bytes.len() {
        let c = bytes[i] as char;
        let global = offset + i;
        let highlight = match pair {
            Some((l, r)) => global == l || global == r,
            None => false,
        };

        if c.is_ascii_alphabetic() {
            let start = i;
            let mut end = i + 1;
            while end < bytes.len() && (bytes[end] as char).is_ascii_alphanumeric() {
                end += 1;
            }
            let ident = &shown[start..end];
            let ident_l = ident.to_lowercase();
            let color = if funcs.contains(&ident_l.as_str()) {
                FUNC
            } else if consts.contains(&ident_l.as_str()) {
                CONST
            } else if ident_l == "z" {
                VAR
            } else {
                TEXT
            };
            draw_text(buffer, x + (start as i32) * 6 * TEXT_SCALE, y, color, ident);
            i = end;
        } else if c == '(' || c == ')' {
            if highlight {
                fill_rect_masked(
                    buffer,
                    x + (i as i32) * 6 * TEXT_SCALE,
                    y - 2,
                    6 * TEXT_SCALE,
                    9 * TEXT_SCALE,
                    HI_BG,
                );
            }
            draw_text(
                buffer,
                x + (i as i32) * 6 * TEXT_SCALE,
                y,
                PAREN,
                &c.to_string(),
            );
            i += 1;
        } else {
            draw_text(
                buffer,
                x + (i as i32) * 6 * TEXT_SCALE,
                y,
                TEXT,
                &c.to_string(),
            );
            i += 1;
        }
    }
}

fn draw_cursor(buffer: &mut [u32], x: i32, y: i32, cursor: usize) {
    let cx = x + (cursor as i32) * 6 * TEXT_SCALE;
    for dy in 0..(8 * TEXT_SCALE) {
        let px = cx;
        let py = y + dy;
        if px >= 0 && py >= 0 && px < WIDTH as i32 && py < HEIGHT as i32 {
            buffer[py as usize * WIDTH + px as usize] = 0xffffff;
        }
    }
}



fn apply_expression(
    expr_text: &str,
    expr: &mut Option<Expr>,
    expr_error: &mut Option<String>,
    func: &mut ModularFunc,
    dirty: &mut bool,
    input_moved: &mut bool,
) {
    match parse_expression(expr_text) {
        Ok(p) => {
            *expr = Some(p);
            *expr_error = None;
            *func = ModularFunc::Custom;
            *dirty = true;
            *input_moved = true;
        }
        Err(e) => {
            *expr_error = Some(e);
        }
    }
}

fn draw_overlay(
    buffer: &mut [u32],
    func: ModularFunc,
    view_scale: f32,
    group: Sl2,
    expr_text: &str,
    expr_error: Option<&str>,
    show_input: bool,
    cursor: usize,
    suggestions: &[String],
) {
    let bg = 0x101010;
    let fg = 0xffffff;
    fill_rect_masked(buffer, 0, 0, 360, 52, bg);
    let mut y = 6;
    draw_text(
        buffer,
        8,
        y,
        fg,
        &format!("func: {}", func_name(func)),
    );
    y += 14;
    draw_text(
        buffer,
        8,
        y,
        fg,
        &format!("zoom: {:.3}", view_scale),
    );
    y += 14;
    draw_text(
        buffer,
        8,
        y,
        fg,
        &format!("SL2: [{:.3} {:.3}; {:.3} {:.3}]", group.a, group.b, group.c, group.d),
    );

    if show_input {
        let box_w = 520;
        let box_h = 64;
        let box_y = HEIGHT as i32 - box_h - 6;
        fill_rect_masked(buffer, 0, box_y, box_w, box_h, bg);
        let label = "input> ";
        draw_text(buffer, 8, box_y + 8, fg, label);
        let (shown, shown_cursor) = truncate_with_cursor(expr_text, cursor, 60);
        draw_colored_input_line(
            buffer,
            8 + (label.len() as i32) * 6 * TEXT_SCALE,
            box_y + 8,
            expr_text,
            cursor,
            &shown,
        );
        draw_cursor(
            buffer,
            8 + (label.len() as i32) * 6 * TEXT_SCALE,
            box_y + 8,
            shown_cursor,
        );
        if !suggestions.is_empty() {
            let mut s = String::new();
            for (i, item) in suggestions.iter().take(5).enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                s.push_str(item);
            }
            let cursor_x =
                8 + (label.len() as i32) * 6 * TEXT_SCALE + (shown_cursor as i32) * 6 * TEXT_SCALE;
            let sug_w = (s.len() as i32) * 6 * TEXT_SCALE + 8;
            let sug_x = (cursor_x - sug_w / 2).clamp(0, WIDTH as i32 - sug_w);
            let sug_y = box_y - (12 * TEXT_SCALE);
            fill_rect_masked(buffer, sug_x, sug_y, sug_w, 10 * TEXT_SCALE, bg);
            draw_text(buffer, sug_x + 4, sug_y + 2, 0xcccccc, &s);
        }
        if let Some(err) = expr_error {
            let mut e = err.replace('\t', " ");
            if e.len() > 60 {
                e = format!("...{}", &e[e.len() - 60..]);
            }
            draw_text(buffer, 8, box_y + 36, 0xff6666, &e);
        }
    }
}

fn func_name(func: ModularFunc) -> &'static str {
    match func {
        ModularFunc::Eta => "eta(tau)",
        ModularFunc::E4 => "E4(tau)",
        ModularFunc::E6 => "E6(tau)",
        ModularFunc::J => "j(tau)",
        ModularFunc::Ford => "Ford circles",
        ModularFunc::Custom => "custom",
    }
}

fn fill_rect_masked(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
    for yy in y.max(0)..(y + h).min(HEIGHT as i32) {
        let row = yy as usize * WIDTH;
        for xx in x.max(0)..(x + w).min(WIDTH as i32) {
            let idx = row + xx as usize;
            if buffer[idx] == 0x000000 {
                buffer[idx] = color;
            }
        }
    }
}

fn draw_text(buffer: &mut [u32], x: i32, y: i32, color: u32, text: &str) {
    let mut cursor = x;
    for ch in text.chars() {
        if ch == '\n' {
            cursor = x;
            continue;
        }
        draw_char_masked(buffer, cursor, y, color, ch);
        cursor += 6 * TEXT_SCALE;
    }
}

fn draw_char_masked(buffer: &mut [u32], x: i32, y: i32, color: u32, ch: char) {
    let glyph = font5x7(ch);
    for (row, bits) in glyph.iter().enumerate() {
        for col in 0..5 {
            if (bits >> (4 - col)) & 1 == 1 {
                for sy in 0..TEXT_SCALE {
                    for sx in 0..TEXT_SCALE {
                        let px = x + col as i32 * TEXT_SCALE + sx;
                        let py = y + row as i32 * TEXT_SCALE + sy;
                        if px >= 0 && py >= 0 && px < WIDTH as i32 && py < HEIGHT as i32 {
                            let idx = py as usize * WIDTH + px as usize;
                            if buffer[idx] == 0x000000 || buffer[idx] == 0x101010 {
                                buffer[idx] = color;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn font5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'a' => [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
        'b' => [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b11110],
        'c' => [0b00000, 0b00000, 0b01110, 0b10001, 0b10000, 0b10001, 0b01110],
        'd' => [0b00001, 0b00001, 0b01101, 0b10011, 0b10001, 0b10001, 0b01111],
        'e' => [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110],
        'f' => [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000],
        'g' => [0b00000, 0b00000, 0b01111, 0b10001, 0b01111, 0b00001, 0b11110],
        'h' => [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001],
        'j' => [0b00011, 0b00001, 0b00001, 0b00001, 0b10001, 0b10001, 0b01110],
        'l' => [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'i' => [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110],
        'm' => [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10101, 0b10101],
        'n' => [0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001],
        'o' => [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'p' => [0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
        'r' => [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000],
        's' => [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110],
        't' => [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110],
        'u' => [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101],
        'z' => [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b00110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00110],
        ']' => [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01100],
        ';' => [0b00000, 0b00000, 0b00000, 0b00110, 0b00110, 0b00100, 0b01000],
        ':' => [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00110, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '*' => [0b00000, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0b00000],
        '/' => [0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b00000, 0b00000],
        '^' => [0b00100, 0b01010, 0b10001, 0b00000, 0b00000, 0b00000, 0b00000],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '@' => [0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110],
        '#' => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000],
        '$' => [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100],
        '%' => [0b11001, 0b11010, 0b00100, 0b01000, 0b10110, 0b00110, 0b00000],
        '&' => [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101],
        '?' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100],
        '<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        '>' => [0b10000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b10000],
        '{' => [0b00110, 0b00100, 0b00100, 0b01000, 0b00100, 0b00100, 0b00110],
        '}' => [0b01100, 0b00100, 0b00100, 0b00010, 0b00100, 0b00100, 0b01100],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '\\' => [0b10000, 0b01000, 0b00100, 0b00010, 0b00001, 0b00000, 0b00000],
        '>' => [0b10000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b10000],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b11100],
        ' ' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        _ => [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00110, 0b00000],
    }
}

#[derive(Clone)]
struct Expr {
    rpn: Vec<Rpn>,
}

#[derive(Clone, Copy)]
enum Rpn {
    Num(f64),
    Const(Complex64),
    Var,
    Op(Op),
    Func(Func),
}

#[derive(Clone, Copy)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Neg,
}

#[derive(Clone, Copy)]
enum Func {
    Sin,
    Cos,
    Tan,
    Exp,
    Log,
    Sqrt,
    Sinh,
    Cosh,
    Tanh,
    Asin,
    Acos,
    Atan,
    Conj,
    Gamma,
    Zeta,
    Eta,
    J,
    E2,
    E4,
    E6,
    Lambda,
    Theta2,
    Theta3,
    Theta4,
    Abs,
    Arg,
    Re,
    Im,
}

fn parse_expression(input: &str) -> Result<Expr, String> {
    let tokens = tokenize(input)?;
    to_rpn(&tokens).map(|rpn| Expr { rpn })
}

#[derive(Clone)]
enum Tok {
    Num(f64),
    Const(Complex64),
    Var,
    Op(char),
    LParen,
    RParen,
    Func(Func),
}

fn tokenize(input: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = input.chars().peekable();
    let mut prev_is_op = true;
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() || c == '.' {
                    s.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            let v: f64 = s.parse().map_err(|_| "number parse error".to_string())?;
            out.push(Tok::Num(v));
            prev_is_op = false;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_alphanumeric() {
                    s.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            let s = s.to_lowercase();
            match s.as_str() {
                "z" => out.push(Tok::Var),
                "i" => out.push(Tok::Const(Complex64::new(0.0, 1.0))),
                "pi" => out.push(Tok::Const(Complex64::new(std::f64::consts::PI, 0.0))),
                "e" => out.push(Tok::Const(Complex64::new(std::f64::consts::E, 0.0))),
                "sin" => out.push(Tok::Func(Func::Sin)),
                "cos" => out.push(Tok::Func(Func::Cos)),
                "tan" => out.push(Tok::Func(Func::Tan)),
                "exp" => out.push(Tok::Func(Func::Exp)),
                "log" => out.push(Tok::Func(Func::Log)),
                "sqrt" => out.push(Tok::Func(Func::Sqrt)),
                "sinh" => out.push(Tok::Func(Func::Sinh)),
                "cosh" => out.push(Tok::Func(Func::Cosh)),
                "tanh" => out.push(Tok::Func(Func::Tanh)),
                "asin" => out.push(Tok::Func(Func::Asin)),
                "acos" => out.push(Tok::Func(Func::Acos)),
                "atan" => out.push(Tok::Func(Func::Atan)),
                "conj" => out.push(Tok::Func(Func::Conj)),
                "gamma" => out.push(Tok::Func(Func::Gamma)),
                "zeta" => out.push(Tok::Func(Func::Zeta)),
                "eta" => out.push(Tok::Func(Func::Eta)),
                "j" => out.push(Tok::Func(Func::J)),
                "e2" => out.push(Tok::Func(Func::E2)),
                "e4" => out.push(Tok::Func(Func::E4)),
                "e6" => out.push(Tok::Func(Func::E6)),
                "lambda" => out.push(Tok::Func(Func::Lambda)),
                "theta2" => out.push(Tok::Func(Func::Theta2)),
                "theta3" => out.push(Tok::Func(Func::Theta3)),
                "theta4" => out.push(Tok::Func(Func::Theta4)),
                "abs" => out.push(Tok::Func(Func::Abs)),
                "arg" => out.push(Tok::Func(Func::Arg)),
                "re" => out.push(Tok::Func(Func::Re)),
                "im" => out.push(Tok::Func(Func::Im)),
                _ => return Err(format!("unknown ident: {}", s)),
            }
            prev_is_op = false;
            continue;
        }
        match ch {
            '(' => {
                out.push(Tok::LParen);
                prev_is_op = true;
                chars.next();
            }
            ')' => {
                out.push(Tok::RParen);
                prev_is_op = false;
                chars.next();
            }
            '+' | '*' | '/' | '^' => {
                out.push(Tok::Op(ch));
                prev_is_op = true;
                chars.next();
            }
            '-' => {
                if prev_is_op {
                    out.push(Tok::Op('~'));
                } else {
                    out.push(Tok::Op('-'));
                }
                prev_is_op = true;
                chars.next();
            }
            _ => return Err(format!("unexpected char: {}", ch)),
        }
    }
    Ok(out)
}

fn to_rpn(tokens: &[Tok]) -> Result<Vec<Rpn>, String> {
    let mut output = Vec::new();
    let mut stack: Vec<Tok> = Vec::new();
    for t in tokens.iter() {
        match t {
            Tok::Num(v) => output.push(Rpn::Num(*v)),
            Tok::Const(c) => output.push(Rpn::Const(*c)),
            Tok::Var => output.push(Rpn::Var),
            Tok::Func(f) => stack.push(Tok::Func(*f)),
            Tok::Op(op) => {
                let (p1, r1) = op_info(*op);
                while let Some(top) = stack.last() {
                    if let Tok::Op(op2) = top {
                        let (p2, _r2) = op_info(*op2);
                        if (r1 == Assoc::Left && p1 <= p2) || (r1 == Assoc::Right && p1 < p2)
                        {
                            let Tok::Op(pop) = stack.pop().unwrap() else { break };
                            output.push(Rpn::Op(op_to_enum(pop)));
                            continue;
                        }
                    } else if let Tok::Func(f) = top {
                        let f = *f;
                        stack.pop();
                        output.push(Rpn::Func(f));
                        continue;
                    }
                    break;
                }
                stack.push(Tok::Op(*op));
            }
            Tok::LParen => stack.push(Tok::LParen),
            Tok::RParen => {
                while let Some(top) = stack.pop() {
                    match top {
                        Tok::LParen => {
                            if let Some(Tok::Func(f)) = stack.last() {
                                let f = *f;
                                stack.pop();
                                output.push(Rpn::Func(f));
                            }
                            break;
                        }
                        Tok::Op(op) => output.push(Rpn::Op(op_to_enum(op))),
                        Tok::Func(f) => output.push(Rpn::Func(f)),
                        _ => {}
                    }
                }
            }
        }
    }
    while let Some(top) = stack.pop() {
        match top {
            Tok::Op(op) => output.push(Rpn::Op(op_to_enum(op))),
            Tok::Func(f) => output.push(Rpn::Func(f)),
            _ => {}
        }
    }
    Ok(output)
}

#[derive(Clone, Copy, PartialEq)]
enum Assoc {
    Left,
    Right,
}

fn op_info(op: char) -> (i32, Assoc) {
    match op {
        '+' | '-' => (1, Assoc::Left),
        '*' | '/' => (2, Assoc::Left),
        '^' => (3, Assoc::Right),
        '~' => (4, Assoc::Right),
        _ => (0, Assoc::Left),
    }
}

fn op_to_enum(op: char) -> Op {
    match op {
        '+' => Op::Add,
        '-' => Op::Sub,
        '*' => Op::Mul,
        '/' => Op::Div,
        '^' => Op::Pow,
        '~' => Op::Neg,
        _ => Op::Add,
    }
}

fn eval_expression(expr: &Expr, z: Complex64) -> Complex64 {
    let mut stack: Vec<Complex64> = Vec::new();
    for t in expr.rpn.iter() {
        match *t {
            Rpn::Num(v) => stack.push(Complex64::new(v, 0.0)),
            Rpn::Const(c) => stack.push(c),
            Rpn::Var => stack.push(z),
            Rpn::Op(op) => match op {
                Op::Add => bin_op(&mut stack, |a, b| a + b),
                Op::Sub => bin_op(&mut stack, |a, b| a - b),
                Op::Mul => bin_op(&mut stack, |a, b| a * b),
                Op::Div => bin_op(&mut stack, |a, b| a / b),
                Op::Pow => bin_op(&mut stack, |a, b| a.powc(b)),
                Op::Neg => {
                    if let Some(a) = stack.pop() {
                        stack.push(-a);
                    }
                }
            },
            Rpn::Func(f) => {
                if let Some(a) = stack.pop() {
                    let v = match f {
                        Func::Sin => a.sin(),
                        Func::Cos => a.cos(),
                        Func::Tan => a.tan(),
                        Func::Exp => a.exp(),
                        Func::Log => a.ln(),
                        Func::Sqrt => a.sqrt(),
                        Func::Sinh => a.sinh(),
                        Func::Cosh => a.cosh(),
                        Func::Tanh => a.tanh(),
                        Func::Asin => a.asin(),
                        Func::Acos => a.acos(),
                        Func::Atan => a.atan(),
                        Func::Conj => a.conj(),
                        Func::Gamma => gamma_lanczos(a),
                        Func::Zeta => zeta_eta(a, ZETA_TERMS),
                        Func::Eta => dedekind_eta(a.re, a.im, ETA_TERMS),
                        Func::J => modular_j(a),
                        Func::E2 => eisenstein_e2(a, E2_TERMS),
                        Func::E4 => eisenstein_series(4, a.re, a.im, E_SERIES_TERMS),
                        Func::E6 => eisenstein_series(6, a.re, a.im, E_SERIES_TERMS),
                        Func::Lambda => modular_lambda(a),
                        Func::Theta2 => theta2(a, THETA_TERMS),
                        Func::Theta3 => theta3(a, THETA_TERMS),
                        Func::Theta4 => theta4(a, THETA_TERMS),
                        Func::Abs => Complex64::new(a.norm(), 0.0),
                        Func::Arg => Complex64::new(a.im.atan2(a.re), 0.0),
                        Func::Re => Complex64::new(a.re, 0.0),
                        Func::Im => Complex64::new(a.im, 0.0),
                    };
                    stack.push(v);
                }
            }
        }
    }
    stack.pop().unwrap_or_else(|| Complex64::new(0.0, 0.0))
}

fn bin_op(stack: &mut Vec<Complex64>, f: impl Fn(Complex64, Complex64) -> Complex64) {
    if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
        stack.push(f(a, b));
    }
}

fn gamma_lanczos(z: Complex64) -> Complex64 {
    // Lanczos approximation, g=7, n=9
    let p: [f64; 9] = [
        0.99999999999980993,
        676.5203681218851,
        -1259.1392167224028,
        771.32342877765313,
        -176.61502916214059,
        12.507343278686905,
        -0.13857109526572012,
        9.9843695780195716e-6,
        1.5056327351493116e-7,
    ];

    if z.re < 0.5 {
        let pi = std::f64::consts::PI;
        return Complex64::new(pi, 0.0) / ((Complex64::new(pi, 0.0) * z).sin() * gamma_lanczos(Complex64::new(1.0, 0.0) - z));
    }

    let z1 = z - Complex64::new(1.0, 0.0);
    let mut x = Complex64::new(p[0], 0.0);
    for (i, c) in p.iter().enumerate().skip(1) {
        x += Complex64::new(*c, 0.0) / (z1 + Complex64::new(i as f64, 0.0));
    }
    let g = 7.0;
    let t = z1 + Complex64::new(g + 0.5, 0.0);
    let sqrt_two_pi = (2.0 * std::f64::consts::PI).sqrt();
    Complex64::new(sqrt_two_pi, 0.0) * t.powc(z1 + Complex64::new(0.5, 0.0)) * (-t).exp() * x
}

fn zeta_eta(s: Complex64, terms: usize) -> Complex64 {
    // Dirichlet eta series: zeta(s)=eta(s)/(1-2^{1-s})
    let mut eta = Complex64::new(0.0, 0.0);
    for n in 1..=terms {
        let n_c = Complex64::new(n as f64, 0.0);
        let term = n_c.powc(-s);
        if n % 2 == 0 {
            eta -= term;
        } else {
            eta += term;
        }
    }
    let two = Complex64::new(2.0, 0.0);
    let denom = Complex64::new(1.0, 0.0) - two.powc(Complex64::new(1.0, 0.0) - s);
    eta / denom
}

fn eisenstein_e2(tau: Complex64, terms: usize) -> Complex64 {
    let two_pi_i = Complex64::new(0.0, 2.0 * std::f64::consts::PI);
    let q = (two_pi_i * tau).exp();
    let mut sum = Complex64::new(1.0, 0.0);
    let mut qn = q;
    for n in 1..=terms {
        let sigma = sigma_k(n as u32, 1) as f64;
        sum -= Complex64::new(24.0 * sigma, 0.0) * qn;
        qn *= q;
    }
    sum
}

fn modular_j(tau: Complex64) -> Complex64 {
    let e4 = eisenstein_series(4, tau.re, tau.im, E_SERIES_TERMS);
    let e6 = eisenstein_series(6, tau.re, tau.im, E_SERIES_TERMS);
    let delta = (e4 * e4 * e4 - e6 * e6) / 1728.0;
    e4 * e4 * e4 / delta
}

fn modular_lambda(tau: Complex64) -> Complex64 {
    let t2 = theta2(tau, THETA_TERMS);
    let t3 = theta3(tau, THETA_TERMS);
    (t2 / t3).powu(4)
}

fn theta2(tau: Complex64, terms: usize) -> Complex64 {
    let pi_i = Complex64::new(0.0, std::f64::consts::PI);
    let q = (pi_i * tau).exp();
    let mut sum = Complex64::new(0.0, 0.0);
    for n in 0..terms {
        let n_f = n as f64;
        let pow = (n_f + 0.5).powi(2);
        let term = q.powf(pow) * 2.0;
        sum += term;
    }
    sum
}

fn theta3(tau: Complex64, terms: usize) -> Complex64 {
    let pi_i = Complex64::new(0.0, std::f64::consts::PI);
    let q = (pi_i * tau).exp();
    let mut sum = Complex64::new(1.0, 0.0);
    for n in 1..=terms {
        let n_f = n as f64;
        let term = q.powf(n_f * n_f) * 2.0;
        sum += term;
    }
    sum
}

fn theta4(tau: Complex64, terms: usize) -> Complex64 {
    let pi_i = Complex64::new(0.0, std::f64::consts::PI);
    let q = (pi_i * tau).exp();
    let mut sum = Complex64::new(1.0, 0.0);
    for n in 1..=terms {
        let n_f = n as f64;
        let term = q.powf(n_f * n_f) * 2.0;
        if n % 2 == 0 {
            sum += term;
        } else {
            sum -= term;
        }
    }
    sum
}
