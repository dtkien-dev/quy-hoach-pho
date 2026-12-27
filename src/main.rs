mod game;
mod score;
mod sound;
use game::*;
use macroquad::prelude::*;
use pho::sim::*;
use pho::view::*;

#[macroquad::main(conf)]
async fn main() {
    let mut st = Stage::new(1280, 720);
    // PHO_MAP=1..3 chọn bản đồ lúc mở game.
    let mut city = std::env::var("PHO_MAP").ok().and_then(|s| s.parse::<usize>().ok()).filter(|n| (1..=CITIES.len()).contains(n)).map_or(0, |n| n - 1);
    let mut g = Game::new(city, 4);
    // PHO_SKIP=giây: bot chơi trước ngần ấy giây rồi mới hiện hình, để chụp cảnh cuối ván; số âm: ở lại màn hình đầu.
    let skip = std::env::var("PHO_SKIP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let mut playing = st.demo() && skip >= 0.0;
    while playing && g.time < skip && !g.over() {
        g.bot();
        g.step();
    }
    let (mut acc, mut tool, mut speed, mut layer) = (0.0, Tool::Road, 1.0, 0);
    let mut best = score::load();
    let mut snd = sound::Sounds::new().await;
    loop {
        if is_key_pressed(KeyCode::Enter) && (!playing || g.over()) {
            g = Game::new(city, (get_time() * 1000.0) as u64);
            playing = true;
        }
        if !playing || g.over() {
            let by = is_key_pressed(KeyCode::Right) as usize + is_key_pressed(KeyCode::Left) as usize * (CITIES.len() - 1);
            if by > 0 {
                city = (city + by) % CITIES.len();
                g = Game::new(city, 4);
                playing = false;
            }
        }
        // Thu phóng sao cho cả lưới vừa khung hình.
        let size = vec2(g.sim.map.nx as f32, g.sim.map.ny as f32) - 1.0;
        let cam = Cam::new(&st, size / 2.0 * S, 22.0 / (size.x + size.y));
        let mut mouse = cam.unproject(st.mouse());
        for (key, t) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4].into_iter().zip(TOOLS) {
            if is_key_pressed(key) { tool = t.0 }
        }
        if is_key_pressed(KeyCode::Space) { speed = if speed == 1.0 { 3.0 } else { 1.0 } }
        if is_key_pressed(KeyCode::Tab) { layer = (layer + 1) % LAYERS.len() }
        if playing && !g.over() {
            if st.demo() {
                g.bot();
                speed = 3.0;
                // Lần lượt trình diễn các lớp bản đồ và chỉ vào chỗ bot sắp xây.
                layer = (g.time / 12.0) as usize % LAYERS.len();
                let lit = (0..g.sim.map.nodes.len()).map(|n| g.sim.map.pos(n) + vec2(8.0, 0.0)).find(|&p| g.light_at(p).is_some());
                match (layer, lit, g.bot_plan()) {
                    (0, Some(p), _) => (tool, mouse) = (Tool::Light, p),
                    (_, _, Some(p)) => (tool, mouse) = p,
                    _ => {}
                }
            } else if is_mouse_button_pressed(MouseButton::Left) {
                match g.build(tool, mouse) {
                    Ok(()) => snd.play(&snd.build),
                    Err(e) => {
                        g.note = (e.into(), 1.5);
                        snd.play(&snd.deny);
                    }
                }
            }
            if tool == Tool::Light {
                let by = mouse_wheel().1 + is_key_pressed(KeyCode::E) as i32 as f32 - is_key_pressed(KeyCode::Q) as i32 as f32;
                if by != 0.0 { g.tune(mouse, by.signum()); }
            }
            let before = (g.accidents, rushing(&g));
            acc += get_frame_time().min(0.05) * speed;
            while acc >= DT {
                g.step();
                acc -= DT;
            }
            if g.accidents > before.0 { snd.play(&snd.crash) }
            if rushing(&g) && !before.1 { snd.play(&snd.horn) }
            if g.over() {
                snd.play(&snd.over);
                if g.trips > best[city] && !st.demo() {
                    best[city] = g.trips;
                    score::save(&best);
                }
            }
        }

        if is_key_pressed(KeyCode::M) { snd.muted = !snd.muted }
        snd.traffic(if playing && !g.over() { g.sim.agents.len() as f32 / MAX_CARS as f32 } else { 0.0 });

        st.begin();
        let map = &g.sim.map;
        let cops = (0..map.nodes.len()).filter(|&n| map.nodes[n].police).map(|n| Obj::Cop(map.pos(n) + (HW + 1.5), Vec2::X)).collect();
        world(&cam, &g.sim, cops);
        overlay(&st, &cam, &g, layer);
        for &(at, _) in &g.scenes {
            cam.ring(at, 4.0, RED2);
            let p = cam.p(at, 4.0);
            st.tag("TAI NẠN", p.x, p.y, 20, RED2);
        }
        if let Some((hub, t)) = g.rush().filter(|_| playing) {
            // Nhấp nháy khi báo trước, sáng hẳn khi cao điểm.
            if rushing(&g) || g.time % 1.0 < 0.6 { cam.ring(g.sim.map.pos(hub), 13.0, RED2) }
            let s = if t < 0.0 { format!("GIỜ CAO ĐIỂM đợt {}: mọi người đổ về vòng đỏ", g.wave()) } else { format!("Còn {t:.0} giây tới giờ cao điểm đợt {}", g.wave()) };
            st.tag(&s, st.w / 2.0, 36.0, 32, if t < 0.0 { RED2 } else { AMBER });
        }
        plan(&st, &cam, &g, tool, mouse);
        hud(&st, &g, tool, speed, layer);
        if !playing {
            st.card("QUY HOẠCH PHỐ", &[
                "Xe đông dần. Tai nạn và kẹt xe làm dân bức xúc.".into(),
                "Đèn chặn tai nạn ngã tư, phân cách chặn đối đầu.".into(),
                "CSGT giải tỏa nhanh. Đường mới chia bớt xe.".into(),
                "Phím 1-4 chọn công trình, click để đặt.".into(),
                "Mỗi hai chuyến xe tới nơi thu về 1 triệu.".into(),
                "Chọn đèn, trỏ vào nhánh đường: lăn chuột hoặc Q/E chỉnh giây xanh.".into(),
                "Giờ cao điểm đợt sau đông hơn đợt trước, dân cũng nóng tính dần.".into(),
                "TAB xem nguy cơ tai nạn, kẹt xe. SPACE tua nhanh x3. M tắt tiếng".into(),
                format!("Điểm cao ở phố này: {} chuyến", best[city]),
                "ENTER để nhận nhiệm sở, phím trái/phải đổi bản đồ".into(),
            ]);
            let c = &CITIES[city];
            st.tag(&format!("<-  {}/{} {}: {}  ->", city + 1, CITIES.len(), c.name, c.hint), st.w / 2.0, 122.0, 32, AMBER);
        } else if g.over() {
            st.card("DÂN HẾT CHỊU NỔI", &[
                format!("{} chuyến xe tới nơi   (cao nhất: {})", g.trips, best[city]),
                format!("{} vụ tai nạn", g.accidents),
                format!("Trụ được {:.0} giây", g.time),
                "ENTER để quy hoạch lại, phím trái/phải đổi bản đồ".into(),
            ]);
        }
        st.end().await;
    }
}

fn rushing(g: &Game) -> bool {
    g.rush().is_some_and(|(_, t)| t < 0.0)
}

fn conf() -> Conf {
    window("Quy Hoạch Phố")
}

const LAYERS: [&str; 3] = ["Thường", "Nguy cơ tai nạn", "Kẹt xe"];

/// Xanh, vàng, đỏ theo mức v 0..1.
fn ramp(v: f32) -> Color {
    let v = v.clamp(0.0, 1.0);
    let (a, b, t) = if v < 0.5 { (LIME2, AMBER, v * 2.0) } else { (AMBER, RED2, v * 2.0 - 1.0) };
    Color::from_vec(a.to_vec().lerp(b.to_vec(), t))
}

/// Màu phủ: chỗ an toàn gần như trong suốt để còn thấy xe.
fn veil(v: f32) -> Color {
    fade(ramp(v), 0.15 + 0.65 * v.clamp(0.0, 1.0))
}

/// Lớp bản đồ phủ lên phố: nguy cơ tai nạn mỗi phút, hoặc bản đồ nhiệt kẹt xe theo từng chiều đường.
fn overlay(st: &Stage, cam: &Cam, g: &Game, layer: usize) {
    let map = &g.sim.map;
    let pct = |v: f32, at: Vec2| {
        if v < 0.01 { return }
        let p = cam.p(at, 0.0);
        st.tag(&format!("{:.0}%", v * 100.0), p.x, p.y + 5.0, 20, ramp(v * 2.0));
    };
    for e in map.open_edges() {
        let (a, b) = map.ends(e);
        let (o, d) = (map.pos(a), (map.pos(b) - map.pos(a)) / S);
        if layer == 1 {
            let v = g.edge_risk(e);
            cam.strip(o, d, (HW, S - HW), (-HW, HW), veil(v * 2.0));
            pct(v, map.mid(e));
        } else if layer == 2 {
            let len = (S - 2.0 * HW) / BINS as f32;
            for i in 0..BINS * 2 {
                let (back, bin) = (i / BINS, i % BINS);
                let v = g.heat[(e * 2 + back) * BINS + bin] / 4.0;
                let s = HW + len * if back == 1 { BINS - 1 - bin } else { bin } as f32;
                cam.strip(o, d, (s, s + len), if back == 1 { (-HW, -0.3) } else { (0.3, HW) }, veil(v));
            }
        }
    }
    if layer == 1 {
        for n in (0..map.nodes.len()).filter(|&n| map.linked(n)) {
            let (c, v) = (map.pos(n), g.node_risk(n));
            cam.flat(c - HW, c + HW, 0.0, veil(v * 2.0));
            pct(v, c);
        }
    }
}

/// Đường dự kiến (nét đứt) và ô đang nhắm tới, kèm tác dụng nếu xây ở đó.
fn plan(st: &Stage, cam: &Cam, g: &Game, tool: Tool, mouse: Vec2) {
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
    if let (Tool::Light, Some((n, along_x))) = (tool, g.light_at(mouse)) {
        let Control::Timed { x, y, .. } = map.nodes[n].control else { return };
        for m in map.neighbors(n) {
            let d = (map.pos(m) - map.pos(n)) / S;
            let horiz = d.x != 0.0;
            let c = if horiz == along_x { AMBER } else { CREAM };
            cam.strip(map.pos(n), d, (HW + 3.0, 16.0), (-HW, HW), fade(c, 0.4));
            let p = cam.p(map.pos(n) + d * 13.0, 0.0);
            st.tag(&format!("{:.0}s", if horiz { x } else { y }), p.x, p.y + 5.0, 20, c);
        }
    }
    if let Some(i) = aim {
        let at = if on_edge { map.mid(i) } else { map.pos(i) };
        let (p, s) = (cam.p(at, 0.0), g.effect(tool, i));
        // Sát mép trên thì đưa xuống dưới, kẻo đè lên thông báo.
        let y = if p.y < 120.0 { p.y + 56.0 } else if on_edge { p.y - 28.0 } else { p.y - 56.0 };
        let half = st.width(&s, 20) / 2.0 + 8.0;
        st.tag(&s, p.x.clamp(half, st.w - half), y, 20, AMBER);
    }
}

fn hud(st: &Stage, g: &Game, tool: Tool, speed: f32, layer: usize) {
    panel(12.0, 12.0, 330.0, 84.0);
    st.text(&format!("Ngân sách {} triệu", g.budget), 24.0, 40.0, 32, AMBER);
    st.text(&format!("{} chuyến   {} xe trên đường", g.trips, g.sim.agents.len()), 24.0, 62.0, 20, CREAM);
    bar(24.0, 74.0, 306.0, 10.0, g.jam, if g.jam < 0.5 { LIME2 } else if g.jam < 0.8 { AMBER } else { RED2 });
    let s = g.time as i32;
    panel(st.w - 182.0, 12.0, 170.0, 60.0);
    st.text(&format!("{}:{:02}  x{speed:.0}", s / 60, s % 60), st.w - 170.0, 38.0, 32, CREAM);
    st.text(&format!("{} vụ tai nạn", g.accidents), st.w - 170.0, 60.0, 20, CREAM);
    panel(st.w - 242.0, 80.0, 230.0, 26.0);
    st.text(&format!("TAB: {}", LAYERS[layer]), st.w - 230.0, 98.0, 20, if layer == 0 { CREAM } else { AMBER });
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
