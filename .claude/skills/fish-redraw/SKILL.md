---
name: fish-redraw
description: Vẽ lại sprite cá pixel trong TinyWorld bằng ma trận ký tự hoặc thông số hình học hiện có. Dùng khi cần làm rõ dáng, viền, mắt, vây, hoa văn, bảng màu hay đổ bóng của một loài cá trong Sổ cá, Giỏ cá hoặc lúc kéo cá lên.
---

# Vẽ lại cá pixel TinyWorld

Thực hiện từ gốc repo. Phạm vi ghi của lượt vẽ gồm `art` hoặc `hand` của các loài được yêu cầu trong `scripts/fish/<nhóm>.mjs` và các mục tương ứng do bộ sinh ghi vào `packages/core/src/fish/`. Sprite chạy trong app vẫn theo định dạng `rows`, `fine` và `palette` hiện có.

## Vẽ

1. Tìm ID theo `fish.names` trong `packages/core/src/i18n/vi.json` hoặc `en.json`. Đọc định nghĩa loài và hình sinh ra. Lấy các hàng pixel, kích thước và bảng màu ở trạng thái đầu lượt làm mốc đối chiếu, kể cả khi working tree đã có thay đổi.
2. Giữ hướng quay phải, cỡ khung sau khi cắt viền trong suốt, và đặc điểm nhận dạng của loài. Dùng `art` để chỉnh tỷ lệ thân, vị trí vây hoặc màu khi hình dựng sẵn phù hợp. Dùng `hand(rows, palette)` khi cần đặt chính xác mắt, vây, sọc hay đường xương. Mỗi ký tự là một ô, `.` là trong suốt. Dùng `E` cho mắt và `W` cho điểm sáng cần giữ màu qua các biến thể.
3. Soát bóng đen trước để đọc được đầu, thân và đuôi. Chia màu thân thành các mảng tối, trung và sáng có độ tương phản thấy được ở cỡ nhỏ. Theo ánh sáng từ trên trái như các sprite lân cận. Chỉnh viền và các cụm pixel để vây tách khỏi thân, giữ pixel rời khi nó có vai trò rõ ràng như điểm sáng ở mắt. Với Cá sơn, đường xương và gân vây cần đọc được qua thân nhạt.
4. Xem bản trước và sau ở **cỡ thật** trước tiên (1 ô mịn = 1 điểm ảnh, như Sổ cá, Giỏ cá và lúc kéo cá lên ở pet 100%), trên nền sáng, nền xanh trời và nền tối; chỉ kết luận "rõ", "ổn" ở cỡ thật, chủ repo từng bắt lỗi cá nhạt, mờ đi mà ảnh phóng to vẫn trông gọn. Giữ viền dày 2 ô mịn (`refine()` đã giữ, đừng làm mảnh). Hoa văn nên là mảng rõ, không vụn. Muốn sừng, ngà thì dùng `barbels` chĩa ra trước (trường `beak` không có tác dụng). Loài rộng tối đa khoảng 40 cột (80 px lúc kéo lên). Dùng ảnh phóng to để tìm ô cần chỉnh. Kiểm tra ít nhất một biến thể màu nếu lượt vẽ đổi bảng màu hoặc các ô quanh mắt. Dựa vào phần còn khó đọc để sửa và xem lại.

## Sinh bảng và kiểm tra

Bộ sinh tự tạo `fine` từ hình nguồn. Xem mục [Cá trong pond-art](../pond-art/SKILL.md#cá) khi cần tra quy cách pixel hoặc bảng màu. Lệnh dưới đây dựng ảnh xem trước trên nền sáng vào thư mục tạm của repo. Dùng Sổ cá hoặc bản so sánh tạm từ cùng ma trận để soát thêm nền tối.

```powershell
New-Item -ItemType Directory -Force .cache/fish-redraw | Out-Null
node scripts/fish.mjs --preview .cache/fish-redraw/son.png --only=son --variants=moon,snow --cell=2
```

Khi đã chọn bản vẽ, sinh lại bảng và kiểm tra.

```powershell
node scripts/fish.mjs
node scripts/fish.mjs --check
pnpm test:sprites
```

Đối chiếu theo ID với mốc đầu lượt. Xác nhận các mục thay đổi thuộc đúng loài được yêu cầu, màu có trong bảng và hình sinh ra đúng kích thước. Báo ngắn các nét đã sửa và kết quả kiểm tra. Gửi ảnh so sánh nếu đã tạo để chủ repo duyệt phần mỹ thuật.

Nguồn tham khảo về cách vẽ [ma trận ký tự](https://github.com/junyudev/pixel-art/blob/main/skills/pixel-art/reference/small.md) và [soát hình pixel](https://github.com/Gamezxz/pixel-art-studio/blob/main/references/validations.md).
