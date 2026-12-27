//! Luật chơi của Quy Hoạch Phố: xây đường, đặt đèn, dải phân cách, chốt CSGT.
use macroquad::prelude::*;
use pho::sim::*;

pub const DT: f32 = 1.0 / 60.0;
const MAX_CARS: usize = 420;
/// Xe chờ lâu hơn ngần này giây là đang kẹt.
const STUCK: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Road,
    Light,
    Median,
    Police,
}

pub const TOOLS: [(Tool, &str, i32); 4] = [
    (Tool::Road, "Mở đường", 120),
    (Tool::Light, "Đèn tín hiệu", 60),
    (Tool::Median, "Dải phân cách", 40),
    (Tool::Police, "Chốt CSGT", 50),
];

pub struct Game {
    pub sim: Sim,
    pub budget: i32,
    pub trips: u32,
    /// Mức kẹt 0..1, đầy là thua.
    pub jam: f32,
    pub time: f32,
    pub note: (String, f32),
    pub accidents: u32,
    /// Chỗ vừa có tai nạn và số giây còn hiện dấu.
    pub scenes: Vec<(Vec2, f32)>,
    spawn_in: f32,
    roll_in: f32,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut map = Map::grid(4, 3);
        // Phố ban đầu thiếu vài đoạn đường để người chơi tự nối.
        for (a, b) in [(1, 5), (6, 10), (4, 5), (2, 3)] {
            let e = map.edge(a, b);
            map.edges[e].open = false;
        }
        Game { sim: Sim::new(map, seed), budget: 150, trips: 0, jam: 0.0, time: 0.0, note: (String::new(), 0.0), accidents: 0, scenes: vec![], spawn_in: 0.0, roll_in: 1.0 }
    }

    pub fn over(&self) -> bool {
        self.jam >= 1.0
    }

    /// Số chuyến xe mới mỗi giây; tăng dần theo thời gian.
    pub fn demand(&self) -> f32 {
        2.0 + self.time * 0.035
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
                .map(|e| { let (a, b) = map.ends(e); (e, (map.pos(a) + map.pos(b)) / 2.0) })
                .map(|(e, m)| (e, m.distance(p)))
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
            Tool::Road => map.edges[i].open = true,
            Tool::Median => map.edges[i].median = true,
            // Lệch pha theo vị trí để hai ngã tư kề nhau không cùng đỏ.
            Tool::Light => map.nodes[i].control = Control::Timed((i % map.nx + i / map.nx) as f32 * 7.0),
            Tool::Police => map.nodes[i].police = true,
        }
        Ok(())
    }

    pub fn step(&mut self) {
        self.time += DT;
        self.note.1 = (self.note.1 - DT).max(0.0);
        self.spawn_in -= DT;
        if self.spawn_in <= 0.0 && self.sim.agents.len() < MAX_CARS {
            self.spawn_in = 1.0 / self.demand();
            let es: Vec<usize> = self.sim.map.open_edges().collect();
            let (mut a, mut b) = self.sim.map.ends(es[self.sim.pick(es.len())]);
            if self.sim.pick(2) == 0 { (a, b) = (b, a) }
            let dest = self.sim.pick(self.sim.map.nodes.len());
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
        }
        self.scenes.iter_mut().for_each(|s| s.1 -= DT);
        self.scenes.retain(|s| s.1 > 0.0);
        let stuck = self.stuck() as f32 / self.sim.agents.len().max(20) as f32;
        self.jam = (self.jam + ((stuck - 0.12) * 0.12).max(-0.003) * DT).clamp(0.0, 1.0);
    }

    /// Mỗi giây: ngã tư không đèn và đường không dải phân cách có thể xảy ra tai nạn,
    /// càng nhiều xe đang chạy ngược hướng nhau càng dễ.
    fn roll_accidents(&mut self) {
        let map = &self.sim.map;
        let mut hits = vec![];
        for n in (0..map.nodes.len()).filter(|&n| map.nodes[n].control == Control::None) {
            let c = map.pos(n);
            let near = |horiz: bool| self.sim.agents.iter().filter(|a| {
                let d = a.bike.dir().abs();
                a.bike.pos.distance(c) < HW + 3.0 && (d.x > d.y) == horiz
            }).count();
            hits.push((c, 0.004 * (near(true) * near(false)) as f32, map.nodes[n].police));
        }
        for e in map.open_edges().filter(|&e| !map.edges[e].median) {
            let (a, b) = map.ends(e);
            let on = |from: usize, to: usize| self.sim.agents.iter().filter(|x| (x.from, x.to) == (from, to) && x.bike.speed > 2.0).count();
            let police = map.nodes[a].police || map.nodes[b].police;
            hits.push(((map.pos(a) + map.pos(b)) / 2.0, 0.0001 * (on(a, b) * on(b, a)) as f32, police));
        }
        for (at, risk, police) in hits {
            if self.sim.rand(0.0, 1.0) > risk { continue }
            // Có CSGT gần đó thì hiện trường được giải tỏa nhanh, dân bớt bức xúc.
            let (clear, anger) = if police { (3.0, 0.02) } else { (9.0, 0.05) };
            self.accidents += 1;
            self.jam += anger;
            self.scenes.push((at, clear));
            for a in self.sim.agents.iter_mut().filter(|a| a.bike.pos.distance(at) < 3.5) { a.held = clear }
        }
    }

    pub fn stuck(&self) -> usize {
        self.sim.agents.iter().filter(|a| a.wait > STUCK).count()
    }

    /// Bot đặt đèn ở ngã tư đông nhất, rồi dải phân cách ở đoạn đông nhất; dùng để test và chụp ảnh.
    pub fn bot(&mut self) {
        let map = &self.sim.map;
        let cars = |f: &dyn Fn(&Agent) -> bool| self.sim.agents.iter().filter(|a| f(a)).count();
        let node = (0..map.nodes.len())
            .filter(|&n| map.nodes[n].control == Control::None)
            .max_by_key(|&n| cars(&|a| a.to == n));
        let edge = map.open_edges()
            .filter(|&e| !map.edges[e].median)
            .max_by_key(|&e| cars(&|a| map.edge(a.from, a.to) == e));
        let (tool, p) = match (node, edge) {
            (Some(n), _) => (Tool::Light, map.pos(n)),
            (_, Some(e)) => { let (a, b) = map.ends(e); (Tool::Median, (map.pos(a) + map.pos(b)) / 2.0) }
            _ => return,
        };
        let _ = self.build(tool, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_charges_once_and_rejects_invalid_spots() {
        let mut g = Game::new(1);
        let mid = (g.sim.map.pos(1) + g.sim.map.pos(5)) / 2.0;
        assert!(g.build(Tool::Median, mid).is_err(), "chưa có đường");
        assert_eq!(g.budget, 150);
        assert_eq!(g.build(Tool::Road, mid), Ok(()));
        assert_eq!(g.budget, 30);
        assert_eq!(g.build(Tool::Road, mid), Err("Đã có rồi"));
        assert_eq!(g.build(Tool::Light, g.sim.map.pos(5)), Err("Không đủ ngân sách"));
        assert_eq!(g.budget, 30);
    }

    fn play(build: bool, secs: f32, seed: u64) -> Game {
        let mut g = Game::new(seed);
        while !g.over() && g.time < secs {
            if build { g.bot() }
            g.step();
        }
        println!("xe {} kẹt {} tai nạn {} xây={build}: {:.0}s, {} chuyến, kẹt {:.2}, ngân sách {}", g.sim.agents.len(), g.stuck(), g.accidents, g.time, g.trips, g.jam, g.budget);
        g
    }

    #[test]
    fn investing_in_the_city_beats_doing_nothing() {
        std::thread::scope(|s| {
            for seed in [4, 5, 6] {
                s.spawn(move || {
                    let idle = play(false, 450.0, seed);
                    let built = play(true, 450.0, seed);
                    assert!(idle.over(), "không làm gì mà phố vẫn ổn");
                    assert!(built.time > idle.time * 1.2, "xây dựng không giúp được gì");
                });
            }
        });
    }
}
