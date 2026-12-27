mod game;
use game::*;
use macroquad::prelude::*;
use pho::sim::*;
use pho::view::*;

#[macroquad::main(conf)]
async fn main() {
    let mut st = Stage::new(1280, 720);
    let mut g = Game::new(4);
    let mut playing = st.demo();
    let (mut acc, mut best, mut tool, mut speed) = (0.0, 0, Tool::Road, 1.0);
    loop {
        if is_key_pressed(KeyCode::Enter) && (!playing || g.over()) {
            g = Game::new((get_time() * 1000.0) as u64);
            playing = true;
        }
        let cam = Cam::new(&st, vec2(1.5, 1.0) * S, 4.4);
        let mouse = cam.unproject(st.mouse());
        for (key, t) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4].into_iter().zip(TOOLS) {
            if is_key_pressed(key) { tool = t.0 }
        }
        if is_key_pressed(KeyCode::Space) { speed = if speed == 1.0 { 3.0 } else { 1.0 } }
        if playing && !g.over() {
            if st.demo() {
                g.bot();
                speed = 3.0;
            } else if is_mouse_button_pressed(MouseButton::Left) {
                if let Err(e) = g.build(tool, mouse) { g.note = (e.into(), 1.5) }
            }
            acc += get_frame_time().min(0.05) * speed;
            while acc >= DT {
                g.step();
                acc -= DT;
            }
            best = best.max(g.trips);
        }

        st.begin();
        let map = &g.sim.map;
        let cops = (0..map.nodes.len()).filter(|&n| map.nodes[n].police).map(|n| Obj::Cop(map.pos(n) + (HW + 1.5), Vec2::X)).collect();
        world(&cam, &g.sim, cops);
        for &(at, _) in &g.scenes {
            cam.ring(at, 4.0, RED2);
            let p = cam.p(at, 4.0);
            st.tag("TAI NẠN", p.x, p.y, 20, RED2);
        }
        plan(&cam, &g, tool, mouse);
        hud(&st, &g, tool, speed);
        if !playing {
            st.card("QUY HOẠCH PHỐ", &[
                "Xe đông dần. Tai nạn và kẹt xe làm dân bức xúc.".into(),
                "Đèn chặn tai nạn ngã tư, phân cách chặn đối đầu.".into(),
                "CSGT giải tỏa nhanh. Đường mới chia bớt xe.".into(),
                "Phím 1-4 chọn công trình, click để đặt.".into(),
                "Mỗi hai chuyến xe tới nơi thu về 1 triệu.".into(),
                "Vạch dừng xanh/đỏ là đèn tín hiệu.".into(),
                "SPACE tua nhanh x3".into(),
                "ENTER để nhận nhiệm sở".into(),
            ]);
        } else if g.over() {
            st.card("DÂN HẾT CHỊU NỔI", &[
                format!("{} chuyến xe tới nơi   (cao nhất: {best})", g.trips),
                format!("{} vụ tai nạn", g.accidents),
                format!("Trụ được {:.0} giây", g.time),
                "ENTER để quy hoạch lại".into(),
            ]);
        }
        st.end().await;
    }
}

fn conf() -> Conf {
    window("Quy Hoạch Phố")
}

/// Đường dự kiến (nét đứt) và ô đang nhắm tới.
fn plan(cam: &Cam, g: &Game, tool: Tool, mouse: Vec2) {
    let map = &g.sim.map;
    let aim = g.aim(tool, mouse);
    let on_edge = matches!(tool, Tool::Road | Tool::Median);
    for e in (0..map.edges.len()).filter(|&e| map.valid(e)) {
        let (a, b) = map.ends(e);
        let d = (map.pos(b) - map.pos(a)) / S;
        if !map.edges[e].open {
            for i in 0..6 {
                let s = 9.5 + i as f32 * 5.5;
                cam.strip(map.pos(a), d, (s, s + 3.0), (-0.8, 0.8), fade(CREAM, 0.6));
            }
        }
        if on_edge && aim == Some(e) {
            cam.strip(map.pos(a), d, (HW, S - HW), (-HW, HW), fade(AMBER, 0.35));
        }
    }
    if let (false, Some(n)) = (on_edge, aim) { cam.ring(map.pos(n), 9.0, AMBER) }
}

fn hud(st: &Stage, g: &Game, tool: Tool, speed: f32) {
    panel(12.0, 12.0, 330.0, 84.0);
    st.text(&format!("Ngân sách {} triệu", g.budget), 24.0, 40.0, 32, AMBER);
    st.text(&format!("{} chuyến   {} xe trên đường", g.trips, g.sim.agents.len()), 24.0, 62.0, 20, CREAM);
    bar(24.0, 74.0, 306.0, 10.0, g.jam, if g.jam < 0.5 { LIME2 } else if g.jam < 0.8 { AMBER } else { RED2 });
    let s = g.time as i32;
    panel(st.w - 182.0, 12.0, 170.0, 60.0);
    st.text(&format!("{}:{:02}  x{speed:.0}", s / 60, s % 60), st.w - 170.0, 38.0, 32, CREAM);
    st.text(&format!("{} vụ tai nạn", g.accidents), st.w - 170.0, 60.0, 20, CREAM);
    for (i, (t, name, cost)) in TOOLS.iter().enumerate() {
        let x = 16.0 + i as f32 * 200.0;
        let y = st.h - 62.0;
        panel(x, y, 190.0, 50.0);
        let on = *t == tool;
        if on { draw_rectangle_lines(x, y, 190.0, 50.0, 4.0, AMBER) }
        st.text(&format!("{} {name}", i + 1), x + 10.0, y + 22.0, 20, if on { AMBER } else { CREAM });
        st.text(&format!("{cost} triệu"), x + 10.0, y + 42.0, 20, if g.budget >= *cost { LIME2 } else { RED2 });
    }
    if g.note.1 > 0.0 { st.tag(&g.note.0, st.w / 2.0, 130.0, 32, RED2) }
}
