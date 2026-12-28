# Quy Hoạch Phố

Xây đường, đặt đèn, dải phân cách và chốt CSGT để giữ một khu phố Sài Gòn không kẹt cứng.
Pixel art isometric, viết bằng Rust và macroquad.

![Ảnh game](docs/screenshot.png)

## Chạy

    cargo run --release
    cargo test --workspace

Trên Linux, muốn có tiếng thì cài `libasound2-dev` rồi thêm `--features alsa`. Windows, macOS và web có tiếng sẵn.

Mọi thao tác đều có nút trên màn hình, chơi được bằng chuột hoặc cảm ứng (nên xoay ngang điện thoại).

| Thao tác | Tác dụng |
|---|---|
| Bấm nút công trình hoặc 1-4, rồi bấm vào phố | xây; trên màn cảm ứng chạm lần đầu để xem tác dụng, chạm lại để xây |
| Chọn đèn, bấm vào nhánh đường ở ngã tư có đèn, rồi -/+ | chỉnh giây xanh (3-30) của trục đó; lăn chuột hoặc Q/E cũng được |
| TAB | đổi lớp bản đồ: thường, nguy cơ tai nạn, kẹt xe |
| Trái/phải, ENTER | đổi bản đồ, bắt đầu |
| SPACE, M | tua nhanh x3, tắt tiếng |
| O | tạm dừng: chơi lại, về màn đầu; cài đặt âm lượng hiệu ứng, âm lượng xe nền, gợi ý tác dụng, toàn màn hình (chỉ trên web) |

Chụp ảnh khi bot tự chơi (10 giây rồi thoát): `PHO_DEMO=10:shot.png cargo run --release`.
Thêm `PHO_MAP=1..3` để chọn bản đồ, `PHO_SKIP=giây` để bot chơi trước ngần ấy giây (số âm: chụp màn hình đầu).

## Bản web

    rustup target add wasm32-unknown-unknown
    cargo build --release --target wasm32-unknown-unknown
    cp target/wasm32-unknown-unknown/release/quy-hoach.wasm web/
    python3 -m http.server -d web

Trang đang chạy lấy từ nhánh `gh-pages`, chứa đúng nội dung thư mục `web/` sau khi build.

## Cấu trúc

- `pho/src/sim.rs`: mô phỏng giao thông không lane, không phụ thuộc cửa sổ.
- `pho/src/view.rs`: canvas pixel, phép chiếu isometric, vẽ xe và phố bằng code.
- `src/game.rs`: luật chơi, danh sách bản đồ, bot, test. `src/main.rs`: chuột, bàn phím, HUD, vòng lặp.
- `src/ui.rs`: nút bấm và bảng cài đặt. `src/sound.rs`: tổng hợp âm thanh bằng công thức.
- `src/store.rs`: lưu điểm cao và cài đặt (localStorage trên web, `~/.local/share/quy-hoach-pho/` trên Linux).
- `web/`: trang HTML; `mq_js_bundle.js` là tệp đi kèm macroquad 0.4.16 (MIT/Apache-2.0).

Phông VT323 theo giấy phép OFL (`pho/assets/OFL.txt`).

## Đã có

- Nhu cầu đi lại tăng dần, thuế theo chuyến xe, bốn loại công trình, tai nạn ở ngã tư không đèn
  và đường không dải phân cách, CSGT giải tỏa nhanh, thua khi mức bức xúc đầy.
- Mở đường làm dân nguôi ngay 10% bức xúc và có sẵn dải phân cách. Màn thua cho biết dân bức xúc vì đâu.
- Trỏ vào chỗ sắp xây để xem tác dụng; lớp nguy cơ tai nạn mỗi phút và bản đồ nhiệt kẹt xe theo từng chiều.
- Giờ cao điểm mỗi 75 giây dồn xe về một ngã tư, đợt sau đông hơn đợt trước; dân thiếu kiên nhẫn dần
  nên phố xây đủ rồi vẫn khó lên, phải chỉnh chu kỳ đèn.
- Ba bản đồ: Phố Cũ, Bờ Kênh, Đô Thị Mới. Điểm cao lưu riêng từng bản đồ.
