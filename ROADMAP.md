# Lộ trình Su Download Manager (SuDM)

Cập nhật ngày 02/01/2027. Đã kiểm tra nâng cấp SuDM từ 0.3.6 lên 0.3.7 trên bản sao cho Windows x64. Các mục chưa đánh dấu cần thử thêm trên máy thật.

Sau mỗi phiên làm việc, cập nhật trạng thái của mốc đang làm và đánh dấu các mục đã kiểm tra đạt. Ghi ngày, thay đổi thực tế, kết quả kiểm thử và phần còn lại vào [nhật ký tiến độ](PROGRESS.md). Ghi riêng việc phát hành khi đã xác nhận.

Người dùng dự kiến cài bản mới nhất rồi mới phản hồi. Mỗi mốc cần chạy lại kiểm thử hồi quy, bổ sung tình huống biên cho tính năng mới, kiểm tra gói cài và thử nâng cấp trên bản sao. Giữ lại các mục chưa xác minh để thử ở mốc sau. Phân biệt kết quả mô phỏng với thử trực tiếp trên trình duyệt và ứng dụng.

## 0.2.15 · Tiện ích trình duyệt — Đã đóng gói thử, chưa phát hành

- [x] Làm mới popup theo giao diện đen than và vàng gold. Hiện trạng thái kết nối, số mục ở từng tab và nút bật tắt nhanh việc bắt lượt tải và nút nổi.
- [x] Cho chọn nhiều mục ngay trong popup, chọn tất cả trong tab đang xem và gửi một lần sang hộp thoại tải nhóm hiện có của SuDM.
- [x] Cho đặt ngưỡng dung lượng tối thiểu theo MB và quy tắc theo đuôi tệp. Phân biệt tệp chưa rõ dung lượng với tệp nhỏ.
- [x] Cho tắt SuDM theo website, giữ Alt khi bấm liên kết trực tiếp để tải bằng trình duyệt và cho người dùng quay lại trình duyệt khi SuDM không tải được.
- [ ] Xác minh giao diện và thao tác trên Chrome hoặc Edge thật với SuDM đang ghép nối. Thử Alt, chuyển hướng, tắt theo tên miền, tải nhóm và mất kết nối.

## 0.2.16 · Video và âm thanh — Đã đóng gói thử, chưa phát hành

- [x] Ưu tiên video đang phát, nhóm nguồn cùng thẻ video và hiện ảnh thu nhỏ nếu đọc được khung hình. Đã thử trên DOM mô phỏng có video tải trước và 125 ảnh.
- [x] Hiện độ phân giải, FPS, bitrate, dung lượng, trạng thái phát trực tiếp và thông tin âm thanh khi xác định được. Phân biệt video chỉ có hình với nguồn có cả hình và tiếng.
- [x] Cho chọn chất lượng từ nút nổi và popup, tải riêng âm thanh gốc hoặc chuyển sang MP3. Phân biệt định dạng gốc với định dạng cần chuyển đổi.
- [ ] Thử trực tiếp trên Chrome hoặc Edge ghép nối với ứng dụng Windows. Kiểm tra thêm HLS qua HTTPS, DASH, trình phát nhúng và trang có nhiều video.

## 0.2.17 · Phục hồi lượt tải — Đã đóng gói thử, chưa phát hành

- [x] Mở trang nguồn và thay liên kết tệp trực tiếp. Kiểm tra mốc đã lưu, phạm vi, kích thước, ETag mạnh và dữ liệu trước khi dùng lại phần tải dở.
- [x] Giới hạn thời gian chờ đọc, tự thử lại có giới hạn theo loại lỗi HTTP và hiển thị khả năng tải tiếp.
- [x] Kiểm tra dung lượng ổ tạm và ổ đích khi biết kích thước. Báo dung lượng còn thiếu và cho đổi nơi lưu.
- [ ] Thử mất mạng rồi có mạng lại trên máy thật, ghép nối trình duyệt với ứng dụng và thử mở trang nguồn. Đã kiểm tra hẹn thử lại bằng thời gian mô phỏng và tải tiếp bằng HTTPS thật.

## 0.2.18 · Băng thông và hàng đợi — Đã đóng gói thử, chưa phát hành

- [x] Đặt giới hạn tốc độ chung cạnh biểu đồ và giới hạn riêng từng tệp. HTTP áp dụng ngay. Với yt-dlp, tạm dừng trước khi đổi hạn mức rồi tiếp tục.
- [x] Cho đặt ưu tiên cao, bình thường hoặc thấp. Khi có chỗ trống, xét các lượt sẵn sàng và giữ thứ tự thêm nếu cùng mức ưu tiên.
- [x] Dán nhiều liên kết hoặc nhập TXT UTF-8, lọc trùng, chọn thư mục, đánh số từ 001 và chọn bắt đầu ngay hoặc chờ bấm Tiếp tục.
- [ ] Đo thêm tốc độ khi tải đồng thời HTTP và HLS qua mạng thật. Thử chọn TXT và thư mục bằng hộp thoại Windows trên máy dùng hằng ngày.

## 0.2.19 · Lịch tải và cửa sổ thu gọn — Đã đóng gói thử, chưa phát hành

- [x] Hẹn khung giờ hằng ngày theo Windows, kể cả qua nửa đêm. Tách lượt chờ theo lịch khỏi lượt tự tạm dừng.
- [x] Cho chọn ngủ hoặc tắt máy một lần sau khi tải thành công toàn bộ hàng đợi. Đã thử điều kiện kích hoạt, hủy và đếm ngược 60 giây bằng mô phỏng.
- [x] Thêm cửa sổ luôn nổi theo dõi tiến độ và tốc độ. Đã thử mở, xác nhận thuộc tính luôn nổi và trở về cửa sổ chính trên bản portable.
- [ ] Xác minh ngủ và tắt máy trên máy thử riêng. Thử thêm lượt tải đi qua giờ kết thúc trên mạng thật và nhiều màn hình với DPI khác nhau.

## 0.3.0 · Hoàn thiện trải nghiệm — Đã phát hành

- [x] Đồng bộ nhãn dung lượng, hiện giờ dự kiến khi thêm tệp ngoài lịch tải, ẩn mã ghép nối và làm rõ cách gửi nhóm từ tiện ích. Kiểm tra danh sách dài và hai kích thước màn hình.
- [x] Đo lại ghi trực tiếp 6,9 GB trên cả 0.2.14 và 0.3.0, đối chiếu từng byte. Thử tải HTTPS qua 8 và 16 luồng. Giữ mặc định 8 luồng, tối đa 16.
- [x] Thử ghép nối và gửi nhóm bằng mô phỏng, tạm dừng và tiếp tục bằng bản portable tải HTTPS thật. Kiểm tra nâng cấp từ 6 bản sao 0.2.14–0.2.19.
- [ ] Xác nhận quy trình liền mạch trên Chrome hoặc Edge thật với ứng dụng đang ghép nối.

## 0.3.1 · Đổi định dạng sau khi tải

- [x] Kiểm tra chuyển đổi ảnh, video và âm thanh, từ chối video hỏng, gộp PDF, phục hồi từng trang và kiểm tra trùng.
- [x] Chạy thử cầu nối qua HTTP cục bộ, kiểm tra biểu mẫu tải và lịch sử thư mục, thử nâng cấp từ bản sao 0.3.0.
- [ ] Thử HEIC và chuyển đổi tài liệu bằng LibreOffice.

## 0.3.2 · Đổi tên khi tải hàng loạt

- [x] Đổi tên từng tệp, giữ đuôi tệp khi tên dài, căn giữa nút mở rộng và bỏ vùng kéo thả.
- [x] Cập nhật ô chọn ở popup và menu nổi. Kiểm tra trạng thái chọn một phần và chọn tất cả bằng DOM mô phỏng.
- [ ] Xác nhận giao diện và ghép nối tiện ích trên Chrome và Edge.

## 0.3.3 · Nhắc cập nhật khi mở từ khay

- [x] Mở lại hộp thoại khi có bản mới, tạm ẩn theo phiên đăng nhập Windows và cho phép mở thủ công.
- [ ] Thử đăng xuất và khởi động lại trên máy Windows thật.

## 0.3.7 · Quản lý nhóm và phục hồi hàng đợi

- [x] Chọn từng dòng và tất cả kết quả lọc, tạm dừng, tiếp tục, đổi ưu tiên, gỡ nhóm và giữ tệp hoàn tất. Kiểm tra đổi bộ lọc, chặn gỡ khi còn chạy và khôi phục khi lưu lỗi.
- [x] Tính SHA-256 trong nền, đối chiếu mã nhập, dừng tính và từ chối tệp bị thay đổi. Hiện dung lượng ổ trống ở nơi lưu.
- [x] Tạo bản sao hàng đợi, phục hồi khi tệp chính hỏng hoặc bị thiếu, giữ bản hỏng và đổi mã ghép nối. Cảnh báo khi không cập nhật được bản sao.
- [x] Hiện đếm ngược và lần thử lại, theo dõi kết nối Windows cho lỗi truyền tệp trực tiếp. Đã thử chuyển trạng thái mạng bằng mô phỏng.
- [x] Thêm lối tắt thay liên kết, viền tiêu điểm và bố cục bảng hẹp. Xem ảnh dựng ở 880 × 565 và giao diện sáng 150%, thử hộp thoại tải bằng cửa sổ Windows.
- [x] Đối chiếu gói portable, kiểm tra nâng cấp trên bản sao, kiểm thử Deno và tải HTTPS thật.
- [x] Đổi ngôn ngữ VI/EN và lưu lựa chọn. Đã kiểm tra đồng bộ với tiện ích trong môi trường mô phỏng.
- [x] Kiểm tra ghi Registry của phiên Windows và bốn bài dùng máy chủ cục bộ. Cả 5 bài trong `tools/test-windows.ps1` đều đạt.
- [ ] Thử rút mạng rồi nối lại, ghép tiện ích với ứng dụng trong hồ sơ thử và xác nhận tệp sau khi khởi động lại.

## 0.3.8 · Tải video TikTok

- [x] Hiện nút trên trình phát bị lớp điều khiển che. Ghép mô tả bài đăng với các nguồn video nhận diện được.
- [x] Chuyển từng MP4 được hỗ trợ qua tab khi người dùng bật tải tệp cần đăng nhập. Thử trên Edge với video tự tạo và cầu nối mô phỏng.
- [ ] Xác nhận tải video được phép sử dụng trong phiên đăng nhập thật, gồm chuyển bài và liên kết hết hạn.

## 0.3.9 · Nút tải nhanh TikTok

- [x] Nút tải nhanh dùng cùng nguồn với dòng đang trỏ trong menu. Đã thử bấm sớm, chuyển bài và nhiều video tải trước.

## Quyết định về phạm vi

- **Torrent và Magnet** đã loại khỏi kế hoạch phát triển SuDM.
- **Cookie trình duyệt** chỉ xem xét lại khi có nhu cầu tải thường xuyên nhiều tệp cần đăng nhập mà trình duyệt tải được nhưng SuDM không lấy được. Chưa xếp vào phiên bản nào. Hiện SuDM tiếp tục để trình duyệt xử lý các lượt tải cần phiên đăng nhập và không thu thập cookie hay thông tin đăng nhập.
