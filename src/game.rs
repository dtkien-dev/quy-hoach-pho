//! Luật chơi của Quy Hoạch Phố: xây đường, đặt đèn, dải phân cách, chốt CSGT.
use macroquad::prelude::*;
use pho::sim::*;

pub const DT: f32 = 1.0 / 60.0;
pub const MAX_CARS: usize = 420;
/// Một đợt giờ cao điểm: bao lâu một đợt, báo trước lúc nào, bắt đầu lúc nào.
const WAVE: f32 = 75.0;
const WARN: f32 = 35.0;
const RUSH: f32 = 45.0;
/// Số khúc trên mỗi chiều của một cạnh trong bản đồ nhiệt.
pub const BINS: usize = 6;
/// Trọng số mẫu mới mỗi giây khi làm mượt nguy cơ và bản đồ nhiệt.
const SMOOTH: f32 = 0.12;
/// Mức bức xúc giảm ngay khi mở một con đường.
const RELIEF: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Road,
    Light,
    Median,
    Police,
}

pub const TOOLS: [(Tool, &str, i32); 4] = [
    (Tool::Road, "Mở đường", 70),
    (Tool::Light, "Đèn tín hiệu", 60),
    (Tool::Median, "Dải phân cách", 30),
    (Tool::Police, "Chốt CSGT", 50),
];

pub struct City {
    pub name: &'static str,
    pub hint: &'static str,
    nx: usize,
    ny: usize,
    canal: Option<usize>,
    /// Các đoạn đường chưa mở lúc đầu, để người chơi tự nối.
    closed: &'static [(usize, usize)],
    budget: i32,
}

pub const CITIES: [City; 3] = [
    City { name: "Phố Cũ", hint: "Lưới phố nhỏ, thiếu vài đoạn nối", nx: 4, ny: 3, canal: None, closed: &[(1, 5), (6, 10), (4, 5), (2, 3)], budget: 150 },
    City { name: "Bờ Kênh", hint: "Cả hai bờ dồn qua một cây cầu", nx: 5, ny: 3, canal: Some(1), closed: &[(1, 2), (11, 12), (3, 8), (12, 13)], budget: 300 },
    City {
        name: "Đô Thị Mới", hint: "Có vành đai, ruột còn trống", nx: 4, ny: 4, canal: None,
        closed: &[(2, 6), (4, 5), (5, 6), (5, 9), (6, 10), (9, 10), (9, 13), (10, 11)], budget: 250,
    },
];

pub struct Game {
    pub sim: Sim,
    pub budget: i32,
    pub trips: u32,
    /// Mức kẹt 0..1, đầy là thua.
    pub jam: f32,
    /// Tổng bức xúc đã gây ra do tai nạn và do kẹt xe.
    pub anger: [f32; 2],
    pub time: f32,
    pub note: (String, f32),
    pub accidents: u32,
    /// Chỗ vừa có tai nạn và số giây còn hiện dấu.
    pub scenes: Vec<(Vec2, f32)>,
    /// Nguy cơ tai nạn mỗi giây đã làm mượt: các ngã tư rồi các cạnh.
    risk: Vec<f32>,
    /// Số xe đang ì, đã làm mượt: [(cạnh * 2 + chiều ngược) * BINS + khúc].
    pub heat: Vec<f32>,
    /// Ngã tư mà đợt cao điểm này đổ về.
    hub: usize,
    spawn_in: f32,
    roll_in: f32,
}

impl Game {
    pub fn new(city: usize, seed: u64) -> Self {
        let c = &CITIES[city];
        let mut map = Map::grid(c.nx, c.ny);
        map.canal = c.canal;
        for &(a, b) in c.closed {
            let e = map.edge(a, b);
            map.edges[e].open = false;
        }
        let (risk, heat) = (vec![0.0; map.nodes.len() + map.edges.len()], vec![0.0; map.edges.len() * 2 * BINS]);
        Game { risk, heat, hub: 0, sim: Sim::new(map, seed), budget: c.budget, trips: 0, jam: 0.0, anger: [0.0; 2], time: 0.0, note: (String::new(), 0.0), accidents: 0, scenes: vec![], spawn_in: 0.0, roll_in: 1.0 }
    }

    pub fn over(&self) -> bool {
        self.jam >= 1.0
    }

    /// Số chuyến xe mới mỗi giây; tăng dần theo thời gian.
    pub fn demand(&self) -> f32 {
        2.0 + self.time * 0.035
    }

    /// Đợt cao điểm thứ mấy, kể từ 1.
    pub fn wave(&self) -> u32 {
        (self.time / WAVE) as u32 + 1
    }

    /// Điểm nóng và số giây còn lại trước khi cao điểm bắt đầu (âm: đang cao điểm).
    pub fn rush(&self) -> Option<(usize, f32)> {
        let t = self.time % WAVE;
        (t >= WARN).then_some((self.hub, RUSH - t))
    }

    /// Xe chờ lâu hơn ngần này giây là đang kẹt; dân ngày càng thiếu kiên nhẫn.
    pub fn patience(&self) -> f32 {
        12.0 / (1.0 + self.time / 300.0)
    }

    /// Chỉnh giây xanh của đèn gần p, cho trục đường mà p đang nằm trên. Trả về false nếu ở đó không có đèn.
    pub fn tune(&mut self, p: Vec2, by: f32) -> bool {
        let Some((n, along_x)) = self.light_at(p) else { return false };
        self.sim.map.nodes[n].control.tune(along_x, by, self.sim.time);
        true
    }

    /// Đèn gần p và trục (x hay không) mà p đang chỉ vào.
    pub fn light_at(&self, p: Vec2) -> Option<(usize, bool)> {
        let n = self.aim(Tool::Light, p)?;
        let q = (p - self.sim.map.pos(n)).abs();
        matches!(self.sim.map.nodes[n].control, Control::Timed { .. }).then_some((n, q.x >= q.y))
    }

    /// Đối tượng mà công cụ nhắm tới tại điểm p: chỉ số nút hoặc cạnh.
    pub fn aim(&self, tool: Tool, p: Vec2) -> Option<usize> {
        let map = &self.sim.map;
        match tool {
            Tool::Light | Tool::Police => {
                let n = map.nearest_node(p);
                (map.pos(n).distance(p) < 14.0).then_some(n)
            }
            Tool::Road | Tool::Median => (0..map.edges.len())
                .filter(|&e| map.valid(e))
                .map(|e| (e, map.mid(e).distance(p)))
                .filter(|x| x.1 < 18.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|x| x.0),
        }
    }

    /// Dùng công cụ tại p. Trả lỗi khi không đặt được; chỉ trừ tiền khi thành công.
    pub fn build(&mut self, tool: Tool, p: Vec2) -> Result<(), &'static str> {
        let cost = TOOLS.iter().find(|t| t.0 == tool).unwrap().2;
        let i = self.aim(tool, p).ok_or("Chỗ này không đặt được")?;
        let map = &mut self.sim.map;
        let taken = match tool {
            Tool::Road => map.edges[i].open,
            Tool::Median => {
                if !map.edges[i].open { return Err("Chưa có đường ở đây") }
                map.edges[i].median
            }
            Tool::Light => map.nodes[i].control != Control::None,
            Tool::Police => map.nodes[i].police,
        };
        if taken { return Err("Đã có rồi") }
        if self.budget < cost { return Err("Không đủ ngân sách") }
        self.budget -= cost;
        match tool {
            Tool::Road => {
                // Đường mới có sẵn dải phân cách, kẻo mở thêm đường lại thêm tai nạn.
                map.edges[i] = Edge { open: true, median: true };
                self.jam = (self.jam - RELIEF).max(0.0);
            }
            Tool::Median => map.edges[i].median = true,
            // Lệch pha theo vị trí để hai ngã tư kề nhau không cùng đỏ.
            Tool::Light => map.nodes[i].control = Control::timed((i % map.nx + i / map.nx) as f32 * 7.0),
            Tool::Police => map.nodes[i].police = true,
        }
        // Công trình có tác dụng ngay, đừng để số hiển thị giảm từ từ.
        match tool {
            Tool::Light => self.risk[i] = 0.0,
            Tool::Median => self.risk[map.nodes.len() + i] = 0.0,
            _ => {}
        }
        Ok(())
    }

    pub fn step(&mut self) {
        let calm = self.rush().is_none();
        self.time += DT;
        if calm && self.rush().is_some() {
            let map = &self.sim.map;
            let open: Vec<usize> = (0..map.nodes.len()).filter(|&n| map.linked(n)).collect();
            self.hub = open[self.sim.pick(open.len())];
        }
        self.note.1 = (self.note.1 - DT).max(0.0);
        self.spawn_in -= DT;
        if self.spawn_in <= 0.0 && self.sim.agents.len() < MAX_CARS {
            self.spawn_in = 1.0 / self.demand();
            let es: Vec<usize> = self.sim.map.open_edges().collect();
            let (mut a, mut b) = self.sim.map.ends(es[self.sim.pick(es.len())]);
            if self.sim.pick(2) == 0 { (a, b) = (b, a) }
            // Mỗi đợt cao điểm lại có nhiều người cùng đổ về một chỗ hơn.
            let crowd = (0.25 + self.wave() as f32 * 0.05).min(0.8);
            let dest = match self.rush() {
                Some((hub, t)) if t < 0.0 && self.sim.rand(0.0, 1.0) < crowd => hub,
                _ => self.sim.pick(self.sim.map.nodes.len()),
            };
            if dest != a && dest != b {
                let s = self.sim.rand(12.0, 30.0);
                self.sim.spawn(a, b, s, Some(dest));
            }
        }
        self.sim.step(DT);
        let before = self.sim.agents.len();
        self.sim.agents.retain(|a| !a.arrived);
        let done = (before - self.sim.agents.len()) as u32;
        // Cứ hai chuyến xong thu về một đồng thuế.
        self.budget += ((self.trips + done) / 2 - self.trips / 2) as i32;
        self.trips += done;
        self.roll_in -= DT;
        if self.roll_in <= 0.0 {
            self.roll_in = 1.0;
            self.roll_accidents();
            self.sample_heat();
        }
        self.scenes.iter_mut().for_each(|s| s.1 -= DT);
        self.scenes.retain(|s| s.1 > 0.0);
        let stuck = self.stuck() as f32 / self.sim.agents.len().max(20) as f32;
        let by = ((stuck - 0.12) * 0.12).max(-0.003) * DT;
        self.anger[1] += by.max(0.0);
        self.jam = (self.jam + by).clamp(0.0, 1.0);
    }

    /// Vì sao dân bức xúc, và ván sau nên làm gì.
    pub fn verdict(&self) -> [String; 2] {
        let crash = (self.anger[0] / (self.anger[0] + self.anger[1]).max(1e-6) * 100.0).round();
        let tip = if crash >= 50.0 {
            "Mẹo: bấm TAB xem nguy cơ tai nạn, đặt đèn và phân cách ở chỗ đỏ nhất."
        } else {
            "Mẹo: bấm TAB xem chỗ kẹt, thêm giây xanh cho hướng đông xe, mở đường."
        };
        [format!("Dân bức xúc vì: tai nạn {crash}%, kẹt xe {}%", 100.0 - crash), tip.into()]
    }

    /// Xác suất tai nạn mỗi giây, từng ngã tư rồi từng cạnh: ngã tư không đèn và đường không
    /// dải phân cách, càng nhiều xe đang chạy cắt hoặc ngược hướng nhau càng dễ.
    fn risk_now(&self) -> Vec<f32> {
        let map = &self.sim.map;
        let nodes = (0..map.nodes.len()).map(|n| {
            if map.nodes[n].control != Control::None { return 0.0 }
            let near = |horiz: bool| self.sim.agents.iter().filter(|a| {
                let d = a.bike.dir().abs();
                a.bike.pos.distance(map.pos(n)) < HW + 3.0 && (d.x > d.y) == horiz
            }).count();
            0.003 * (near(true) * near(false)) as f32
        });
        let edges = (0..map.edges.len()).map(|e| {
            if !map.edges[e].open || map.edges[e].median { return 0.0 }
            let (a, b) = map.ends(e);
            let on = |from: usize, to: usize| self.sim.agents.iter().filter(|x| (x.from, x.to) == (from, to) && x.bike.speed > 2.0).count();
            0.0002 * (on(a, b) * on(b, a)) as f32
        });
        nodes.chain(edges).collect()
    }

    fn roll_accidents(&mut self) {
        for (i, risk) in self.risk_now().into_iter().enumerate() {
            self.risk[i] += (risk - self.risk[i]) * SMOOTH;
            if risk == 0.0 || self.sim.rand(0.0, 1.0) > risk { continue }
            let map = &self.sim.map;
            let (at, police) = if i < map.nodes.len() {
                (map.pos(i), map.nodes[i].police)
            } else {
                let (a, b) = map.ends(i - map.nodes.len());
                (map.mid(i - map.nodes.len()), map.nodes[a].police || map.nodes[b].police)
            };
            // Có CSGT gần đó thì hiện trường được giải tỏa nhanh, dân bớt bức xúc.
            let (clear, anger) = if police { (3.0, 0.02) } else { (9.0, 0.05) };
            self.accidents += 1;
            self.jam += anger;
            self.anger[0] += anger;
            self.scenes.push((at, clear));
            for a in self.sim.agents.iter_mut().filter(|a| a.bike.pos.distance(at) < 3.5) { a.held = clear }
        }
    }

    /// Cộng dồn số xe đang ì trên từng khúc đường, tách theo chiều đi.
    fn sample_heat(&mut self) {
        let mut now = vec![0.0; self.heat.len()];
        let map = &self.sim.map;
        for a in &self.sim.agents {
            let along = a.bike.pos.distance(map.pos(a.from)) / S;
            let bin = ((along * BINS as f32) as usize).min(BINS - 1);
            let side = (a.from > a.to) as usize;
            now[(map.edge(a.from, a.to) * 2 + side) * BINS + bin] += (1.0 - a.bike.speed / a.vmax).max(0.0);
        }
        for (h, n) in self.heat.iter_mut().zip(now) { *h += (n - *h) * SMOOTH }
    }

    /// Nguy cơ tai nạn trong một phút tới (0..1) của ngã tư n.
    pub fn node_risk(&self, n: usize) -> f32 {
        1.0 - (1.0 - self.risk[n]).powi(60)
    }
    /// Như trên, cho cạnh e.
    pub fn edge_risk(&self, e: usize) -> f32 {
        self.node_risk(self.sim.map.nodes.len() + e)
    }

    /// Công trình `tool` làm được gì ở nút hoặc cạnh i, để người chơi cân nhắc trước khi đặt.
    pub fn effect(&self, tool: Tool, i: usize) -> String {
        let map = &self.sim.map;
        let pct = |r: f32| (r * 100.0).round();
        match tool {
            Tool::Road if map.edges[i].open => "Đường đã mở".into(),
            Tool::Road => {
                let (a, b) = map.ends(i);
                let way = map.hops(a, b).map_or("Nối hai khu chưa thông nhau".into(), |n| format!("Đi vòng {n} đoạn -> 1 đoạn"));
                format!("{way}, có sẵn phân cách, bức xúc -{:.0}%", RELIEF * 100.0)
            }
            Tool::Light if map.nodes[i].control != Control::None => "Bấm để chọn rồi +/-, hoặc lăn chuột, Q/E: chỉnh giây xanh".into(),
            Tool::Light => format!("Nguy cơ tai nạn {}%/phút -> 0%", pct(self.node_risk(i))),
            Tool::Median if !map.edges[i].open => "Chưa có đường ở đây".into(),
            Tool::Median if map.edges[i].median => "Đã phân cách: không còn đối đầu".into(),
            Tool::Median => format!("Nguy cơ đối đầu {}%/phút -> 0%", pct(self.edge_risk(i))),
            Tool::Police if map.nodes[i].police => "Đã có CSGT: giải tỏa 3 giây, cấm leo lề".into(),
            Tool::Police => "Giải tỏa tai nạn 9 -> 3 giây, bức xúc 5% -> 2%, cấm leo lề".into(),
        }
    }

    pub fn stuck(&self) -> usize {
        self.sim.agents.iter().filter(|a| a.wait > self.patience()).count()
    }

    /// Bot mở đường khi dân bức xúc, còn lại thì chặn chỗ nguy hiểm nhất so với giá tiền; dùng để test và chụp ảnh.
    pub fn bot_plan(&self) -> Option<(Tool, Vec2)> {
        let map = &self.sim.map;
        let road = (0..map.edges.len()).find(|&e| map.valid(e) && !map.edges[e].open).map(|e| (Tool::Road, map.mid(e)));
        if self.jam > 0.3 && road.is_some() { return road }
        let lights = (0..map.nodes.len())
            .filter(|&n| map.nodes[n].control == Control::None)
            .map(|n| (self.node_risk(n) / 60.0, Tool::Light, map.pos(n)));
        let medians = map.open_edges()
            .filter(|&e| !map.edges[e].median)
            .map(|e| (self.edge_risk(e) / 30.0, Tool::Median, map.mid(e)));
        lights.chain(medians).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1, x.2)).or(road)
    }
    pub fn bot(&mut self) {
        if let Some((tool, p)) = self.bot_plan() { let _ = self.build(tool, p); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_charges_once_and_rejects_invalid_spots() {
        let mut g = Game::new(0, 1);
        let mid = (g.sim.map.pos(1) + g.sim.map.pos(5)) / 2.0;
        assert!(g.build(Tool::Median, mid).is_err(), "chưa có đường");
        assert_eq!(g.budget, 150);
        assert_eq!(g.build(Tool::Road, mid), Ok(()));
        assert_eq!(g.budget, 80);
        assert_eq!(g.build(Tool::Road, mid), Err("Đã có rồi"));
        assert_eq!(g.build(Tool::Median, mid), Err("Đã có rồi"), "đường mới có sẵn dải phân cách");
        g.budget = 59;
        assert_eq!(g.build(Tool::Light, g.sim.map.pos(5)), Err("Không đủ ngân sách"));
        assert_eq!(g.budget, 59);
    }

    #[test]
    fn a_new_road_calms_people_but_never_below_zero() {
        let mut g = Game::new(0, 1);
        g.budget = 1000;
        let shut: Vec<Vec2> = CITIES[0].closed.iter().map(|&(a, b)| g.sim.map.mid(g.sim.map.edge(a, b))).collect();
        g.jam = 0.5;
        g.build(Tool::Road, shut[0]).unwrap();
        assert!((g.jam - 0.4).abs() < 1e-6);
        g.jam = 0.05;
        g.build(Tool::Road, shut[1]).unwrap();
        assert_eq!(g.jam, 0.0);
    }

    #[test]
    fn a_light_clears_the_risk_shown_at_its_junction() {
        let mut g = Game::new(0, 1);
        while g.time < 60.0 { g.step() }
        let n = (0..g.sim.map.nodes.len()).max_by(|&a, &b| g.node_risk(a).total_cmp(&g.node_risk(b))).unwrap();
        assert!(g.node_risk(n) > 0.0);
        assert!(g.heat.iter().sum::<f32>() > 0.0);
        g.build(Tool::Light, g.sim.map.pos(n)).unwrap();
        for _ in 0..600 {
            assert_eq!(g.node_risk(n), 0.0);
            g.step();
        }
    }

    fn play(city: usize, build: bool, secs: f32, seed: u64) -> Game {
        let mut g = Game::new(city, seed);
        while !g.over() && g.time < secs {
            if build { g.bot() }
            g.step();
        }
        println!("{} xe {} kẹt {} tai nạn {} xây={build}: {:.0}s, {} chuyến, kẹt {:.2}, ngân sách {}", CITIES[city].name, g.sim.agents.len(), g.stuck(), g.accidents, g.time, g.trips, g.jam, g.budget);
        g
    }

    #[test]
    fn a_finished_city_still_gets_harder_until_it_falls() {
        // Phố đã xây đủ ở phút đầu thì êm, còn ở phút thứ mười thì sập.
        let finished = |start: f32, secs: f32, city: usize| {
            let mut g = Game::new(city, 4);
            g.budget = 1_000_000;
            while g.bot_plan().is_some() { g.bot() }
            g.time = start;
            while !g.over() && g.time < start + secs { g.step() }
            println!("{} xây đủ từ {start}s: tới {:.0}s, kẹt {:.2}", CITIES[city].name, g.time, g.jam);
            g
        };
        std::thread::scope(|s| {
            for city in 0..CITIES.len() {
                s.spawn(move || assert!(finished(0.0, 200.0, city).jam < 0.1));
                s.spawn(move || assert!(finished(600.0, 300.0, city).over()));
            }
        });
    }

    #[test]
    fn the_verdict_names_the_bigger_cause() {
        let mut g = Game::new(0, 1);
        g.anger = [0.9, 0.3];
        assert!(g.verdict()[0].contains("tai nạn 75%, kẹt xe 25%") && g.verdict()[1].contains("đặt đèn"));
        g.anger = [0.2, 0.8];
        assert!(g.verdict()[0].contains("tai nạn 20%, kẹt xe 80%") && g.verdict()[1].contains("giây xanh"));
    }

    #[test]
    fn every_city_starts_connected() {
        for (i, c) in CITIES.iter().enumerate() {
            let map = Game::new(i, 1).sim.map;
            for n in 0..map.nodes.len() { assert!(map.hops(0, n).is_some(), "{}: không tới được ngã tư {n}", c.name) }
        }
    }

    #[test]
    fn tuning_only_works_on_an_existing_light() {
        let mut g = Game::new(0, 1);
        let p = g.sim.map.pos(5) + vec2(8.0, 1.0);
        assert!(!g.tune(p, 1.0));
        g.build(Tool::Light, p).unwrap();
        assert!(g.tune(p, 1.0));
        assert!(matches!(g.sim.map.nodes[5].control, Control::Timed { x, y, .. } if x == 10.0 && y == 9.0));
    }

    #[test]
    fn investing_in_the_city_beats_doing_nothing() {
        std::thread::scope(|s| {
            for (city, seed) in [(0, 4), (0, 5), (0, 6), (1, 4), (2, 4)] {
                s.spawn(move || {
                    let built = s.spawn(move || play(city, true, 480.0, seed));
                    let idle = play(city, false, 400.0, seed);
                    let built = built.join().unwrap();
                    assert!(idle.over(), "không làm gì mà phố vẫn ổn");
                    assert!(built.time > idle.time * 1.2, "xây dựng không giúp được gì");
                });
            }
        });
    }
}
