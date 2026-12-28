//! Nút bấm trên màn hình. Cùng một danh sách dùng để vẽ và để nhận chuột hay ngón tay.
use crate::game::*;
use crate::store::{fullscreen, Settings};
use macroquad::prelude::*;
use pho::view::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Tool(Tool),
    Layer,
    Speed,
    Menu,
    Start,
    /// Về màn đầu, cộng thêm vào chỉ số bản đồ.
    City(usize),
    /// Thêm bớt giây xanh của đèn đang chọn.
    Tune(f32),
    Sfx(i32),
    Hum(i32),
    Tips,
    Fullscreen,
}

pub struct Button {
    pub r: Rect,
    pub act: Act,
    text: String,
    /// Dòng thứ hai: giá tiền.
    sub: Option<(String, Color)>,
    on: bool,
}

pub const LAYERS: [&str; 3] = ["Thường", "Nguy cơ tai nạn", "Kẹt xe"];

/// Trạng thái giao diện quyết định nút nào đang hiện.
pub struct View<'a> {
    pub g: &'a Game,
    pub playing: bool,
    pub menu: bool,
    pub tool: Tool,
    pub speed: f32,
    pub layer: usize,
    pub set: &'a Settings,
    /// Giây xanh của trục đường đang chọn.
    pub green: Option<f32>,
}

impl View<'_> {
    /// Ván đang diễn ra.
    fn live(&self) -> bool {
        self.playing && !self.g.over()
    }
}

const MENU: Rect = Rect { x: 300.0, y: 130.0, w: 680.0, h: 440.0 };
fn row(i: usize) -> f32 {
    MENU.y + 90.0 + i as f32 * 64.0
}

pub fn buttons(st: &Stage, v: &View) -> Vec<Button> {
    let b = |x: f32, y: f32, w: f32, h: f32, act: Act, text: String, on: bool| Button { r: Rect::new(x, y, w, h), act, text, sub: None, on };
    let mut out = vec![];
    if v.menu {
        for (i, act) in [Act::Sfx as fn(i32) -> Act, Act::Hum].into_iter().enumerate() {
            out.push(b(MENU.x + 380.0, row(i), 64.0, 52.0, act(-1), "-".into(), false));
            out.push(b(MENU.x + 580.0, row(i), 64.0, 52.0, act(1), "+".into(), false));
        }
        let state = |on: bool| if on { "Bật" } else { "Tắt" }.to_string();
        out.push(b(MENU.x + 380.0, row(2), 264.0, 52.0, Act::Tips, state(v.set.tips), v.set.tips));
        if let Some(on) = fullscreen(false) {
            out.push(b(MENU.x + 380.0, row(3), 264.0, 52.0, Act::Fullscreen, state(on), on));
        }
        let y = MENU.y + MENU.h - 68.0;
        if v.live() {
            out.push(b(MENU.x + 36.0, y, 196.0, 54.0, Act::City(0), "Về màn đầu".into(), false));
            out.push(b(MENU.x + 242.0, y, 196.0, 54.0, Act::Start, "Chơi lại".into(), false));
            out.push(b(MENU.x + 448.0, y, 196.0, 54.0, Act::Menu, "Chơi tiếp (O)".into(), true));
        } else {
            out.push(b(st.w / 2.0 - 130.0, y, 260.0, 54.0, Act::Menu, "Xong (O)".into(), true));
        }
        return out;
    }
    out.push(b(st.w - 124.0, 134.0, 112.0, 48.0, Act::Menu, if v.live() { "Dừng (O)" } else { "Cài đặt (O)" }.into(), false));
    if !v.live() {
        out.push(b(238.0, 100.0, 72.0, 50.0, Act::City(CITIES.len() - 1), "<".into(), false));
        out.push(b(st.w - 310.0, 100.0, 72.0, 50.0, Act::City(1), ">".into(), false));
        out.push(b(st.w / 2.0 - 180.0, 584.0, 360.0, 56.0, Act::Start, if v.playing { "CHƠI LẠI (ENTER)" } else { "BẮT ĐẦU (ENTER)" }.into(), true));
        return out;
    }
    out.push(b(st.w - 242.0, 80.0, 230.0, 48.0, Act::Layer, format!("TAB: {}", LAYERS[v.layer]), v.layer > 0));
    out.push(b(st.w - 242.0, 134.0, 112.0, 48.0, Act::Speed, "Tua x3".into(), v.speed > 1.0));
    for (i, (t, name, cost)) in TOOLS.iter().enumerate() {
        let mut t = b(16.0 + i as f32 * 200.0, st.h - 74.0, 190.0, 62.0, Act::Tool(*t), format!("{} {name}", i + 1), *t == v.tool);
        t.sub = Some((format!("{cost} triệu"), if v.g.budget >= *cost { LIME2 } else { RED2 }));
        out.push(t);
    }
    if v.green.is_some() {
        out.push(b(st.w - 312.0, st.h - 74.0, 64.0, 62.0, Act::Tune(-1.0), "-".into(), false));
        out.push(b(st.w - 76.0, st.h - 74.0, 64.0, 62.0, Act::Tune(1.0), "+".into(), false));
    }
    out
}

pub fn draw(st: &Stage, v: &View, list: &[Button]) {
    if v.menu {
        draw_rectangle(0.0, 0.0, st.w, st.h, fade(INK, 0.6));
        panel(MENU.x, MENU.y, MENU.w, MENU.h);
        st.center(if v.live() { "TẠM DỪNG" } else { "CÀI ĐẶT" }, st.w / 2.0, MENU.y + 62.0, 64, AMBER);
        let label = |i: usize, s: &str| st.text(s, MENU.x + 36.0, row(i) + 35.0, 32, CREAM);
        for (i, name, level) in [(0, "Tiếng hiệu ứng", v.set.sfx), (1, "Tiếng xe nền", v.set.hum)] {
            label(i, name);
            st.center(&format!("{level}/10"), MENU.x + 512.0, row(i) + 35.0, 32, AMBER);
        }
        label(2, "Gợi ý tác dụng");
        if fullscreen(false).is_some() { label(3, "Toàn màn hình") }
    } else if let Some(s) = v.green {
        panel(st.w - 244.0, st.h - 74.0, 164.0, 62.0);
        st.center("Đèn xanh", st.w - 162.0, st.h - 50.0, 20, CREAM);
        st.center(&format!("{s:.0} giây"), st.w - 162.0, st.h - 22.0, 32, AMBER);
    }
    for b in list {
        let (r, c) = (b.r, if b.on { AMBER } else { CREAM });
        panel(r.x, r.y, r.w, r.h);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if b.on { 4.0 } else { 2.0 }, if b.on { AMBER } else { fade(CREAM, 0.35) });
        if let Some((s, col)) = &b.sub {
            st.text(&b.text, r.x + 10.0, r.y + 26.0, 20, c);
            st.text(s, r.x + 10.0, r.y + 50.0, 20, *col);
        } else {
            let size = if r.h > 50.0 || b.text.len() == 1 { 32 } else { 20 };
            st.center(&b.text, r.x + r.w / 2.0, r.y + r.h / 2.0 + size as f32 * 0.28, size, c);
        }
    }
}

/// Đổi một nấc âm lượng, giữ trong 0..=10.
pub fn step(level: u32, by: i32) -> u32 {
    level.saturating_add_signed(by).min(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_step_and_clamp() {
        let mut s = Settings { sfx: 9, hum: 1, tips: true };
        for _ in 0..3 {
            s.sfx = step(s.sfx, 1);
            s.hum = step(s.hum, -1);
        }
        assert_eq!((s.sfx, s.hum), (10, 0));
    }
}
