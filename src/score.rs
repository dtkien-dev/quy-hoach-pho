//! Điểm cao từng bản đồ: localStorage trên web, một tệp văn bản nhỏ trên máy tính.
use crate::game::CITIES;

pub type Best = [u32; CITIES.len()];

#[cfg(target_arch = "wasm32")]
mod store {
    use super::Best;
    // Định nghĩa trong web/index.html.
    extern "C" {
        fn pho_load(city: u32) -> u32;
        fn pho_save(city: u32, trips: u32);
    }
    pub fn load() -> Best {
        std::array::from_fn(|i| unsafe { pho_load(i as u32) })
    }
    pub fn save(best: &Best) {
        for (i, &b) in best.iter().enumerate() { unsafe { pho_save(i as u32, b) } }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use super::Best;
    use std::path::{Path, PathBuf};

    fn path() -> Option<PathBuf> {
        let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = var("XDG_DATA_HOME").or_else(|| var("APPDATA")).or_else(|| Some(var("HOME")?.join(".local/share")))?;
        Some(dir.join("quy-hoach-pho/diem-cao.txt"))
    }
    pub fn load() -> Best {
        path().map_or(Best::default(), |p| read(&p))
    }
    pub fn save(best: &Best) {
        let Some(p) = path() else { return };
        if let Err(e) = write(&p, best) { eprintln!("Không lưu được điểm cao vào {}: {e}", p.display()) }
    }
    /// Mỗi dòng một bản đồ; dòng thiếu hoặc hỏng tính là 0.
    pub(super) fn read(p: &Path) -> Best {
        let s = std::fs::read_to_string(p).unwrap_or_default();
        let mut lines = s.lines();
        std::array::from_fn(|_| lines.next().and_then(|l| l.trim().parse().ok()).unwrap_or(0))
    }
    pub(super) fn write(p: &Path, best: &Best) -> std::io::Result<()> {
        if let Some(dir) = p.parent() { std::fs::create_dir_all(dir)? }
        std::fs::write(p, best.map(|b| format!("{b}\n")).concat())
    }
}

pub use store::{load, save};

#[cfg(test)]
mod tests {
    use super::store::{read, write};

    #[test]
    fn best_scores_survive_a_round_trip_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("pho-diem-{}", std::process::id()));
        let p = dir.join("con/diem-cao.txt");
        assert_eq!(read(&p), [0, 0, 0]);
        write(&p, &[1200, 0, 35]).unwrap();
        assert_eq!(read(&p), [1200, 0, 35]);
        std::fs::write(&p, "abc\n7").unwrap();
        assert_eq!(read(&p), [0, 7, 0]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
