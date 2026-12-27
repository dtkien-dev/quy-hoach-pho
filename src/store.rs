//! Lưu dữ liệu nhỏ giữa các lần chơi, mỗi tên là một dãy số: localStorage trên web, tệp văn bản trên máy tính.

/// Tên các dãy số được lưu; web/index.html giữ cùng thứ tự.
#[derive(Clone, Copy)]
pub enum Name {
    Best,
    Settings,
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::Name;
    // Định nghĩa trong web/index.html; -1 là chưa lưu.
    extern "C" {
        fn pho_load(name: u32, i: u32) -> i32;
        fn pho_save(name: u32, i: u32, value: u32);
        fn pho_fullscreen(toggle: u32) -> u32;
    }
    pub fn load<const N: usize>(name: Name) -> [Option<u32>; N] {
        std::array::from_fn(|i| unsafe { pho_load(name as u32, i as u32) }.try_into().ok())
    }
    pub fn save(name: Name, values: &[u32]) {
        for (i, &v) in values.iter().enumerate() { unsafe { pho_save(name as u32, i as u32, v) } }
    }
    pub fn fullscreen(toggle: bool) -> Option<bool> {
        match unsafe { pho_fullscreen(toggle as u32) } { 0 => None, s => Some(s == 2) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::Name;
    use std::path::{Path, PathBuf};

    fn path(name: Name) -> Option<PathBuf> {
        let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = var("XDG_DATA_HOME").or_else(|| var("APPDATA")).or_else(|| Some(var("HOME")?.join(".local/share")))?;
        let file = match name { Name::Best => "diem-cao.txt", Name::Settings => "cai-dat.txt" };
        Some(dir.join("quy-hoach-pho").join(file))
    }
    pub fn load<const N: usize>(name: Name) -> [Option<u32>; N] {
        path(name).map_or([None; N], |p| read(&p))
    }
    pub fn save(name: Name, values: &[u32]) {
        let Some(p) = path(name) else { return };
        if let Err(e) = write(&p, values) { eprintln!("Không lưu được vào {}: {e}", p.display()) }
    }
    /// Miniquad trên Linux không thoát được toàn màn hình, nên bản máy tính để hệ điều hành lo.
    pub fn fullscreen(_toggle: bool) -> Option<bool> {
        None
    }
    /// Mỗi dòng một số; dòng thiếu hoặc hỏng coi như chưa lưu.
    pub(super) fn read<const N: usize>(p: &Path) -> [Option<u32>; N] {
        let s = std::fs::read_to_string(p).unwrap_or_default();
        let mut lines = s.lines();
        std::array::from_fn(|_| lines.next().and_then(|l| l.trim().parse().ok()))
    }
    pub(super) fn write(p: &Path, values: &[u32]) -> std::io::Result<()> {
        if let Some(dir) = p.parent() { std::fs::create_dir_all(dir)? }
        std::fs::write(p, values.iter().map(|v| format!("{v}\n")).collect::<String>())
    }
}

pub use imp::{load, save};
/// Đang toàn màn hình hay không, đổi trạng thái nếu `toggle`; None là nền tảng không hỗ trợ.
pub use imp::fullscreen;

/// Lựa chọn của người chơi. Âm lượng tính theo nấc 0..=10.
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub sfx: u32,
    pub hum: u32,
    /// Hiện tác dụng công trình ở chỗ đang trỏ.
    pub tips: bool,
}

impl Settings {
    pub fn load() -> Self {
        Self::from(load(Name::Settings))
    }
    fn from([sfx, hum, tips]: [Option<u32>; 3]) -> Self {
        let level = |v: Option<u32>| v.unwrap_or(7).min(10);
        Settings { sfx: level(sfx), hum: level(hum), tips: tips != Some(0) }
    }
    pub fn save(&self) {
        save(Name::Settings, &[self.sfx, self.hum, self.tips as u32]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use imp::{read, write};

    #[test]
    fn saved_numbers_survive_a_round_trip_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("pho-luu-{}", std::process::id()));
        let p = dir.join("con/so.txt");
        assert_eq!(read(&p), [None; 3]);
        write(&p, &[1200, 0, 35]).unwrap();
        assert_eq!(read(&p), [Some(1200), Some(0), Some(35)]);
        std::fs::write(&p, "abc\n7").unwrap();
        assert_eq!(read(&p), [None, Some(7), None]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_fall_back_to_sane_values() {
        assert_eq!(Settings::from([None; 3]), Settings { sfx: 7, hum: 7, tips: true });
        assert_eq!(Settings::from([Some(0), Some(99), Some(0)]), Settings { sfx: 0, hum: 10, tips: false });
    }
}
