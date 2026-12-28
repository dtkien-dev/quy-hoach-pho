mod game;
mod sound;
mod store;
mod ui;
use game::*;
use macroquad::prelude::*;
use pho::sim::*;
use pho::view::*;
use store::{Name, Settings};
use ui::{Act, View, LAYERS};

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
    let mut best: [u32; CITIES.len()] = store::load(Name::Best).map(|b| b.unwrap_or(0));
    let mut set = Settings::load();
    let mut snd = sound::Sounds::new().await;
    let mut menu = false;
    // Điểm cao mới chưa ghi xuống, và lần ghi gần nhất.
    let (mut fresh, mut saved) = (false, 0.0);
    // Chỗ đang trỏ trên phố, đèn đã bấm chọn, và nút đang được nhấn giữ.
    let (mut hover, mut pin, mut held) = (Vec2::ZERO, None, None);
    loop {
        // Thu phóng sao cho cả lưới vừa khung hình.
        let size = vec2(g.sim.map.nx as f32, g.sim.map.ny as f32) - 1.0;
        let cam = Cam::new(&st, size / 2.0 * S, 22.0 / (size.x + size.y));
        let idle = !playing || g.over();

        let green = |g: &Game, pin: Option<Vec2>| {
            let (n, along_x) = g.light_at(pin?)?;
            let Control::Timed { x, y, .. } = g.sim.map.nodes[n].control else { return None };
            Some(if along_x { x } else { y })
        };
        let view = View { g: &g, playing, menu, tool, speed, layer, set: &set, green: green(&g, pin) };
        let over = ui::buttons(&st, &view).iter().find(|b| b.r.contains(st.mouse())).map(|b| b.act);
        let mut acts = vec![];
        let keys = [
            (KeyCode::Key1, Act::Tool(Tool::Road)), (KeyCode::Key2, Act::Tool(Tool::Light)),
            (KeyCode::Key3, Act::Tool(Tool::Median)), (KeyCode::Key4, Act::Tool(Tool::Police)),
            (KeyCode::Tab, Act::Layer), (KeyCode::Space, Act::Speed),
        ];
        let idle_keys = [(KeyCode::Enter, Act::Start), (KeyCode::Right, Act::City(1)), (KeyCode::Left, Act::City(CITIES.len() - 1))];
        if !menu {
            acts.extend(if idle { &idle_keys[..] } else { &keys[..] }.iter().filter(|k| is_key_pressed(k.0)).map(|k| k.1));
        }
        if is_key_pressed(KeyCode::O) { acts.push(Act::Menu) }
        if is_mouse_button_pressed(MouseButton::Left) { held = over }
        // Nhận khi nhả tay: trình duyệt chỉ cho mở toàn màn hình từ lúc đó.
        if is_mouse_button_released(MouseButton::Left) && held.is_some() {
            if held == over { acts.extend(over) }
            held = None;
        }
        for act in acts {
            let old = set.clone();
            match act {
                Act::Tool(t) => (tool, pin) = (t, None),
                Act::Layer => layer = (layer + 1) % LAYERS.len(),
                Act::Speed => speed = if speed == 1.0 { 3.0 } else { 1.0 },
                Act::Menu => menu = !menu,
                Act::Start => {
                    g = Game::new(city, (get_time() * 1000.0) as u64);
                    (playing, menu, pin, hover) = (true, false, None, Vec2::splat(-S));
                }
                Act::City(by) => {
                    city = (city + by) % CITIES.len();
                    g = Game::new(city, 4);
                    (playing, menu, pin) = (false, false, None);
                }
                Act::Tune(by) => { if let Some(p) = pin { g.tune(p, by); } }
                Act::Sfx(by) => set.sfx = ui::step(set.sfx, by),
                Act::Hum(by) => set.hum = ui::step(set.hum, by),
                Act::Tips => set.tips = !set.tips,
                Act::Fullscreen => { store::fullscreen(true); }
            }
            if set != old {
                set.save();
                snd.play(&snd.build, set.sfx);
            }
        }

        if playing && !g.over() && !menu {
            if st.demo() {
                g.bot();
                speed = 3.0;
                // Lần lượt trình diễn các lớp bản đồ và chỉ vào chỗ bot sắp xây.
                layer = (g.time / 12.0) as usize % LAYERS.len();
                let lit = (0..g.sim.map.nodes.len()).map(|n| g.sim.map.pos(n) + vec2(8.0, 0.0)).find(|&p| g.light_at(p).is_some());
                match (layer, lit, g.bot_plan()) {
                    (0, Some(p), _) => (tool, hover, pin) = (Tool::Light, p, Some(p)),
                    (_, _, Some(p)) => ((tool, hover), pin) = (p, None),
                    _ => {}
                }
            } else if over.is_none() {
                let before = g.aim(tool, hover);
                hover = cam.unproject(st.mouse());
                let aim = g.aim(tool, hover);
                // Ngón tay không rê được như chuột: chạm lần đầu để xem tác dụng, chạm lại mới xây.
                let sure = touches().is_empty() || aim.is_some() && aim == before;
                if is_mouse_button_pressed(MouseButton::Left) && !idle {
                    let lit = |g: &Game| Some(hover).filter(|&p| tool == Tool::Light && g.light_at(p).is_some());
                    pin = lit(&g);
                    if pin.is_none() && sure {
                        match g.build(tool, hover) {
                            Ok(()) => snd.play(&snd.build, set.sfx),
                            Err(e) => {
                                g.note = (e.into(), 1.5);
                                snd.play(&snd.deny, set.sfx);
                            }
                        }
                        pin = lit(&g);
                    }
                }
            }
            if tool == Tool::Light {
                let by = mouse_wheel().1 + is_key_pressed(KeyCode::E) as i32 as f32 - is_key_pressed(KeyCode::Q) as i32 as f32;
                if by != 0.0 { g.tune(hover, by.signum()); }
            }
            let before = (g.accidents, rushing(&g));
            acc += get_frame_time().min(0.05) * speed;
            while acc >= DT {
                g.step();
                acc -= DT;
            }
            if g.accidents > before.0 { snd.play(&snd.crash, set.sfx) }
            if rushing(&g) && !before.1 { snd.play(&snd.horn, set.sfx) }
            if g.over() { snd.play(&snd.over, set.sfx) }
            if g.trips > best[city] && !st.demo() { (best[city], fresh) = (g.trips, true) }
        }
        // Ghi cả khi đang chơi, để đóng trang hay bỏ ván giữa chừng không mất điểm cao.
        if fresh && (menu || g.over() || get_time() - saved > 5.0) {
            store::save(Name::Best, &best);
            (fresh, saved) = (false, get_time());
        }

        if is_key_pressed(KeyCode::M) { snd.muted = !snd.muted }
        let crowd = if playing && !g.over() && !menu { g.sim.agents.len() as f32 / MAX_CARS as f32 } else { 0.0 };
        snd.traffic(crowd * set.hum as f32 / 7.0);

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
        // Đang bấm +/- thì vẫn giữ đèn đã chọn trên hình.
        let shown = pin.filter(|_| over.is_some() || !touches().is_empty()).unwrap_or(hover);
        plan(&st, &cam, &g, tool, shown, set.tips);
        hud(&st, &g, speed);
        // Bảng cài đặt che lên trên thì khỏi vẽ, kẻo chữ chồng chữ.
        if menu {
        } else if !playing {
            st.card("QUY HOẠCH PHỐ", &[
                "Xe đông dần. Tai nạn và kẹt xe làm dân bức xúc.".into(),
                "Đèn chặn tai nạn ngã tư, phân cách chặn đối đầu, CSGT dọn nhanh.".into(),
                "Mở đường chia bớt xe, dân nguôi ngay 10%. Hai chuyến thu 1 triệu.".into(),
                "Chọn công trình rồi bấm vào phố để đặt. Màn cảm ứng: chạm hai lần.".into(),
                "Bấm vào nhánh đường ở ngã tư có đèn để chỉnh giây xanh.".into(),
                "Giờ cao điểm đợt sau đông hơn đợt trước, dân cũng nóng tính dần.".into(),
                "Phím tắt: 1-4, TAB, SPACE tua nhanh, Q/E chỉnh đèn, M tắt tiếng".into(),
                format!("Điểm cao ở phố này: {} chuyến", best[city]),
            ]);
        } else if g.over() {
            let [why, tip] = g.verdict();
            st.card("DÂN HẾT CHỊU NỔI", &[
                format!("{} chuyến xe tới nơi   (cao nhất: {})", g.trips, best[city]),
                format!("{} vụ tai nạn", g.accidents),
                format!("Trụ được {:.0} giây", g.time),
                why,
                tip,
            ]);
        }
        if !menu && (!playing || g.over()) {
            let c = &CITIES[city];
            st.tag(&format!("{}/{} {}: {}", city + 1, CITIES.len(), c.name, c.hint), st.w / 2.0, 132.0, 32, AMBER);
        }
        // Dựng lại danh sách vì trạng thái có thể vừa đổi trong khung hình này.
        let view = View { g: &g, playing, menu, tool, speed, layer, set: &set, green: green(&g, pin) };
        ui::draw(&st, &view, &ui::buttons(&st, &view));
        st.end().await;
    }
}

fn rushing(g: &Game) -> bool {
    g.rush().is_some_and(|(_, t)| t < 0.0)
}

fn conf() -> Conf {
    window("Quy Hoạch Phố")
}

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
fn plan(st: &Stage, cam: &Cam, g: &Game, tool: Tool, mouse: Vec2, tips: bool) {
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
    if let Some(i) = aim.filter(|_| tips) {
        let at = if on_edge { map.mid(i) } else { map.pos(i) };
        let (p, s) = (cam.p(at, 0.0), g.effect(tool, i));
        // Sát mép trên thì đưa xuống dưới, kẻo đè lên thông báo.
        let y = if p.y < 120.0 { p.y + 56.0 } else if on_edge { p.y - 28.0 } else { p.y - 56.0 };
        let half = st.width(&s, 20) / 2.0 + 8.0;
        st.tag(&s, p.x.clamp(half, st.w - half), y, 20, AMBER);
    }
}

fn hud(st: &Stage, g: &Game, speed: f32) {
    panel(12.0, 12.0, 330.0, 84.0);
    st.text(&format!("Ngân sách {} triệu", g.budget), 24.0, 40.0, 32, AMBER);
    st.text(&format!("{} chuyến   {} xe trên đường", g.trips, g.sim.agents.len()), 24.0, 62.0, 20, CREAM);
    st.text(&format!("Bức xúc {:.0}%", g.jam * 100.0), 24.0, 84.0, 20, CREAM);
    bar(134.0, 74.0, 196.0, 10.0, g.jam, if g.jam < 0.5 { LIME2 } else if g.jam < 0.8 { AMBER } else { RED2 });
    let s = g.time as i32;
    panel(st.w - 182.0, 12.0, 170.0, 60.0);
    st.text(&format!("{}:{:02}  x{speed:.0}", s / 60, s % 60), st.w - 170.0, 38.0, 32, CREAM);
    st.text(&format!("{} vụ tai nạn", g.accidents), st.w - 170.0, 60.0, 20, CREAM);
    if g.note.1 > 0.0 { st.tag(&g.note.0, st.w / 2.0, 130.0, 32, RED2) }
}
