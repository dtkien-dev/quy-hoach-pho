# Quy Hoạch Phố

Xây đường, đặt đèn, dải phân cách và chốt CSGT để giữ một khu phố Sài Gòn không kẹt cứng.
Pixel art isometric, viết bằng Rust và macroquad.

![Ảnh game](docs/screenshot.png)

## Chạy

    cargo run --release
    cargo test --workspace

Điều khiển: phím 1-4 chọn công trình, click để đặt, SPACE tua nhanh x3.

Chụp ảnh khi bot tự chơi (10 giây rồi thoát): `PHO_DEMO=10:shot.png cargo run --release`

## Cấu trúc

- `pho/src/sim.rs`: mô phỏng giao thông không lane, không phụ thuộc cửa sổ.
- `pho/src/view.rs`: canvas pixel, phép chiếu isometric, vẽ xe và phố bằng code.
- `src/game.rs`: luật chơi, bot, test. `src/main.rs`: chuột, bàn phím, HUD, vòng lặp.

Phông VT323 theo giấy phép OFL (`pho/assets/OFL.txt`).

## Đã có

Nhu cầu đi lại tăng dần, thuế theo chuyến xe, bốn loại công trình, tai nạn ở ngã tư không đèn
và đường không dải phân cách, CSGT giải tỏa nhanh, thua khi mức bức xúc đầy.

## Chưa có

Âm thanh, lưu điểm cao, nhiều bản đồ, chỉnh chu kỳ đèn, độ khó tăng tiếp khi đã xây đủ.
