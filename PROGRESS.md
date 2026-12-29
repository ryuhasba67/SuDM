# Tiến độ Su Download Manager

## 30/12/2026 · Chuẩn bị phát hành v0.3.0

- Đã đối chiếu kho ryuhasba67/SuDM trên GitHub. Nhánh main ở 938edc0, bản mới nhất v0.2.14, chưa có tag v0.3.0. Đã xác minh lại SHA-256 của gói thử. Chuẩn bị đẩy main cùng tag v0.3.0 để GitHub Actions kiểm thử, đóng gói và kiểm tra SHA-256 của ZIP trên GitHub trước khi công bố. Kết quả phát hành cần xác nhận riêng trên GitHub.

## 30/12/2026 · SuDM 0.3.0, hoàn thiện giao diện và kiểm thử tổng thể

- Danh sách chính chỉ sao chép tác vụ ở các hàng đang hiển thị. Hộp thoại lấy đúng tác vụ được chọn. Khi nhập nhiều liên kết, tra URL đang chờ bằng tập hợp, gồm cả liên kết đang xác minh. Giữ lọc, tìm kiếm, sắp xếp và thứ tự ưu tiên. Hiện thời gian ước tính còn lại, tốc độ cao nhất trong 60 giây và giá trị khi rê chuột lên biểu đồ. Thêm nhãn Thu gọn khi đủ chỗ. Ngoài khung giờ, nút xác nhận hiện giờ dự kiến.
- Ẩn mã ghép nối và báo khi đã sao chép. Dấu chấm cạnh Tiện ích trình duyệt cho biết trạng thái cổng hoặc phiên bản tiện ích đã gửi yêu cầu gần nhất. Popup có Thử lại, Bỏ chọn và giữ lựa chọn còn hợp lệ trên cùng trang khi quét lại. Bỏ kết quả cũ đến muộn. Kiểm tra khớp phiên bản manifest và Cargo.toml.
- Đối chiếu mã 0.2.14 từ commit 938edc0 trong target/qa-0300/baseline với 0.3.0. Cùng bài `cargo test --release --locked --offline history_frame_time -- --ignored --nocapture`, danh sách 5.000 tệp × 16 phần, egui 1160 × 740, bỏ 5 khung đầu rồi đo 40 khung. Trung vị 9,849 ms và 0,205 ms. Phân vị 95 là 13,911 ms và 0,318 ms. Chỉ đo egui chuẩn bị khung hình, chưa tính vẽ điểm ảnh trên Windows.
- Cùng bài `large_direct -- --ignored --nocapture` ở cả hai bản. Nguồn mô phỏng 96 MiB/s, ổ đĩa thật, 16 luồng, 6.900.000.000 byte. 0.2.14 mất tổng 70,278 giây, bước cuối 0,704 giây, khoảng trống ghi dài nhất 1.943,2 ms. 0.3.0 lần lượt 70,368 giây, 0,383 giây và 1.936,3 ms. Đọc lại khớp từng byte. Mỗi bản một lần chạy, chưa đủ kết luận tăng tốc tải. Giữ ghi trực tiếp, mặc định 8 luồng và tối đa 16.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (68 đạt, 16 bỏ qua mặc định), `cargo build --release --locked --offline`, `git diff --check`. Đạt 3 bài `https_ -- --ignored --nocapture --test-threads=1`, gồm tải ZIP công khai 258.833.266 byte đúng SHA-256 ở 8 luồng 33,5 MiB/s và 16 luồng 32,0 MiB/s. Đạt 3 bài `media_fixture -- --ignored` với dữ liệu tự tạo. Đạt Deno `check --cached-only` và `run --cached-only --allow-read tools/check-ui.js` với DENO_DIR trỏ tới target/denocache. Dùng DOM và sự kiện Chromium mô phỏng. Thử /status, /prompt, xác nhận từng tệp và 10 tệp, tạm dừng và tiếp tục bằng tiny_http::TestRequest và egui.
- Chạy EXE trong hồ sơ tạm riêng. Kiểm tra cửa sổ chính, Lịch tải, cửa sổ luôn nổi, mở lại màn hình chính và hộp thoại ghép nối. Tải HTTPS hai tệp từ hàng đợi mẫu, dừng tệp windows-0.62.2.crate ở 3.149.153 byte sau khi config.json đã xong. Bấm tiếp tục, xác minh 9.360.572 byte đúng SHA-256.
- Dùng bản sao `tools/package.ps1 -Draft -Offline` trỏ đầu ra riêng tới target/qa-0300. Đạt `packaged_update --ignored` và 5 ca `tools/test-update.ps1 -Draft`. Sáu bản sao 0.2.14 đến 0.2.19 đều nâng lên 0.3.0 khớp 24/24 tệp. Đã so sánh 24 tệp sau khi giải nén vào dist/0.3.0/SuDM. Gói dist/0.3.0/SuDM-Windows-x64.zip dài 223.650.509 byte, SHA-256 `6e9cc9fe5d84b603690492c6a03330898b6c47baa5d83acd86c5a7f80a4c4f64`. Có SHA256.txt và ảnh SuDM-0.3.0.png bên cạnh.
- `paired_bridge -- --ignored` lỗi Windows 10013 khi kết nối localhost. Cửa sổ thử báo không mở được cổng 47821. Chrome và Edge chạy không giao diện không tạo được ảnh popup. Chưa xác nhận tiện ích trên trình duyệt ghép nối thật hoặc cho Windows ngủ hay tắt máy thật. Xem các mục còn mở trong [lộ trình](ROADMAP.md). Không cài đè, tạo tag hay phát hành.

## 30/12/2026 · SuDM 0.2.19, lịch tải và cửa sổ thu gọn

- Thêm nút **Lịch tải** trên thanh công cụ. Dùng giờ Windows, tính từ phút bắt đầu đến trước phút kết thúc, hỗ trợ qua nửa đêm. Ngoài giờ, dừng tác vụ đang tải bằng cơ chế lưu tiến độ hiện có, chờ luồng dừng rồi xếp hàng lại. Giữ nguyên lượt tự tạm dừng. Khi thoát có lịch, đánh dấu các lượt đủ điều kiện để tiếp tục khi mở lại. Không lưu đề xuất đổi liên kết hay nơi lưu.
- Ngủ hoặc tắt máy mặc định tắt, chỉ bật một lần cho hàng đợi đang chạy hoặc chờ, không lưu khi mở lại. Đếm ngược 60 giây ở cửa sổ chính sau khi tất cả lượt tải thành công. Cho hủy, không ép đóng ứng dụng. Thêm tệp, yêu cầu mới từ trình duyệt, tạm dừng, lỗi cuối cùng hoặc thoát sẽ hủy. Bản kiểm thử chặn lời gọi nguồn thật.
- Cửa sổ thu gọn 348 × 92 luôn nổi hiển thị tổng tốc độ, số lượt tải, tên tệp và tiến độ. Đã chạy EXE đóng gói với LOCALAPPDATA riêng trong target/qa-0219, kiểm tra giao diện lịch tải, thuộc tính luôn nổi và mở lại cửa sổ chính. Thử lịch thật lúc 00:16 trên bản portable. Không có tệp trước giờ, sau đó tải windows-0.62.2.crate qua HTTPS 8 luồng, hoàn tất lúc 00:16:04, 9.360.572 byte đúng SHA-256. Ảnh cửa sổ nhỏ chuyển từ chờ đến 00:16 sang 35,8% ở 2,0 MB/s.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (67 đạt, 14 bỏ qua mặc định), `cargo build --release --locked --offline`, `git diff --check`. Đã thử biên 1.440 phút, dừng thủ công giữa lúc tự dừng, lưu và mở lại hàng đợi, chỉ thực hiện một lần, từ chối lệnh quá hạn, hủy bằng nút trên egui 880 × 565 và cửa sổ thu gọn ở hai giao diện. Đạt thêm `media_fixture -- --ignored` (3), `https_download -- --ignored` (1), Deno `check --cached-only` và `run --cached-only --allow-read tools/check-ui.js` với DENO_DIR trỏ tới target/denocache.
- Đóng gói bằng bản sao `tools/package.ps1 -Draft -Offline` có đầu ra riêng tại target/qa-0219. Đạt `packaged_update --ignored`, đối chiếu EXE và tiện ích, 5 ca `tools/test-update.ps1 -Draft` và nâng cấp từ từng bản sao 0.2.14 đến 0.2.18, khớp 24/24 tệp mỗi lần. Gói `dist/0.2.19/SuDM-Windows-x64.zip` dài 223.638.697 byte. SHA-256 `c370fe42ea9d308baee2e31b995e88539d5f7e318a26a18c31b5439d4bc9b297` khớp với gói đã thử và đã ghi vào SHA256.txt.
- `paired_bridge -- --ignored` vẫn lỗi Windows 10013 ở kết nối localhost. Chưa thử ghép nối Chrome/Edge thật, cho máy ngủ hay tắt máy thật, dừng tải đúng giờ kết thúc qua mạng thật hoặc nhiều màn hình khác DPI. Không cài đè, tạo tag hoặc phát hành. Mốc tiếp theo là 0.3.0 trong [lộ trình](ROADMAP.md).

## 29/12/2026 · SuDM 0.2.18, băng thông và hàng đợi

- Đặt giới hạn chung cạnh biểu đồ, đặt giới hạn riêng và ưu tiên khi thêm hoặc trong chi tiết lượt tải. HTTP dùng chung hạn mức giữa các luồng và áp dụng thay đổi khi đang tải. Với yt-dlp, dành một phần hạn mức chung theo số lượt song song, giảm xuống một luồng tải đoạn khi bật giới hạn. Cần tạm dừng yt-dlp để đổi giới hạn. Hàng đợi cũ mặc định không giới hạn và ưu tiên bình thường.
- Thêm Ctrl+Shift+N để dán nhiều liên kết hoặc nối TXT UTF-8, tối đa 256 KiB và 128 liên kết mới. Lọc trùng, hiển thị số mục bị bỏ qua, chọn thư mục, đánh số từ 001, tải tự động hoặc để tạm dừng chờ Tiếp tục. Xét ưu tiên khi có chỗ trống, giữ thứ tự thêm trong cùng mức, bỏ qua lượt chưa đến thời điểm thử lại.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (61 đạt, 14 bỏ qua mặc định), `cargo build --release --locked --offline`, Deno `check --cached-only`, `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` và `git diff --check`. Thử egui 880 × 565 với nút giới hạn, dán nhiều URL, lọc trùng, đánh số, xếp hàng rồi đổi ưu tiên từ chi tiết. Thử TXT có BOM và CRLF, tệp quá lớn, sai mã hóa, tên không hợp lệ, ngưỡng 128 và 129 mục, giữ thư mục và đuôi tệp. Kiểm tra nạp hàng đợi cũ, lưu và đọc lại thiết lập mới, đổi giới hạn khi đang đọc và tạm dừng.
- Lần đo cuối trên dữ liệu giả lập, 2 tệp × 4 luồng đạt tổng 252,1 KiB/s với trần chung 256 KiB/s. Một tệp 4 luồng đạt 126,2 KiB/s với trần riêng 128 KiB/s và trần chung 512 KiB/s. Đạt 3 bài `cargo test --release --locked --offline https_ -- --ignored --test-threads=1 --nocapture`. Tải thật từ static.crates.io qua 8 luồng đạt 1.969,1 KiB/s với trần riêng 2.048 KiB/s, đúng SHA-256. ZIP công khai không đặt trần đạt 30,2 MiB/s với 8 luồng và 31,5 MiB/s với 16 luồng. Đạt 3 bài `cargo test --release --locked --offline media_fixture -- --ignored`, có mẫu HLS tự tạo đặt giới hạn 128 KiB/s, xác nhận đầu ra có hình và tiếng.
- Gói thử `dist/0.2.18/SuDM-Windows-x64.zip` gồm 223.616.707 byte. Đối chiếu SHA-256 `855c08cf26e642b60a15191b27ea708752ed1363c6edd64cbf1f2a4652b82db0` và lưu `SHA256.txt` cạnh ZIP. Dùng bản sao `tools/package.ps1 -Draft -Offline` có đầu ra riêng tại target/qa-0218. Đạt `packaged_update --ignored`, kiểm tra phiên bản EXE, đối chiếu tiện ích và 5 ca `tools/test-update.ps1 -Draft`. Nâng cấp trực tiếp từ từng bản sao 0.2.14, 0.2.15, 0.2.16 và 0.2.17 đều khớp SHA-256 đủ 24 tệp.
- Bài riêng `paired_bridge -- --ignored` vẫn bị Windows chặn kết nối localhost với mã 10013. Chưa thử Chrome hoặc Edge ghép nối thật, chọn TXT qua hộp thoại Windows hay đo trần khi HTTP và HLS tải đồng thời qua mạng thật. Chưa mở EXE mới trên hồ sơ đang dùng, cài đè, tạo tag hoặc phát hành. Tiếp theo là 0.2.19 trong [lộ trình](ROADMAP.md).

## 29/12/2026 · SuDM 0.2.17, khôi phục liên kết và đổi nơi lưu

- Tại chi tiết lượt tải tạm dừng hoặc gặp lỗi, có thể mở trang nguồn, thay liên kết HTTP/HTTPS trực tiếp hoặc đổi nơi lưu. Tiện ích gửi địa chỉ trang nguồn nếu có, bỏ truy vấn và phần sau dấu #. Khi không có trang nguồn của tệp trực tiếp, mở trang chủ. URL đề xuất chỉ nằm trong bộ nhớ tới khi kiểm tra đạt. Lượt có dữ liệu cũ cần mốc hợp lệ, Range, cùng dung lượng và ETag mạnh. Nếu cùng nguồn và đường dẫn, đối chiếu tối đa 64 KiB đầu mỗi phần. Nếu đổi nguồn hoặc đường dẫn, so sánh toàn bộ số byte đã lưu.
- Lỗi mạng tạm thời và một số mã HTTP được thử lại theo lịch tối đa 6 lần. Trong lúc chờ, nhường chỗ cho tệp khác. Cho biết khả năng tải tiếp và thời gian chờ thử lại. Kiểm tra dung lượng theo ổ khi biết kích thước. Khi đổi nơi lưu, sao chép các đoạn HTTP có mốc hợp lệ và kiểm tra mốc mới trước khi dọn bản cũ. Dữ liệu media và tệp tạm không có mốc hợp lệ vẫn ở nơi cũ nếu thư mục đã có dữ liệu.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (56 đạt, 14 bỏ qua mặc định), `cargo build --release --locked --offline`, Deno `check --cached-only`, `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` và `git diff --check`. Đã thử nút thay liên kết và ô nhập che địa chỉ trong egui 880 × 565, kiểm tra trạng thái hàng đợi, HTTP tạm thời và vĩnh viễn, Retry-After, tạm dừng trong lúc chờ, đổi thư mục từ D sang C, từ chối ghi vào thư mục tạm đã tồn tại. Mô phỏng dung lượng thiếu trên một và hai ổ, đọc chỗ trống thật qua Windows.
- Đạt 3 bài `cargo test --release --locked --offline media_fixture -- --ignored` và 3 bài `cargo test --release --locked --offline https_ -- --ignored --test-threads=1`. Với tệp công khai trên static.crates.io, dùng URL cũ giả lập hết hạn và lưu trước 128 KiB. Cố ý đổi một byte, SuDM từ chối URL mới, giữ URL cũ và phần tải. Khôi phục byte rồi thay liên kết, tải tiếp và đối chiếu đúng SHA-256. Tải ZIP GitHub bằng 8 và 16 luồng đều đạt.
- Gói thử `dist/0.2.17/SuDM-Windows-x64.zip` gồm 223.585.155 byte, SHA-256 `80a63a525df01a946c8ad485e2d3971feb22dc7b1b57ef36e3a7d6bc49abeb71`. Chạy bản sao `tools/package.ps1 -Draft -Offline` với đầu ra riêng trong target/qa-0217. Đạt `packaged_update --ignored`, kiểm tra phiên bản EXE và tiện ích, đối chiếu nội dung tiện ích, 5 ca `tools/test-update.ps1 -Draft` và nâng cấp trực tiếp từ ba bản sao 0.2.14, 0.2.15, 0.2.16. Mỗi lần kiểm tra đủ 24 tệp bằng SHA-256.
- `paired_bridge -- --ignored` vẫn bị Windows chặn kết nối localhost, lỗi 10013. Chưa thử mở trang nguồn từ trình duyệt ghép nối, ngắt mạng vật lý hoặc làm đầy ổ thật. Chưa mở EXE mới trên hồ sơ đang dùng, cài đè, tạo tag hoặc phát hành. Xem [lộ trình](ROADMAP.md).

## 29/12/2026 · SuDM 0.2.16, chọn chất lượng video và âm thanh

- Popup ưu tiên video đang phát, nhóm các nguồn cùng thẻ video, giữ thông tin từ trình duyệt và tạo ảnh thu nhỏ tại chỗ nếu đọc được khung hình. Khi người dùng bấm dò, popup hoặc nút nổi gọi `/formats` qua cầu nối ghép nối. Ứng dụng trả thông tin định dạng, không trả URL của các luồng trích xuất. Chỉ dò một nguồn mỗi lần.
- Chọn video tốt nhất hoặc chiều cao cụ thể cho từng lượt, giữ lựa chọn khi nạp lại hàng đợi. Lượt cũ mặc định theo thiết lập trước đây. Tách âm thanh gốc bằng FFmpeg với tùy chọn sao chép codec, hoặc chuyển sang MP3. Đuôi tệp cuối tùy codec. Đã cập nhật README, RELEASE và phiên bản gói.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (51 đạt, 13 bỏ qua mặc định), `cargo build --release --locked --offline` và `cargo test --release --locked --offline media_fixture -- --ignored` (3 đạt). Mẫu tự tạo gồm video không tiếng, video có AAC và danh sách HLS 144p/288p. FFprobe xác nhận đầu ra AAC và MP3 chỉ có tiếng, hai tệp HLS có tiếng và đúng độ phân giải. Dò mức 720p không có trong mẫu trả lỗi. FFmpeg đi kèm không có libx264 nên mẫu dùng MPEG-2. Bộ tải HLS của yt-dlp từ chối phân đoạn file cục bộ, do đó chỉ bài thử URL file dùng FFmpeg để đọc HLS. Bản chạy giữ HTTP/HTTPS.
- Deno `check --cached-only` và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` đạt. Thử popup, nguồn tải trước, ảnh bị chặn khác nguồn, lựa chọn từ nút nổi, ứng dụng cũ, mô phỏng yêu cầu dò và gửi. Bài `format_bridge_without_socket` dùng trực tiếp bộ xử lý HTTP với yêu cầu trong bộ nhớ, kiểm tra mã ghép nối, từ chối nguồn sai và chuyển lựa chọn vào hộp thoại.
- `paired_bridge -- --ignored` không kết nối được localhost do Windows trả 10013. Edge chạy ẩn với hồ sơ riêng không xuất được ảnh giao diện. Chưa thử luồng hoàn chỉnh từ trình duyệt thật sang EXE, chưa kiểm tra website thực, HLS qua mạng hoặc DASH. Giữ mục cần xác minh trong [lộ trình](ROADMAP.md).
- Đóng gói bằng bản sao `tools/package.ps1 -Draft -Offline` với đầu ra riêng trong target/qa-0216. Đạt `packaged_update --ignored`, kiểm tra phiên bản EXE và tiện ích, đối chiếu nội dung tiện ích và 5 ca `tools/test-update.ps1 -Draft`. Nâng trực tiếp từng bản sao 0.2.14 và 0.2.15 lên 0.2.16, cả 24 tệp khớp SHA-256 ở mỗi lần.
- Gói thử `dist/0.2.16/SuDM-Windows-x64.zip` gồm 223.552.936 byte. SHA-256 `3d2ee775ab06f2bef0f4bcfe32c2a9ba008ba66f6b639a4f145d724997165c3d`. Chưa thay ứng dụng đang chạy, tạo tag hoặc phát hành.

## 29/12/2026 · SuDM 0.2.15, tiện ích trình duyệt

- Đã triển khai bốn nhóm tính năng trong [lộ trình](ROADMAP.md). Popup mới giữ lựa chọn khi đổi nhóm, giới hạn 128 mục và gửi chung một yêu cầu. Bổ sung bộ lọc dung lượng, đuôi tệp, bật tắt theo tên miền và Alt khi bấm liên kết trực tiếp. Không thêm quyền trình duyệt. Ngưỡng mặc định 0 MB, giữ nguyên thiết lập ghép nối và bắt lượt tải cũ.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (48 đạt, 11 bỏ qua mặc định), `cargo build --release --locked --offline` và `cargo test --release --locked --offline media_fixture -- --ignored`.
- Đạt Deno `check --cached-only` và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` với DENO_DIR ở target/denocache. Đã dùng DOM, sự kiện Chromium và cầu nối mô phỏng. Kiểm tra ngưỡng, dung lượng chưa rõ, đuôi kép, xung đột quy tắc, báo cáo cần phiên, tắt theo website, Alt, chuyển hướng, lỗi khi gửi, gửi lại và chọn nhiều nhóm. Bấm hai lần với 128 mục chỉ gửi một POST, 129 mục báo quá giới hạn.
- Dùng bản sao `tools/package.ps1 -Draft -Offline` với đường dẫn đầu ra riêng trong target/qa-0215, giữ nguyên dist/draft 0.2.14. Đối chiếu phiên bản EXE, manifest và nội dung từng tệp tiện ích. Đạt `packaged_update --ignored` và cả 5 ca `tools/test-update.ps1 -Draft` gồm cài thành công, sai SHA-256, lệch phiên bản, hủy, tệp bị khóa. Thử riêng trên bản sao portable 0.2.14 bằng trình cài cập nhật, cả 24 tệp khớp SHA-256 với bản 0.2.15.
- Gói thử `dist/0.2.15/SuDM-Windows-x64.zip`, 223.527.610 byte, SHA-256 `6ee249695e0e1a6ef63a15ba942f9046526f74958dd83ada44bd92c2892c8fa1`. Chưa cài đè, tạo tag hoặc phát hành.
- Chưa xác minh giao diện và luồng tải thật. Edge chạy ẩn gặp lỗi GPU và không kết nối được cổng điều khiển cục bộ. Chrome chạy ẩn hết thời gian chờ khi dựng trang mẫu. SuDM đang chạy nên không mở EXE mới với hồ sơ thật. Cần thử lại các thao tác trên trình duyệt thật ở mốc kế tiếp, đặc biệt với liên kết chuyển hướng và website tạo lượt tải bằng JavaScript.

## 29/12/2026 · Chốt lộ trình 0.2.15 đến 0.3.0

- Đã tạo [ROADMAP.md](ROADMAP.md) với danh sách việc và trạng thái theo từng phiên bản. Mốc tiếp theo là 0.2.15, bắt đầu từ popup, chọn nhiều tệp, lọc dung lượng và loại trừ website. Chưa triển khai các thay đổi này.
- Đã loại Torrent và Magnet khỏi kế hoạch. Chỉ xem xét lại cookie nếu thường xuyên cần tải nhiều tệp yêu cầu đăng nhập mà trình duyệt tải được còn SuDM không tải được.
- Phiên này chỉ cập nhật tài liệu. Kiểm tra bằng `git diff --check`, đối chiếu sáu mốc và liên kết giữa hai tệp. Không chạy lại kiểm thử ứng dụng hoặc đóng gói.

## 29/12/2026 · Chuẩn bị đẩy v0.2.14 bằng CMD

- Đã đối chiếu `main` trên GitHub tại `71d8aa2`, chưa có tag `v0.2.14`. Chạy lại `cargo fmt --check`, `cargo test --release --locked --offline` (48 đạt, 11 bỏ qua mặc định), `media_fixture` và `tools/check-ui.js` với bộ nhớ đệm Deno của dự án. Tất cả đều đạt.
- Dùng `Publish-SuDM-0.2.14.cmd` ở thư mục cha để kiểm tra kho, commit và tag trước khi đẩy đồng thời lên GitHub. Tham số `-CheckOnly` chỉ kiểm tra tại máy. Chưa đẩy hoặc chạy workflow phát hành trên GitHub.

## 29/12/2026 · Hai cột thời gian trong bản thử 0.2.14

- Bảng và chi tiết tệp hoàn tất có **Thời gian tải** và **Hoàn tất lúc**. Bảng hiện thêm ngày dưới giờ. Ở cửa sổ hẹp, kích thước và tốc độ chung một cột. Lịch sử cũ thiếu dữ liệu hiện dấu gạch ngang.
- Đếm bằng Instant trong khi tải và hoàn thiện tệp, cộng dồn qua các lần tiếp tục. Bỏ qua thời gian xếp hàng, tạm dừng và chờ giải quyết tên trùng. Lưu ngày giờ Windows khi tác vụ thành công. Không ghi lịch sử mỗi giây. Nếu bị tắt cưỡng bức, thời lượng của phiên đang chạy có thể mất.
- Đã xem ảnh giao diện egui từ dữ liệu mẫu ở 880 × 565 và 1160 × 565. Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (48 đạt, 11 bỏ qua mặc định), `cargo build --release --locked --offline`, `https_download`, `packaged_update`, Deno check và `tools/check-ui.js`, `tools/package.ps1 -Draft -Offline` và cả 5 trường hợp `tools/test-update.ps1 -Draft`. EXE và tiện ích cùng phiên bản 0.2.14.
- Đóng gói lại `dist/draft/SuDM-Windows-x64.zip`, SHA-256 `dd83919c0c7abe2bd0df6448c184c608dfb3fa3ecbda4e3f2cc5e4e4bb503167`. Ảnh mẫu `dist/draft/SuDM-thoi-gian-tai.png`. SuDM đang chạy nên chưa mở EXE mới với hồ sơ thật. Chưa cài đè hay phát hành.

## 29/12/2026 · Thử nghiệm 0.2.14 trên nhánh draft/http-checkpoints

- Từ tag v0.2.13 tại 71d8aa2. So sánh với v0.2.9 xác nhận cách chia phần, hàng đợi luồng cố định và bộ đệm 128 KiB đã giống nhau. Giữ các kiểm tra phản hồi, ghi trực tiếp từng vùng trong `payload.part`, tệp tiến độ và cách đo tốc độ của 0.2.13. Chỉ giãn thời gian đồng bộ nền khi tải HTTP Range. Đồng bộ sau khoảng 10 giây nếu có tiến độ, hoặc từ 5 giây nếu tăng ít nhất 160 MiB. Bỏ qua mốc nền khi đã đủ tệp. Tạm dừng, lỗi và hoàn tất vẫn đồng bộ riêng. Khi mất điện hoặc tắt cưỡng bức có thể cần tải lại nhiều hơn từ mốc bền vững gần nhất.
- Đo hai lượt theo thứ tự xuôi rồi ngược, 8 luồng, 512 MiB + 113 byte, nguồn mô phỏng 32 MiB/s, ghi thật trong target và kiểm tra từng byte. Bản thử mốc 8–12 giây với 512 MiB chờ cuối 0,790 và 0,788 giây, khoảng ngừng ghi lớn nhất 252,9 và 211,4 ms. Bỏ phương án này.
- Mốc 5–10 giây cho tổng 16,212 và 16,273 giây, chờ cuối 0,161 và 0,163 giây, khoảng ngừng ghi lớn nhất 104,5 và 134,2 ms. Mã 0.2.13 cho tổng 16,277 và 16,123 giây, chờ cuối 0,277 và 0,123 giây, ngừng ghi lớn nhất 90,4 và 79,5 ms. Mô phỏng cách ghi từng tệp và nối cuối với hàng đợi của 0.2.9 cho tổng 18,955 và 18,715 giây, chờ cuối 2,955 và 2,715 giây, ngừng ghi lớn nhất 968,7 và 313,4 ms. Chạy lại bản hiện tại với `cargo test --release --locked --offline paced_writes -- --ignored --nocapture`.
- Máy chủ cục bộ bị Windows chặn kết nối với lỗi 10013. Dùng cùng một bài tải HTTPS 8 luồng trong các bản mã nguồn tách riêng dưới `target/compare-v*`. ZIP GitHub v0.2.9 gồm 258.833.266 byte khớp SHA-256 cả 6 lần. Tổng thời gian, gồm cả bước hoàn thiện trước khi đối chiếu, lần lượt là 11,637 và 10,649 giây với 0.2.9, 8,681 và 9,959 giây với 0.2.13, 8,819 và 8,051 giây với 0.2.14. Mạng thực thay đổi giữa các lần đo. Chưa có nguồn tệp 6,9 GB thực của người dùng để tái hiện.

- Bài riêng `only_large_direct` trong bản thử tách biệt ghi và kiểm tra 6.900.000.000 byte ở tốc độ mô phỏng 96 MiB/s, 16 luồng. Lần lượt tổng thời gian, chờ cuối, khoảng ngừng ghi lớn nhất là 69,069 giây, 0,260 giây, 468,5 ms trên 0.2.13 và 70,629 giây, 0,341 giây, 1.884,7 ms trên 0.2.14. Mỗi bản đo một lần. Chưa thấy lợi ích cho độ ổn định, đề nghị giữ 0.2.13. Không đo lượng ghi vật lý NAND.
- Đã tách bản kiểm thử so sánh khỏi bộ nhớ đệm Cargo, xác nhận cây kiểm thử dự án có 57 bài. Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (46 đạt, 11 bỏ qua mặc định), `cargo build --release --locked --offline`, `https_download`, `packaged_update`, kiểm tra JavaScript và `tools/check-ui.js` với Deno, `tools/package.ps1 -Draft -Offline` và cả 5 tình huống `tools/test-update.ps1 -Draft`. Gói `dist/draft/SuDM-Windows-x64.zip` có SHA-256 `b826f0cd01717a93a24aeb77977ac879b2f01c15641d1241a792a0087cb811fe`. Chưa mở giao diện bản thử, thay bản đang chạy, tạo tag hoặc phát hành.

## 28/12/2026 · SuDM 0.2.13, đo tốc độ và hỏi khi trùng tên

- Đã đối chiếu `main` trên GitHub tại a46150d, bản công khai v0.2.12. Chạy lại kiểm tra định dạng, 44 bài Rust mặc định và kiểm tra tiện ích trước khi tạo tag `v0.2.13`. Workflow đóng gói lại trên Windows và so sánh SHA-256 của ZIP trên GitHub trước khi công bố. ZIP thử trên máy có thể khác ZIP phát hành.

- Từ a46150d trên `draft/http-range-writes`. Bộ lập lịch lấy mẫu khoảng 150 ms, tính tốc độ trên tối đa 3 giây và ghi lịch sử 60 giây độc lập với nhịp vẽ. Đặt lại khi tạm dừng, tiếp tục, bộ đếm giảm hoặc hoàn tất. Giữ luồng HTTP cố định và cách ghi trực tiếp. Một luồng riêng lưu tiến độ từng tệp, bỏ qua mốc trung gian nếu lần đồng bộ trước còn bận, chờ xong trước khi lưu cuối.
- Chạy `cargo test --release --locked --offline https_ -- --ignored --nocapture --test-threads=1` đạt cả hai bài. ZIP 258.833.266 byte khớp SHA-256 ở 8 và 16 luồng, đạt 29,1 và 30,4 MiB/s. Ở 16 luồng, ba khoảng liên tiếp cho 52,5 / 43,0 / 33,3 MiB/s, tốc độ trung bình trượt tương ứng 44,1 / 43,7 / 42,8 MiB/s. Chưa có nguồn cụ thể để tái hiện biểu đồ người dùng. Bài `disk_layouts --ignored --nocapture` ghi 512 MiB + 113 byte ở 32 MiB/s, đọc lại đúng dữ liệu, thời gian cuối lượt 0,236 giây với 8 luồng và 0,267 giây với 16 luồng.
- Hỏi khi tên và thư mục cuối trùng mục có sẵn. Ghi đè cần lựa chọn rõ ràng và kiểm tra lại định danh, thời gian sửa. Lưu mới hoặc Esc lấy số còn trống, không thay tệp khác khi có tranh chấp. Đã thử cả hai nút với egui, xem ảnh dựng từ dữ liệu mẫu, thử Esc, dừng khi chờ, tên (1) và (2), đổi tệp khi đang hỏi và sao chép từ ổ D sang C. Chưa thao tác trên EXE thật do người dùng đang chạy SuDM.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (44 đạt, 10 bỏ qua mặc định), `cargo build --release --locked --offline`, Deno `check --cached-only`, `run --cached-only --allow-read tools/check-ui.js`, `tools/package.ps1 -Draft -Offline`, `packaged_update` và cả 5 trường hợp của `tools/test-update.ps1 -Draft`. Gói `dist/draft/SuDM-Windows-x64.zip` có SHA-256 `444a0c1f2d6f4f7238f9a487f33e619de6b9ff62ed98baec36a5bf2682186ae5`. Chưa thay ứng dụng đang dùng hoặc phát hành lên GitHub.

## 28/12/2026 · SuDM 0.2.12, luồng HTTP cố định và danh sách nguồn TikTok, Douyin

- Trên `draft/http-range-writes` từ 42f8a9d, bỏ tự dò tốc độ và tăng giảm luồng của 0.2.11. Dùng lại nhóm luồng cố định, hàng đợi chung và bộ đệm 128 KiB của 0.2.10. Luồng rảnh lấy phần tiếp theo ngay cả khi đang lưu tiến độ. Giữ ghi trực tiếp vào `payload.part`, lưu `ranges.json` và tiếp tục các phần cũ. Mặc định vẫn là 8 luồng.
- `cargo test --release --locked --offline large_ranges -- --ignored --nocapture` với 6.900.000.000 byte, 16 luồng, nguồn mô phỏng 96 MiB/s và ổ thật. Cách ghép cuối mất tổng 108,290 giây, riêng hoàn thiện 34,246 giây. Ghi trực tiếp mất 70,273 và 0,620 giây. Cả hai khớp từng byte. Đo trước khi tinh chỉnh nhịp báo cáo khi có luồng kết thúc. Chưa đo nguồn 6,9 GB thực của người dùng. Chạy riêng `https_download`, `https_lanes` thành công. ZIP GitHub 258.833.266 byte đạt 30,7 MiB/s với 8 luồng và 30,6 MiB/s với 16 luồng, SHA-256 khớp cả hai.
- Trong danh sách mở từ mũi tên cạnh nút tải TikTok và Douyin, ưu tiên nguồn có dấu hiệu không watermark rồi đến nguồn phát. Đưa nguồn có dấu và video tải trước có ID khác xuống dưới. Giữ URL, nút chính và thứ tự trong mỗi nhóm. Chỉ dựa vào thông tin nguồn, chưa thử trên trang thật hoặc xác minh dấu trong khung hình.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (39 đạt, 10 bỏ qua mặc định), `cargo build --release --locked --offline`, `bin/deno.exe check --cached-only` và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` với DENO_DIR trỏ tới target/denocache. Đã thử trên DOM mô phỏng cả hai trang, chọn một và nhiều nguồn, nguồn tải trước, giữ URL và trang khác.
- `tools/package.ps1 -Offline -Draft` tạo `dist/draft/SuDM-Windows-x64.zip`, SHA-256 `2bf26d32973938e0d7c4cc7d1794a0dee5bbf7458e5d2fd861736e4e99685eb8`. EXE và tiện ích cùng phiên bản 0.2.12. `packaged_update` và 5 trường hợp `tools/test-update.ps1 -Draft` đạt. Chưa mở lại cửa sổ do SuDM đang chạy, chưa thay bản đang dùng. Tag `v0.2.12` kích hoạt GitHub Actions để kiểm thử, đóng gói lại và xác minh ZIP trước khi công bố.

## 28/12/2026 · Chuẩn bị phát hành 0.2.11

- Tiếp tục từ nhánh `draft/http-range-writes`. Đồng bộ ứng dụng, tiện ích, bản xem trước, tài liệu và workflow cho tag `v0.2.11`. Chưa đẩy lên GitHub hoặc thay bản đang sử dụng.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (39 đạt, 10 bỏ qua mặc định), `cargo build --release --locked --offline` và hai bài chạy riêng `media_fixture`, `packaged_update`. Đặt `DENO_DIR` tới `target/denocache`, chạy thành công `bin/deno.exe check --cached-only` với JavaScript tiện ích, bản xem trước và kiểm thử, cùng `bin/deno.exe run --cached-only --allow-read tools/check-ui.js`.
- `tools/package.ps1 -Offline -Draft` tạo `dist/draft/SuDM-Windows-x64.zip` với SHA-256 `d640b104692c364689c1e2756724c0ed14cc02fa35a18b4b188fbde09c365423`. EXE và manifest cùng phiên bản 0.2.11. Cả 5 trường hợp của `tools/test-update.ps1 -Draft` đều đạt. Chưa mở lại giao diện 0.2.11 do có phiên SuDM đang chạy, chưa chạy lại phép đo 6,9 GB sau khi đổi phiên bản hoặc kiểm tra GitHub Actions cho tag mới.

## 28/12/2026 · Ghi HTTP Range trực tiếp và đo tốc độ theo số luồng

- Nhánh cục bộ `draft/http-range-writes` giữ phiên bản 0.2.10. Chưa đẩy, phát hành hoặc thay bản trong Downloads. Mỗi luồng HTTP ghi vào vùng riêng của `payload.part` bằng con trỏ tệp độc lập. Thử cấp phát thưa trên Windows. Sau khi đủ dữ liệu, SuDM đồng bộ và đổi tên trên cùng ổ. Khác ổ vẫn cần sao chép. Luồng media giữ nguyên.
- Lưu độ dài đã ghi của từng phần vào `ranges.json` sau khi đồng bộ dữ liệu, định kỳ 4 giây hoặc sau ít nhất 1 giây khi có thêm 96 MiB, và khi dừng hoặc hoàn tất. Kiểm tra phạm vi, kích thước, ETag mạnh hoặc Last-Modified, thời điểm tạo và mã định danh tệp khi có. Có thể chuyển các tệp đánh số theo `parts.json` cũ khi cùng tài nguyên. Đã thử phần cuối về trước, lỗi giữa lượt, thiếu byte, dư byte, ngắt sau lần lưu, đổi số luồng và trùng tên.
- Từ 256 MiB còn lại, bắt đầu với tối đa 8 luồng, bỏ qua giây đầu và đo theo cửa sổ 3 giây. Thử tăng thêm tối đa 4 luồng mỗi lần. Nếu tốc độ tăng dưới 8%, quay về mức trước, để các yêu cầu đang chạy hoàn tất. Gom tối đa 1 MiB mỗi lần ghi phần lớn, cập nhật giao diện theo nhịp khoảng 120 ms.
- `cargo test --release --locked --offline large_ranges -- --ignored --nocapture` mô phỏng 6.900.000.000 byte ở 96 MiB/s, ghi thật và kiểm tra lại từng byte. Giới hạn 16 luồng. Cách ghi cũ mất tổng 106,403 giây, trong đó ghép và đồng bộ cuối 33,725 giây. Cách mới đạt đỉnh 12 luồng, tổng 69,242 giây và cuối 0,189 giây. Đo trước khi bổ sung kiểm tra mã định danh tệp. Không tính đổi tên, sao chép khác ổ hoặc bước đọc lại kiểm thử.
- Lần thử ban đầu ghi 512 MiB hết tốc độ cho thấy bộ nhớ đệm dồn nhiều thời gian chờ xuống cuối. Sau khi thêm đồng bộ định kỳ và kiểm tra định danh, `disk_layouts` với 512 MiB + 113 byte ở 32 MiB/s cho thời gian tổng và cuối lượt lần lượt 19,190 và 2,932 giây xuống 16,117 và 0,117 giây ở giới hạn 8. Với giới hạn 16, từ 19,863 và 2,707 giây xuống 16,298 và 0,298 giây.
- Hai lượt `https_lanes` trên ZIP 258.833.266 byte từ GitHub v0.2.9 cho 26,4 và 32,2 MiB/s ở 8 luồng, 25,2 và 31,3 MiB/s ở 16 luồng, tất cả đúng SHA-256. Tệp dưới 256 MiB nên dùng đúng số luồng cố định. `https_download` đạt với một phản hồi thường, tải Range và tải lại một phần đã làm hỏng sau khi hạ mốc lưu. Chưa thử máy chủ và tệp 6,9 GB thực tế của người dùng. Chưa đo ổ đích khác ổ tạm.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (39 đạt, 10 bỏ qua mặc định), `cargo build --release --locked --offline`, `bin/deno.exe check --cached-only` và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js`. Đã chạy riêng 4 bài tải và đo kể trên cùng `packaged_update`. `tools/package.ps1 -Draft -Offline` tạo `dist/draft/SuDM-Windows-x64.zip`, SHA-256 `432441ddea34eeb72895f00786ad7a69bcdaf30d47eb44d3589517bb612fbebb`. `tools/test-update.ps1 -Draft` đạt cả 5 trường hợp. Đã mở EXE đóng gói với hồ sơ mẫu riêng, cửa sổ phản hồi bình thường.

## 28/12/2026 · Phát hành từ tag v0.2.10

- GitHub nhận main và tag v0.2.10 cùng trỏ tới e30e3af. Lượt 52318389935 qua cargo fmt và cargo test trên Windows, lỗi tại tools/media.ps1. API công khai chỉ báo mã thoát 1, yêu cầu tải log trả HTTP 403. Chưa xác định được tệp hoặc yêu cầu mạng cụ thể.
- Giữ nguyên tag. Quy trình trên main lấy đúng 9 tệp bin và giấy phép từ ZIP v0.2.9 sau khi đối chiếu SHA-256. Toàn bộ mã ứng dụng, tiện ích, ghi chú và kiểm thử vẫn lấy từ tag v0.2.10. Đã kiểm tra lại định dạng, 34 bài Rust mặc định và tools/check-ui.js trước khi đẩy.

## 28/12/2026 · SuDM và tiện ích 0.2.10, bản nháp Windows

- Đã pull main và chuyển sang `draft/gold-theme-http-queue` tại 1c162a3. Đã kiểm thử phần tải nhóm, báo lỗi từng mục, HTTP, chuyển giao yêu cầu tải của trình duyệt và nguồn Douyin của nhánh này. Thêm kiểm thử hoàn tác nhóm khi không ghi được hàng đợi. Đồng bộ phiên bản ứng dụng, tiện ích, tài liệu, bản xem trước và cấu hình phát hành. Chưa đẩy, tạo tag hoặc phát hành.
- Hộp thoại cập nhật xuất hiện khi phát hiện bản mới. Có thể mở lại từ thanh bên hoặc bấm thông báo Windows khi SuDM còn chạy. Sử dụng luồng WinRT của ứng dụng. Hiển thị tiến độ tải, kiểm tra SHA-256 và giải nén. Trình cài kiểm tra cả EXE và manifest, giữ tệp đã giải nén cho tới khi SuDM ra lệnh cài. Sau khi chọn mở lại, SuDM chờ hết việc tải và các yêu cầu trình duyệt, thoát để thay tệp rồi khởi động lại. Vẫn hỗ trợ cài khi thoát.
- Tiện ích và ứng dụng đối chiếu phiên bản qua cầu nối đã ghép. Thêm nút tải lại tiện ích và đường dẫn để nạp đúng thư mục. Ban đầu ứng dụng chạy ở dist còn Opera nạp thư mục portable khác. Lần kiểm tra sau cùng xác nhận EXE và thư mục tiện ích của Opera cùng nằm trong bản portable từ Downloads. Đã đối chiếu đủ 24 tệp với ZIP chính thức 0.2.9. Không thay thế bản người dùng bằng bản nháp.
- Gỡ một lượt hoàn tất có ô chọn xóa vĩnh viễn, mặc định tắt. Kiểm tra tệp theo dung lượng, mã định danh và thời gian sửa khi có, không theo liên kết. Giữ tệp khi xóa lịch sử hàng loạt. Lịch sử cũ chỉ có tên, thư mục và dung lượng. Đã thử tệp bị chuyển, thay bằng tệp cùng kích thước, lỗi ghi hàng đợi, bấm Hủy và xác nhận xóa tệp mẫu trong EXE đã đóng gói.
- Đạt `cargo fmt --check`, `cargo test --release --locked --offline` (34 đạt, 7 bỏ qua mặc định), `cargo build --release --locked --offline`, `bin/deno.exe check --cached-only` với JavaScript và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js`. Đã chạy riêng và đạt `https_download`, `media_fixture`, `public_github_release`, `packaged_update`. Chạy hai bài `native_browser_dialog` và `native_update_dialog` với biến môi trường xem trước. Đã kiểm tra ảnh cửa sổ và mô phỏng gọi hàm kích hoạt thông báo khi cửa sổ bị ẩn, xác nhận hiện lại đúng hộp thoại.
- `tools/package.ps1 -Draft -Offline` tạo ZIP riêng tại `dist/draft/SuDM-Windows-x64.zip`, SHA-256 `8d2b1ff75fe092ee413ecbaa64ad4368e79bf846ba20534df5e9d8c515e8fcb1`. `tools/test-update.ps1 -Draft` đạt 5 trường hợp thành công, sai hash, sai phiên bản tiện ích, hủy và khóa tệp. Đã dùng trình cài từ tag v0.2.9 trên bản sao đầy đủ để cài ZIP mới, khớp SHA-256 cả 24 tệp. Đã thử trình cài mới mở lại EXE 0.2.10 với dữ liệu mẫu riêng.
- `paired_bridge` bị Windows chặn kết nối nội bộ với lỗi 10013. Các bài kiểm tra yêu cầu mô phỏng đã qua. Môi trường không tạo được biểu tượng khay thật, chưa bấm thử thông báo Windows thật, chưa thử tải nhóm, ghép nối và tải video trên Opera với tài khoản thật. Toolchain hiện chưa cài Clippy.

## 28/12/2026 · Tiếp tục tải nhóm khi có tệp lỗi

- Tiện ích giữ vị trí và tên mục không tìm được nguồn, bỏ URL không hợp lệ trước khi gửi. Khi xác nhận nhóm, SuDM thêm từng tệp đủ điều kiện. Nếu có mục lỗi hoặc trùng, cùng cửa sổ báo số tệp đã thêm, số thứ tự, tên và lý do bỏ qua từng mục. Không tạo tác vụ cho URL không hợp lệ. Lỗi trong khi tải vẫn hiện riêng ở từng lượt, các lượt khác tiếp tục theo giới hạn song song. Nếu không ghi được hàng đợi, chỉ hoàn tác các mục mới của lần xác nhận đó.
- Đạt cargo fmt --check, git diff --check, cargo metadata --offline --no-deps --locked --format-version 1, node --check và tools/check-ui.js trong Chrome với DOMParser cùng API giả lập. Có thử nguồn Douyin chưa xác định trong nhóm có một video hợp lệ. Đạt 6 bài kiểm tra HTTP độc lập và 4 bài Rust cô lập qua cargo test --manifest-path target/check-sudm/Cargo.toml --offline. Nhóm 5 mục thêm được 2 tệp, báo 3 lỗi và giữ nguyên lượt tải cũ khi đọc lại. Đã thử lỗi lưu với nhóm có cả mục hợp lệ và lỗi.
- Đã bổ sung bài thử giao diện Windows cho nhóm 10 tệp và kết quả thêm 1/2 tệp. Chưa chạy được bộ đầy đủ và build Windows vì thiếu anyhow 1.0.105 trong cache, không phân giải được máy chủ Cargo. git ls-remote không phân giải được github.com. Giữ bản nháp ở draft/gold-theme-http-queue. Chưa tăng phiên bản, tạo tag hay phát hành. Khi phát hành cần cập nhật cả ứng dụng và tiện ích.

## 28/12/2026 · Tải nhóm, báo cáo từ trình duyệt và nguồn phát Douyin

- Chọn nhiều mục gửi một mảng đến /prompt. Ứng dụng vẫn nhận một đối tượng cho một tệp và giữ /add cho tiện ích cũ. Hộp thoại nhóm liệt kê tệp, áp dụng thư mục chung hoặc tự phân loại từng tệp. Lưu hàng đợi một lần, hoàn tác phần vừa thêm nếu không thể ghi hàng đợi. Theo dõi từng tệp trong cửa sổ chính.
- Trả lời sự kiện chọn tên của Chrome khi ID còn hiệu lực, chỉ hủy sau khi SuDM trả 202 và chỉ dọn mục bị ngắt. Giữ yêu cầu xuất báo cáo và tài liệu tạo động trong trình duyệt, kể cả khi chuyển hướng. Chặn chuyển nhầm tệp trực tiếp hoặc tài liệu sang yt-dlp khi nhận trang đăng nhập.
- Douyin dùng nguồn phát của trình phát, thông tin video trên trang và các yêu cầu phát cùng tab. Đối chiếu ID nếu có. Nếu có nhiều nguồn chưa rõ, nút nổi hiện danh sách để chọn. Popup và menu chuột phải cũng hỏi tab đang phát. Không thêm quyền và không sao chép cookie.
- Đạt cargo fmt --check, git diff --check, cargo metadata --offline --no-deps --locked --format-version 1 và node --check. Chạy tools/check-ui.js trong Chrome với DOMParser thay linkedom, API tiện ích và nguồn phát mô phỏng. Kiểm tra 10 tệp qua một yêu cầu, lỗi khi gửi, thứ tự xử lý ID, báo cáo chuyển hướng, tệp tĩnh và chọn nguồn Douyin. Đạt 6 bài rustc --edition 2024 -O --test src/direct/transfer.rs và 3 bài cô lập bằng cargo test --manifest-path target/check-sudm/Cargo.toml --offline với các đoạn mã hàng đợi, thư mục, định dạng và phụ thuộc mô phỏng.
- Đã thêm bài kiểm tra giao diện xác nhận 10 tệp trong src/tests.rs. Chưa chạy được bộ kiểm thử đầy đủ và build Windows. cargo test và cargo build với --release --locked --offline thiếu anyhow 1.0.105, Cargo trực tuyến không phân giải được index.crates.io. Máy Linux thiếu target Windows và PowerShell. Chưa thử tiện ích đã cài, báo cáo Facebook hay video Douyin bằng tài khoản thật. Chưa phát hành các thay đổi này.

## 28/12/2026 · Kích hoạt lại phát hành v0.2.9

- Xác nhận người dùng đã đẩy main và tag v0.2.9 trong cùng lệnh. GitHub API trả đúng đối tượng tag 74356fe, workflow 471274664 ở trạng thái active, 0 lượt chạy và 0 check suite trên 7dc552e. Latest lúc kiểm tra là v0.2.8. Chưa có log để xác định lý do bỏ lỡ sự kiện.
- Giữ nguyên tag. Thêm Run workflow trên main và kích hoạt khi commit sửa release.yml trên main có dấu [release v0.2.9]. Mọi cách chạy đều checkout tag v0.2.9 và dùng cùng phiên bản để kiểm tra EXE, tiện ích và đăng bản phát hành. Đã kiểm tra cấu hình bằng PyYAML, đối chiếu tag với Git và chạy git diff --check.
- Sau khi đẩy 09b3965 lên main, [lượt chạy 52255212183](https://github.com/ryuhasba67/SuDM/actions/runs/52255212183) thành công trên Windows. Đạt cargo fmt, cargo test --release --locked, tools/check-ui.js bằng Deno, media_fixture, đóng gói, kiểm tra phiên bản, cài đặt, khôi phục và đối chiếu SHA-256. GitHub API releases/latest xác nhận [v0.2.9](https://github.com/ryuhasba67/SuDM/releases/tag/v0.2.9) được công bố ngày 28/12/2026 lúc 15:22 giờ Việt Nam. SuDM-Windows-x64.zip có 258.833.266 byte, SHA-256 `1e96c023647c0e76ea848663795017a11684f3b8a865c9530dfe0052f51659c3`. Đã đối chiếu các điều kiện nhận bản cập nhật của 0.2.8. Chưa kiểm tra cập nhật trên máy người dùng thực tế.

## 28/12/2026 · Chuẩn bị phát hành v0.2.9

- Đồng bộ phiên bản Cargo, tài nguyên EXE, tiện ích, tài liệu và trang xem trước. Cập nhật RELEASE.md. Thêm quy trình GitHub Actions chỉ chạy khi đẩy tag v0.2.9. Máy Windows chạy kiểm thử, đóng gói bằng tools/package.ps1, kiểm tra cài đặt và khôi phục bằng tools/test-update.ps1. Quy trình kiểm tra SHA-256 của ZIP trên bản nháp trước khi công bố bản ổn định Latest.
- Đạt `cargo metadata --offline --no-deps --locked --format-version 1`, `cargo fmt --check`, `git diff --cached --check`, `node --check`, kiểm tra giao diện mô phỏng trong Chrome và 6 bài `rustc --edition 2024 -O --test src/direct/transfer.rs -o target/transfer-test && target/transfer-test`. Đã đọc YAML, đối chiếu phiên bản, quyền tiện ích và danh sách tệp của trình cập nhật trong tag v0.2.8.
- Trên Linux, `cargo test --release --locked --offline` và `cargo build --release --locked --offline` vẫn thiếu anyhow 1.0.105. `git ls-remote` và `git push --dry-run` không phân giải được github.com. Chưa xác nhận trạng thái từ xa, chạy GitHub Actions, tạo gói Windows hay cập nhật đến người dùng.

## 28/12/2026 · Video trên bảng tin, thư mục từng lượt và chọn tất cả

- Nút nổi Facebook ưu tiên ID hoặc liên kết gần video, gộp các URL cùng ID và nhận liên kết bài đăng. Nếu không xác định được video hoặc nguồn trực tiếp, hiện hướng dẫn thay vì gửi URL bảng tin. Trên Douyin, ưu tiên nguồn đang phát. Khi chỉ có blob, thao tác tải có thể hỏi thông tin phát cùng nguồn trên www.douyin.com, đối chiếu ID trước khi gửi. Không đọc hoặc chuyển cookie. App nhận link ngắn v.douyin.com, link chia sẻ, modal_id và aweme_id cho cả xem trước lẫn tải.
- Cài đặt → Tải xuống thêm ưu tiên bản không watermark trên TikTok và Douyin, bật mặc định cho lượt mới tải từ trang. Lưu lựa chọn cùng tác vụ, dùng cùng giới hạn chất lượng khi dò và khi tải. Vẫn dùng bản có dấu khi không có nguồn khác. Không xử lý lại hình ảnh.
- Bấm Lưu vào để chọn thư mục cho một lượt. Đổi danh mục hoặc bấm nút hoàn tác để theo lại danh mục. Thư mục chỉ nhận từ giao diện, giữ qua đổi tên và mở lại hàng đợi. Menu nổi thêm Chọn tất cả, trạng thái chọn một phần và bỏ chọn. Tăng số yêu cầu đang chờ xác nhận từ 16 lên 128, giữ số lượt tải đồng thời theo cài đặt.
- Đạt `cargo fmt --check`, `git diff --check` và `node --check` cho các tệp JS. Chạy `tools/check-ui.js` trong Chrome với DOMParser thay linkedom, có kiểm tra manifest, mô phỏng API trình duyệt, Facebook và Douyin. Thử thêm menu Shadow DOM 25 ảnh trong Chrome, cuộn 220 px, kiểm tra chọn đủ, chọn một phần và bỏ chọn. Kiểm tra riêng trong target bằng `cargo test --manifest-path target/check-sudm/Cargo.toml --offline` với các đoạn Rust về Route, Job, Input và chọn định dạng, 2 bài đạt. Dùng bộ chọn định dạng của yt-dlp 2024.04.09 với dữ liệu giả, 6 trường hợp đạt gồm giới hạn chất lượng, tách tiếng và chỉ có bản đóng dấu.
- `cargo test --release --locked --offline` và `cargo build --release --locked --offline` thiếu anyhow 1.0.105. `cargo test --release --locked` không phân giải được index.crates.io. Máy Linux chưa có target Windows và PowerShell. Không mở được link ngắn người dùng gửi để kiểm chứng chuyển hướng thực tế. Chưa thử trên tài khoản thật, cài tiện ích, cửa sổ chọn thư mục Windows, EXE hay gói portable. Bản thử tiện ích riêng trong dist, không đổi số phiên bản phát hành.

## 28/12/2026 · Màu nhấn và tải HTTP

- Đổi màu nhấn sang `#e6b97a` cho app, popup, nút nổi, huy hiệu và trang xem trước. Chữ trên nền sáng dùng tông đậm để dễ đọc. Cập nhật nguồn `tools/icons.ps1`. Trên Ubuntu đã đổi bảng màu từ các kích thước icon có sẵn, giữ hình dạng và kênh alpha. Đã đối chiếu 7 kích thước ICO, RGBA 64 px và 4 PNG của tiện ích. Chưa chạy lại script PowerShell trên Windows.
- Với tệp HTTP hỗ trợ Range, giữ giới hạn 1–16 luồng. Khi đủ dung lượng cho ít nhất 2 phần mỗi luồng, mỗi phần từ 16 MiB, chia tối đa 4 phần mỗi luồng. Luồng rảnh nhận phần tiếp theo. Đọc lại kế hoạch cũ nếu kích thước và ETag mạnh hoặc Last-Modified còn khớp. Chỉ xếp phần còn thiếu. Gom các lần đọc nhỏ để ghi tối đa 128 KiB mỗi lần, báo tiến độ khi đầy hoặc sau 100 ms nếu có dữ liệu. Khi ghép dùng lại bộ đệm tối đa 1 MiB.
- Đạt `cargo fmt --check`, `git diff --check`, `rustc --edition 2024 -O --test src/direct/transfer.rs -o target/transfer-test && target/transfer-test` (6 bài). Thử riêng hàm ghép với thư mục tạm và Job giả, đối chiếu từng byte cho 1, 3 và 64 phần. Đạt `node --check` cho JS và kiểm tra manifest. Chạy các kiểm tra của `tools/check-ui.js` trong Chrome bằng DOMParser thay linkedom, dữ liệu mẫu và API tiện ích mô phỏng. Kiểm tra màu hiển thị thực của nút, biểu tượng và tab trong popup. Chưa cài tiện ích vào hồ sơ thật.
- `rustc --edition 2024 -O tools/bench-transfer.rs -o target/bench-transfer && target/bench-transfer` mô phỏng phản hồi 64 MiB, 2 luồng, đọc từng 16 KiB. Trung vị 3 lượt với 16 và 64 MiB/s giảm từ 2124 xuống 1047 ms. Hai luồng 64 MiB/s mất 641 và 646 ms. Số lần ghi vào bộ nhớ giảm từ 4096 xuống 512. Đã so sánh từng byte. Không đo mạng, ổ đĩa, TLS hay thời gian ghép trong phép thử này.
- `cargo test --release --locked --offline` và `cargo build --release --locked --offline` dừng vì thiếu anyhow 1.0.105. Thử trực tuyến không phân giải được index.crates.io. Sandbox từ chối mở socket thử nghiệm tại 127.0.0.1. Máy chỉ có Rust target Linux, chưa thử tải HTTP thật, kiểm tra media, ghép nối, giao diện Windows, build EXE hay đóng gói.

## 27/12/2026 · SuDM và tiện ích 0.2.8

- Hộp thoại nhận liên kết có ô sửa tên, dung lượng, độ phân giải khi nguồn cung cấp, hai lề 22 px và nút mở địa chỉ. Tên tùy chỉnh được lưu qua lần tạm dừng, lúc đổi tên từ máy chủ và khi hoàn tất. Video dùng phần mở rộng của tệp xuất. Dò thông tin nền bằng HTTP hoặc yt-dlp theo giới hạn chất lượng. Hiển thị dấu ≈ với ước tính. Chế độ tự động giữ gợi ý của tiện ích và chuyển sang dò video khi máy chủ trả trang phát.
- Cài đặt → Cập nhật kiểm tra bản phát hành ổn định trên GitHub sau khi mở và mỗi 6 giờ. Thông báo nêu phiên bản và thay đổi chính, có ghi chú đầy đủ trong ứng dụng. Tải nền, xác minh SHA-256 và cài khi thoát. Gói dùng danh sách tệp cố định và sao lưu để khôi phục khi lỗi. Đọc README.md và cập nhật RELEASE.md trước mỗi lần đóng gói.
- Đã chạy `cargo fmt --check`, `cargo test --release --offline --locked` (17 đạt, 5 bỏ qua), `cargo test --release --offline --locked -- --include-ignored --skip native_browser_dialog --skip paired_bridge` (20 đạt, có tải HTTPS, video tự tạo, kiểm tra và tải bản v0.2.7 từ GitHub công khai), `cargo build --release --offline --locked`. Đạt `bin/deno.exe check --cached-only` và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js`.
- Đã chạy riêng `native_browser_dialog`, mở EXE bằng dữ liệu mẫu, xem ảnh chụp hộp thoại và cài đặt. `tools/package.ps1 -Offline` tạo gói 24 tệp, đã đối chiếu từng tệp bằng SHA-256. `tools/test-update.ps1` đạt 3 trường hợp cài thành công, sai SHA-256 và khôi phục khi khóa tệp.
- Chưa xác nhận thông báo phiên bản trên desktop người dùng, tải video nhúng trên trang thật, ghép nối trình duyệt thật hay nâng cấp từ một Release mới hơn 0.2.8. Bản cũ cần cập nhật thủ công lần đầu. Đã xác nhận Release v0.2.7 và ZIP cũ trên GitHub.

## 27/12/2026 · Tiện ích 0.2.7 · Ứng dụng 0.2.5

- Đã xem sudm-bug1.mp4. Trong giây 2–4, nút dịch từ phải sang trái trên cùng một ảnh. Bỏ cách định vị theo con trỏ và gửi lại tọa độ iframe khi chuột đi xa. Nút ưu tiên góc ngoài trên phải, trên trái, sau đó các góc ngoài còn lại. Khi hết chỗ, nút neo ở góc trong trên phải. Áp dụng chung cho ảnh, ảnh nền, video, âm thanh và video nhúng.
- Đạt `bin/deno.exe check --cached-only` với JavaScript và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` với bộ đệm target/denocache. Đã mô phỏng rê ngang và chéo, khung bị cắt, góc bị che, khe 3 px, chọn đúng ảnh trong lưới, iframe và toàn màn hình. Chưa kiểm tra trực tiếp trên Facebook.
- Đạt `cargo fmt --check`, `cargo test --release --offline --locked` (13 đạt, 4 bỏ qua) và `cargo build --release --offline --locked`. Đối chiếu EXE đang chạy với bản build, cập nhật tiện ích và README trong dist/SuDM, đóng gói lại ZIP và kiểm tra SHA-256 của 22 tệp cùng các tệp tiện ích với nguồn. Chỉ cần tải lại tiện ích và làm mới tab.

## 27/12/2026 · Tiện ích 0.2.6 · Ứng dụng 0.2.5

- Sửa vị trí nút trên mọi trang. Việc dò mục và đặt nút cùng dùng phần khung còn nhìn thấy sau khi cắt theo vùng cuộn và khung cha. Ưu tiên cạnh trống trong phạm vi 88 px, cách mép 3 px. Nếu thiếu chỗ, nút nằm gần chuột trong ô đang trỏ. Nút đứng yên lúc rê tới, đổi vị trí khi con trỏ đi cách tâm nút hơn 144 px. Chuyển cả vị trí tương đối khi trỏ video nhúng.
- Đạt `bin/deno.exe check --cached-only` cho JavaScript và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` với bộ đệm target/denocache. Mô phỏng ảnh lớn bị cắt trong lưới, qua khe để bấm đúng ảnh, ô bên cạnh, trình phát sát thanh tìm kiếm, toàn màn hình, iframe và vùng bình luận. Chưa xác minh trên các trang thật.
- Đạt `cargo fmt --check`, `cargo test --release --offline --locked` (13 đạt, 4 bỏ qua) và `cargo build --release --offline --locked`. Bản EXE đang chạy trùng SHA-256 với bản build. Cập nhật tiện ích và README trong dist/SuDM, tạo lại ZIP từ thư mục này, kiểm tra SHA-256 đủ 22 tệp và đối chiếu tiện ích với nguồn. Thư mục giải nén phụ dist/SuDM-Windows-x64 không còn ở thời điểm đóng gói. Tải lại tiện ích và làm mới tab để nhận bản sửa.

## 27/12/2026 · SuDM và tiện ích 0.2.5

- Nút tải 56 × 32 px ưu tiên khoảng trống ngoài ảnh, video và âm thanh. Bấm biểu tượng để gửi mục đang trỏ. Mũi tên mở danh sách đánh số với tên gọn, dung lượng và độ phân giải khi có. Bấm tên để gửi một mục hoặc chọn nhiều ô rồi gửi lần lượt qua /prompt. Tên hiển thị rút gọn chỉ dùng trong giao diện.
- Giới hạn nhận diện theo hộp thoại, bài viết và vùng bị cắt khi cuộn. Rời ảnh sang vùng trống sẽ ẩn nút, có khoảng chờ 300 ms khi đi qua khe giữa ảnh và nút. Đã thử mô phỏng hộp bình luận có video ở lớp dưới, cuộn khi trỏ lên nút, chọn nhiều ảnh, tên video dạng mã, video nhúng, ảnh nền CSS và âm thanh.
- Bảng tải có thêm chỗ cho tên tệp, giữ phần cuối tên dài. Đổi biểu tượng mở tệp, màu loại tệp và trạng thái hoàn tất, chỉnh ô tìm kiếm, trạng thái lọc trống, nút điều khiển hàng đợi và biểu đồ khi đứng yên. Đã mở cả hai EXE portable bằng dữ liệu mẫu riêng và xem ảnh chụp sáng, tối. Cập nhật dist/screenshots/jobs.png và dist/SuDM-Preview.html.
- Đạt `cargo fmt --check`, `cargo build --release --offline --locked`, `cargo test --release --offline --locked` (13 đạt, 4 bỏ qua), chạy riêng `cargo test --release --offline --locked media_fixture -- --ignored` đạt. Đạt `bin/deno.exe check --cached-only` với các tệp JS và `bin/deno.exe run --cached-only --allow-read tools/check-ui.js` với DENO_DIR trỏ đến target/denocache. Chrome headless gặp lỗi GPU hoặc quá thời gian khi mở trang mẫu. Chưa xác minh trực tiếp trên Facebook.
- Đóng gói bằng `tools/package.ps1 -Offline`, đối chiếu SHA-256 đủ 22 tệp ZIP với hai thư mục portable và các tệp tiện ích với nguồn. Đã chuyển EXE 0.2.2 bị khóa sang target để giữ phiên cũ chạy. Thoát hẳn rồi mở lại SuDM, tải lại tiện ích và làm mới các tab.

## 26/12/2026 · Tiện ích 0.2.4 · Ứng dụng 0.2.2

- Nút tải video ưu tiên góc trên bên phải ngoài khung hình. Menu nguồn mở về trái. Khi không có chỗ bên ngoài, nút thu gọn ở góc phải bên trong. Nút ảnh giữ nguyên vị trí.
- Khi trình phát nằm sát mép trên iframe, tiện ích chuyển thông tin video qua worker đến trang chính cùng tab để đặt nút theo khung nhúng ngoài cùng. Có khoảng chờ khi di chuột từ khung phát sang nút. Nếu không liên lạc được với trang chính, nút vẫn hiện trong khung nhúng. Không thêm quyền trình duyệt.
- Đã chạy `bin/deno.exe check` với từng tệp JS tiện ích và `bin/deno.exe run --allow-read tools/check-ui.js`. Mô phỏng YouTube, thanh điều hướng có nút ở bên phải, iframe lồng nhau, di chuột lên nút, chọn nguồn, bấm tải, mất liên lạc với trang chính và toàn màn hình đều đạt. Chưa kiểm tra trực tiếp trên trình duyệt với trang trong ảnh.
- `cargo fmt --check` và `cargo build --release --offline --locked` đạt. `cargo test --release --offline --locked` có 13 bài đạt và 4 bài bỏ qua. Giữ nguyên EXE trong dist, đồng bộ tiện ích và README ở hai thư mục portable. Đã đối chiếu SHA-256 của 22 tệp trong ZIP với cả hai thư mục và các tệp trong extension với nguồn.

## 26/12/2026 · Tiện ích 0.2.3 · Ứng dụng 0.2.2

- Nút tải video ưu tiên vùng trống ngoài mép trên, cách 6 px. Kiểm tra các nút, logo và ô tìm kiếm bên dưới vị trí dự kiến. Nếu thiếu chỗ, thử phía dưới và hai cạnh, sau đó thu gọn ở sát góc khi video chiếm hết vùng hiển thị. Các ảnh giữ vị trí cũ. Menu nguồn mở độc lập để không đẩy nút đi.
- Đã chạy `bin/deno.exe check` cho JavaScript của tiện ích và `bin/deno.exe run --allow-read tools/check-ui.js`. Kiểm thử DOM mô phỏng thanh điều hướng cao 56 px, vị trí logo và tìm kiếm, cạnh bên, bên dưới, toàn màn hình, mở menu, chuyển con trỏ và trở lại ảnh. Chưa thử trực tiếp trên YouTube.
- Đồng bộ tiện ích và README trong cả hai thư mục dist, đóng gói lại ZIP và đối chiếu SHA-256 của đủ 22 tệp. Giữ nguyên EXE 0.2.2. Tải lại tiện ích rồi làm mới tab để áp dụng.

## 26/12/2026 · v0.2.2 · Windows x64

### Thay đổi trong phiên bản này

- Yêu cầu từ extension mở BrowserDialog với cửa sổ Windows và ngữ cảnh egui riêng, tự đổi chiều cao. Xác nhận, chọn luồng, xem tiến độ và đóng hộp thoại không kéo cửa sổ quản lý lên. Khi cửa sổ riêng không thể khởi tạo, app có thể nhận yêu cầu bằng hộp thoại bên trong cửa sổ chính.
- Cài đặt → Nâng cao có Khởi động cùng Windows và Đóng xuống khay hệ thống. Hai mục mặc định tắt. Đăng ký HKCU Run cho tài khoản hiện tại với tham số --tray khi người dùng lưu thay đổi. Nhấp trái để mở, nhấp phải để mở menu hoặc thoát. Khi Windows không nhận biểu tượng, giữ cửa sổ chính mở.
- Nút nổi dùng DOM và Shadow DOM, tránh innerHTML, tận dụng popover để hiện trên lớp phủ. Theo dõi ảnh và video trong vùng nhìn thấy, kiểm tra tọa độ khi phần tử bị lớp khác che, hỗ trợ cả mouse và pointer. Gắn script từ document_start và bổ sung quyền scripting để nạp lại khi cần. Cần cập nhật cả app lẫn extension.

### Kiểm tra

- `cargo test --release --offline --locked -- --include-ignored --skip paired_bridge --skip native_browser_dialog` đạt 15 bài. Chạy riêng native_browser_dialog với SUDM_PREVIEW_DIALOG=1. Đã xác nhận hai HWND khác nhau, đóng cửa sổ tải vẫn thao tác cài đặt ở cửa sổ chính. Xem dist/screenshots/standalone.png và advanced.png.
- `bin/deno.exe run --allow-read tools/check-ui.js` đạt bài mô phỏng chặn innerHTML, popover, ảnh cạnh nhau và ảnh hoặc video nằm dưới lớp phủ tách rời. Chrome và Edge trong môi trường thử lỗi hiển thị hoặc hết thời gian khi nạp trang thử cục bộ. Cần xác minh lại trên Facebook thật sau khi tải lại tiện ích.
- Phiên Windows thử nghiệm không có Shell_TrayWnd. Đã kiểm tra xử lý lỗi đăng ký biểu tượng khi bấm X. Chưa xác nhận menu ở khay thật và đăng nhập lại Windows. Không thay đổi thiết lập khởi động trên máy người dùng khi thử. Giới hạn kết nối loopback ở bản trước vẫn cần kiểm tra ngoài môi trường này.
- Đóng gói bằng `tools/package.ps1 -Offline` và cập nhật cả hai thư mục trong dist. SHA-256 của SuDM.exe là `9568B4579575BD115DF27F5B82551CD4B19F8BDF02BF5D24E02CD1FC2CDA966B`.

## 26/12/2026 · v0.2.1 · Windows x64

### Thay đổi trong phiên bản này

- Cập nhật đồng bộ app, ZIP và extension. Phiên 0.2.0 đang mở được giữ nguyên, cần đóng rồi mở lại. Tải lại tiện ích, xác nhận quyền downloads và làm mới các tab đã mở.
- Tiện ích nhận lượt tải qua chrome.downloads.onDeterminingFilename khi đã ghép nối. Dùng POST /prompt với xác thực để mở hộp thoại SuDM, đưa cửa sổ lên khi đang thu nhỏ. Chỉ khi app nhận yêu cầu và trả 202 mới hủy lượt tải của trình duyệt và dọn đúng mục bị ngắt. Giữ hành vi trình duyệt khi mất kết nối hoặc tắt tùy chọn. Các yêu cầu đến cùng lúc chờ lần lượt. Tải từ menu, popup và nút nổi cũng qua hộp thoại.
- Nút nổi xét vị trí con trỏ trong nhóm ảnh, lớp phủ, SVG image và ảnh nền CSS. Popup nhận tên từ Content-Disposition, filename* UTF-8, tên do trình duyệt cung cấp và tham số URL. Tên dài xuống dòng và được giữ phần mở rộng khi lưu. Nếu nguồn không cung cấp tên mô tả, vẫn có thể chỉ thấy mã cuối URL.
- Đồng bộ danh mục và nơi lưu lúc nhận tên thật, kể cả khi nạp lại các mục tự động đang dở từ 0.2.0. Giữ nguyên nơi chứa các phần tải dở và lựa chọn thủ công. Hộp thoại chọn 1–16 luồng riêng cho một tệp, nút nhanh 4, 8 và 16, mặc định theo Cài đặt (ban đầu 8).

### Kiểm tra

- `cargo fmt --check`, `cargo test --release --offline --locked -- --include-ignored --skip paired_bridge` đạt 15 bài. Có mô phỏng yêu cầu trình duyệt, kiểm tra hộp thoại egui, hủy, chọn 16, lưu và đọc lại, tên có dấu và đổi thư mục khi còn phần tải dở. Đã bấm chọn 16 trên bản EXE. Ảnh ở dist/screenshots/choose16.png và dist/screenshots/actual.png.
- Thử tải HTTPS thật với cấu hình theo tệp 16 luồng và mặc định 8, đủ 16 phần, 9.360.572 byte, SHA-256 khớp. Không dùng hàng đợi của người dùng.
- `bin/deno.exe check` cho các tệp JS và `bin/deno.exe run --allow-read tools/check-ui.js` đạt. Mô phỏng hai ảnh cạnh nhau dưới lớp phủ, tên từ tiêu đề HTTP, chuyển giao thành công, bỏ qua URL blob, cửa sổ riêng tư, mất kết nối, tắt tích hợp và chưa ghép nối.
- `tools/package.ps1 -Offline` và đối chiếu 22 tệp trong ZIP với cả hai bản trong dist đều khớp. SHA-256 của SuDM.exe là `08EBA6E9C3DA1B4D0A76A035736FE02F563FADE604647D611D16919EFB6FAEEC`.
- Kết nối thử localhost trong `paired_bridge` vẫn gặp Windows 10013. Chưa xác nhận trực tiếp trên Chrome/Edge với Facebook và trang tải thật. Hộp thoại SuDM chỉ thay thế khi trình duyệt báo lượt tải hợp lệ qua API và app nhận thành công. Tệp cần phiên đăng nhập, yêu cầu POST hoặc nguồn không hỗ trợ Range vẫn có giới hạn.

## 26/12/2026 · v0.2.0 · Windows x64

### Thay đổi trong phiên bản này

- Đã thay giao diện WebView2 bị đen bằng egui, winit và softbuffer vẽ trên CPU. Kiểm tra cả dist/SuDM/SuDM.exe và dist/SuDM-Windows-x64/SuDM.exe trên Windows. Cả hai hiện giao diện và phản hồi thao tác. Bộ đóng gói bỏ WebView2Loader.dll.
- Đã tạo icon nền đen, mũi tên vàng lớn và chữ Su nhỏ ở góc, đồng bộ EXE, cửa sổ và extension. Dùng Lucide cho giao diện.
- Thư mục tải, thư mục tạm, 6 danh mục mặc định, thêm, sửa, xóa, sắp xếp và khôi phục quy tắc. Xét đuôi tệp, URL và tên theo một hoặc mọi nhóm. Tự phân loại mặc định cho cả ứng dụng lẫn extension. Tác vụ lưu bản quy tắc ban đầu, kiểm tra lại tên trước khi xuất tệp và hỗ trợ chọn thủ công. Tệp cũ giữ nguyên.
- Hộp thoại tải có thể ẩn. Chi tiết luồng có thể thu gọn, hiển thị byte và tiến độ riêng. yt-dlp cung cấp số phân đoạn tùy nguồn. Hộp thoại hoàn tất có Mở tệp và Mở thư mục. Thông báo Windows dùng WinRT với hai nút khi SuDM đang chạy. Có tùy chọn hộp thoại, thông báo, giữ máy thức khi tải, IPv4, theme và kiểm tra công cụ media.
- README.md và AGENTS.md đã cập nhật. dist/SuDM-Preview.html hiển thị các ảnh chụp trong dist/screenshots, gồm hai ảnh từ lượt tải HTTPS thật và các ảnh dữ liệu mẫu. Tạo lại trang bằng `bin/deno.exe run --allow-read --allow-write=dist tools/preview.js` khi đã có ảnh.

### Kiểm tra

- `cargo fmt --check` và `cargo test --release --offline --locked -- --include-ignored --skip paired_bridge` đạt 12 bài. Có kiểm tra cấu hình cũ, tự phân loại, chỉ định thư mục, tên thật khi hoàn tất, Ctrl+N → dán URL → Enter → hộp thoại tiến độ trong egui, dữ liệu từng luồng, tải tiếp, kiểm tra SHA-256 và video tự tạo.
- Dùng dữ liệu riêng để thử hai bản EXE. Đã kiểm tra thêm liên kết, thu gọn và mở rộng 8 luồng, cài đặt thư mục và sửa danh mục. Từ bản dist, bấm Tiếp tục cho tác vụ HTTPS thử nghiệm, thấy 8 luồng cập nhật rồi chuyển sang 100%. Đã lưu tệp 9.360.572 byte vào Compressed theo quy tắc .crate đặt riêng khi thử. Lượt thứ hai thêm (1) vào tên. Hai tệp có SHA-256 khớp nguồn.
- `bin/deno.exe check` các tệp extension và `bin/deno.exe run --allow-read tools/check-ui.js` đạt kiểm tra manifest, phát hiện media và popup mô phỏng.
- `tools/package.ps1 -Offline` tạo dist/SuDM-Windows-x64.zip. Đã đối chiếu SHA-256 cả 22 tệp trong ZIP với cả hai thư mục. SHA-256 của SuDM.exe là `F4BD732BD849C9702B0D0A93A4D9112FD04A7D38B9B49D0D7142A0C737ED4313`.

### Còn cần xác minh

- Bài `paired_bridge` khi chạy với kết nối thật đến 127.0.0.1 gặp Windows 10013 trong môi trường thử. Bài xác thực yêu cầu nội bộ đã đạt. Chưa thử trình duyệt thật, nút nổi và các nguồn TikTok, Facebook Reels, YouTube Shorts trực tuyến.
- Đã thấy các nút hoàn tất trong app. Đã tắt thông báo trong hồ sơ thử tải EXE. Cần thử biểu ngữ Windows, đăng ký theo người dùng và nhấn hai nút khi đang chạy trong phiên Windows thông thường.
- Chưa thử sao chép giữa hai ổ vật lý, quản lý nguồn điện hay phát hành có ký số.

## Lịch sử bản cũ

Giao diện và thông tin đóng gói bên dưới chỉ áp dụng cho v0.1.0.

## 26/12/2026 · v0.1.0 · Windows x64

Bản thử nghiệm đầu tiên đã build và đóng gói. Chưa xác nhận hoạt động trọn vẹn trên Windows ngoài môi trường chạy thử.

### Bàn giao

- Mở dist/SuDM/SuDM.exe hoặc giải nén dist/SuDM-Windows-x64.zip. Cần giữ nguyên thư mục đi kèm. Có 23 tệp trong ZIP đã kiểm tra SHA-256 từng tệp với thư mục đích.
- dist/SuDM-Preview.html là bản xem trước độc lập, dùng dữ liệu mô phỏng. Không nhận tải xuống. Tạo lại bằng `bin/deno.exe run --allow-read --allow-write=dist tools/preview.js`.
- README.md hướng dẫn dùng, ghép nối extension và build. AGENTS.md ghi quy ước cho phiên sau.

### Đã triển khai

- Rust, Tao, Wry và WebView2. Giao diện tiếng Việt đen và vàng gold mặc định, có chế độ sáng. Logo Su riêng cho cửa sổ, EXE và extension, icon Lucide ở menu, trạng thái, loại tệp và thao tác.
- Tải HTTP/HTTPS bằng Range, tối đa 16 luồng mỗi tệp và 6 tác vụ đồng thời. Kiểm tra phạm vi và phiên bản tệp. Thử lại theo phần, ghép tệp và tránh ghi đè. Hàng đợi, lưu lịch sử, tạm dừng, tiếp tục, thử lại, tìm kiếm, lọc, chi tiết, biểu đồ tốc độ và cài đặt.
- Media dùng yt-dlp 2026.12.12, FFmpeg/FFprobe win64 LGPL và Deno 2.9.10. Đã đối chiếu SHA-256 công cụ tải về với digest từ GitHub Releases. Chế độ tự động, tệp trực tiếp hoặc trang video, giới hạn độ phân giải, HLS và DASH.
- Extension Manifest V3 có popup, quét DOM, theo dõi loại phản hồi theo tab, nút nổi, menu chuột phải, ghép nối qua 127.0.0.1:47821. Không lấy cookie.

### Đã kiểm tra

- `cargo fmt --check` và `cargo build --release --offline --locked` thành công.
- `cargo test --release --offline --locked -- --include-ignored --skip paired_bridge` qua 8 bài. Có kiểm thử xác thực và thêm hàng đợi bằng tiny_http::TestRequest, kiểm tra sai Range, ghép tệp, trùng tên và lịch sử.
- Tải thật tệp windows-0.62.2.crate 9.360.572 byte bằng 8 luồng, SHA-256 khớp. Cắt ngắn một phần, tải tiếp và xác nhận hash, giữ nguyên phần hoàn chỉnh. Tệp cấu hình 76 byte tải một luồng. Máy chủ thử nghiệm trả 200 khi dùng bytes=0-0 hoặc If-Range, nên dùng bytes=0-1 và If-Match hoặc If-Unmodified-Since.
- Tạo video mẫu cục bộ bằng FFmpeg, tải qua yt-dlp trong kiểm thử và so sánh byte. Chỉ bản test cho phép URL file của mẫu.
- `bin/deno.exe run --allow-read tools/check-ui.js` qua kiểm tra DOM giả lập, trạng thái giao diện, hộp thoại, nhận diện media, manifest và popup. Preview hiện 6 hàng mẫu trong kiểm tra DOM. Không có dữ liệu giả trong ứng dụng thật.
- `tools/package.ps1 -Offline` chạy thành công. Có thể nạp `. .\tools\env.ps1` ở PowerShell. Máy này có Rust GNU cục bộ trong D:\Suihm\dev-tools. Cargo đã có cache cho Cargo.lock. Schannel bị giới hạn trong môi trường thử.

### Việc cần xác minh tiếp

1. Chạy dist/SuDM/SuDM.exe trong phiên Windows thông thường, xác nhận UI hiện đầy đủ. Trong môi trường hạn chế, cửa sổ 1160×740 được tạo, nhưng ảnh chụp cửa sổ trắng. Bản chẩn đoán tạm ghi nhận WebViewBuilder::build chưa trả về sau 14 giây. WebView2 có crash dump, Edge headless báo tiến trình GPU bị từ chối. Không xác định được nguyên nhân cuối cùng. Đã bỏ mã chẩn đoán khỏi bản giao.
2. Chạy `cargo test --release paired_bridge -- --ignored` ngoài môi trường chặn loopback. Kết nối thật đến 127.0.0.1 gặp Windows 10013. Thử ghép nối, gửi tải, nút nổi và luồng đổi tab trên trình duyệt thật.
3. Thử video công khai được phép tải trên TikTok, Facebook Reels, YouTube Shorts, HLS/DASH và trang có iframe. Đến đây mới kiểm tra quy tắc nhận diện, công cụ cục bộ và HTTP. Không cam kết hỗ trợ mọi nguồn, đặc biệt nội dung riêng tư, DRM, link hết hạn hoặc nguồn cần cookie.
4. Nếu phát hành rộng, rà soát giấy phép các công cụ đóng gói và ký số. Bản hiện tại là portable dùng thử, chưa ký số.
