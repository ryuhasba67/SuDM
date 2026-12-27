# Su Download Manager (SuDM) · 0.2.5

Trình quản lý tải cho Windows x64, giao diện tiếng Việt đen và vàng gold. SuDM dùng Rust để quản lý hàng đợi và tải tệp HTTP/HTTPS. Video từ trang web và playlist sử dụng yt-dlp, FFmpeg, FFprobe và Deno.

## Chạy bản portable

1. Giải nén trọn thư mục SuDM vào vị trí cố định. Mở **SuDM.exe**. Giữ hai thư mục **bin** và **extension** cạnh tệp EXE. Giao diện được vẽ trực tiếp bằng Rust, không cần WebView2.
2. Mở **Cài đặt** để chọn nơi lưu, số luồng mỗi tệp (mặc định 8, tối đa 16), số tệp đồng thời (mặc định 3, tối đa 6) và trần độ phân giải video. Ngay trong hộp thoại thêm tệp, kéo thanh chọn 1–16 luồng hoặc bấm nhanh **4**, **8**, **16**. Số luồng này chỉ áp dụng cho một tệp và được lưu khi tạm dừng. Tệp đã tải một phần tiếp tục theo các đoạn cũ khi máy chủ cho phép.
3. Chọn **Thêm liên kết** hoặc Ctrl+N, dán URL rồi chọn **Bắt đầu tải**. Chế độ tự động nhận dạng một số trang video và đuôi m3u8, mpd. Chọn **Video từ trang web** nếu URL là trang phát. Chọn **Tệp trực tiếp** khi có URL tệp cụ thể.
4. Bấm tên tệp để xem chi tiết hoặc lỗi. Dùng Ctrl+F để tìm. Icon thư mục mở vị trí tệp. Khi đóng SuDM, các lượt tải dở được tạm dừng. Mở lại và nhấn **Tiếp tục**. Xóa khỏi danh sách sẽ giữ tệp đã hoàn tất và xóa các phần tải dở của mục đó.

## Tiến độ và thông báo

Sau khi thêm tệp, SuDM mở hộp thoại tiến độ. Bấm **Chi tiết luồng** để mở rộng hoặc thu gọn. Mỗi dòng cho biết phần trăm và dung lượng của một luồng HTTP. Rê chuột lên dòng để xem phạm vi byte nếu biết kích thước. Với video do yt-dlp xử lý, SuDM hiển thị số phân đoạn khi nguồn cung cấp dữ liệu. Bấm **Ẩn** để tiếp tục tải trong cửa sổ chính.

Sau khi tải xong, chọn **Mở tệp** hoặc **Mở thư mục** trong hộp thoại hoặc thông báo Windows. Giữ SuDM đang chạy để dùng nút trên thông báo. Một số loại tệp cần xác nhận trước khi mở. Có thể tắt riêng hộp thoại hoặc thông báo tại **Cài đặt → Tải xuống**. Windows cần cho phép SuDM hiển thị biểu ngữ thông báo. Khi gửi thông báo, SuDM đăng ký tên và biểu tượng trong `HKCU\Software\Classes\AppUserModelId\SuDM.SuDownloadManager`.

## Nơi lưu theo loại tệp

Mở **Cài đặt → Thư mục**. Mặc định cả liên kết dán vào app lẫn lượt tải từ trình duyệt đều được phân loại vào Documents, Compressed, Music, Video, Programs hoặc Pictures. Tệp không khớp được lưu ở thư mục tải chính.

- Bấm tên danh mục hoặc bút chì để sửa tên, màu, nơi lưu và quy tắc. Nhập thư mục con để đi theo thư mục tải chính hoặc chọn đường dẫn đầy đủ để cố định nơi lưu.
- Tách các giá trị bằng dấu phẩy. Ví dụ, dùng `pdf, docx` cho đuôi tệp, `example.org` cho địa chỉ và `report-*` cho tên tệp. Địa chỉ và tên tệp được so khớp theo chuỗi con hoặc mẫu có dấu `*`. SuDM bỏ qua khác biệt chữ hoa và chữ thường.
- Chọn khớp một hoặc tất cả nhóm quy tắc đã nhập. Trong từng nhóm, chỉ cần một giá trị khớp. Dùng mũi tên lên xuống để ưu tiên danh mục khớp đầu tiên. Bấm **Áp dụng** rồi **Lưu**.
- Có thể chọn riêng danh mục hoặc **Không phân loại** khi thêm liên kết. Chế độ tự động hiện danh mục dự kiến, cập nhật ngay khi máy chủ trả tên tệp và kiểm tra lại lúc tải xong. Tác vụ dùng quy tắc tại thời điểm thêm. Nếu tải dở từ bản 0.2.0, thư mục tạm vẫn giữ nguyên khi SuDM nhận diện lại tên tệp. Đổi cài đặt không di chuyển các tệp đã tải.

## Chạy nền trên Windows

Mở **Cài đặt → Nâng cao**, chọn các tùy chọn rồi bấm **Lưu**. Hai tùy chọn sau mặc định tắt.

- **Khởi động cùng Windows** chạy SuDM ở khay hệ thống khi tài khoản hiện tại đăng nhập. Windows lưu lệnh chạy EXE kèm `--tray` trong giá trị SuDM ở `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Nếu đổi chỗ thư mục portable, hãy tắt tùy chọn trước khi di chuyển và bật lại từ bản mới.
- **Đóng xuống khay hệ thống** giữ SuDM hoạt động khi bấm X ở cửa sổ chính. Nhấp trái biểu tượng SuDM để mở lại, nhấp phải để chọn **Mở SuDM** hoặc **Thoát SuDM**. Thoát sẽ tạm dừng các lượt tải dở. Nếu Windows không tạo được biểu tượng khay, SuDM giữ cửa sổ chính mở và báo lỗi.

Mục **Nâng cao** cũng có tùy chọn giữ máy hoạt động khi tải, chỉ dùng IPv4, giao diện sáng và kiểm tra bộ công cụ media.

## Ghép nối Chrome, Edge hoặc Opera

**Ứng dụng 0.2.5 và tiện ích 0.2.7** đi kèm trong bản này. Nếu đã dùng ứng dụng 0.2.5, chỉ cần tải lại tiện ích trong trang quản lý và làm mới tab đang xem.

1. Giữ SuDM đang chạy. Trong app, chọn **Tiện ích trình duyệt → Mở thư mục extension**.
2. Mở trang quản lý tiện ích của trình duyệt, chẳng hạn chrome://extensions, edge://extensions hoặc opera://extensions. Bật **Chế độ nhà phát triển**, chọn **Tải tiện ích đã giải nén / Load unpacked**, rồi chọn thư mục **extension** chứa manifest.json. Ghim biểu tượng Su.
3. Sao chép mã ghép nối trong SuDM. Mở popup của tiện ích, dán mã và chọn **Kết nối**. Nếu đổi mã trong app, cần ghép nối lại. Không chia sẻ mã này.
4. Tải lại tab, phát video rồi rê chuột lên video hoặc ảnh để hiện nút tải. Bấm mũi tên trên nút để xem nguồn khác. Có thể nhấp chuột phải trên ảnh, video, âm thanh hoặc liên kết rồi chọn **Tải bằng SuDM**.
5. Mở popup Su để quét tab hiện tại. Chọn video, âm thanh, ảnh hoặc **Tải video từ trang này**. Với TikTok, Facebook Reels và YouTube Shorts, nên mở đường dẫn riêng của video. Trang bảng tin có thể chứa nhiều video hoặc quảng cáo. Nếu nguồn trực tiếp chỉ có hình, thử tải từ trang để yt-dlp tìm cả âm thanh.

### Dùng hộp thoại SuDM khi bấm tải

Tiện ích mở cửa sổ tải riêng. Cửa sổ quản lý vẫn giữ trạng thái trước đó, kể cả khi đang thu nhỏ hoặc chạy ở khay hệ thống. Đóng hộp thoại trước khi xác nhận sẽ bỏ yêu cầu. Đóng hộp thoại tiến độ sau khi xác nhận vẫn tiếp tục tải.

Biểu tượng tải đứng yên ở góc ngoài của ảnh, video hoặc trình phát âm thanh đang trỏ. SuDM ưu tiên phía trên bên phải, sau đó thử phía trên bên trái và các góc ngoài còn lại. Chỉ khi tất cả các góc ngoài đều thiếu chỗ, nút mới nằm trong góc trên bên phải. Với video nhúng, tiện ích có thể đặt nút trên trang chính khi truy cập được cả hai trang.

Bấm biểu tượng tải để gửi riêng mục đang trỏ. Bấm mũi tên nhỏ để xem các nguồn và tên rút gọn. Ảnh được đánh số theo vị trí từ trên xuống, trái sang phải. Nguồn video phát hiện qua mạng được đánh số theo thứ tự phát hiện. Bấm tên để gửi một mục hoặc đánh dấu nhiều ô rồi bấm **Tải … tệp đã chọn**. SuDM mở lần lượt từng yêu cầu để xác nhận. Bấm Esc để đóng danh sách.

Nếu thiếu nút nổi, kiểm tra quyền truy cập trang trong trình quản lý tiện ích và bật **Hiện nút tải khi trỏ vào video và ảnh** ở bánh răng SuDM. Tiện ích dùng quyền scripting để gắn lại nút tải cho tab đã mở khi cập nhật và khi bật popup trên tab thiếu mã hiển thị. Ảnh dưới 48 px mỗi chiều, ảnh vẽ trên canvas và ảnh không có URL HTTP/HTTPS trực tiếp có thể không có nút.

Khi SuDM chạy và đã ghép nối, bấm nút tải trên trang web để mở hộp thoại SuDM. Xác nhận tên tệp, danh mục, nơi lưu và số luồng rồi bấm **Bắt đầu tải**. Khi app đã nhận yêu cầu, tiện ích hủy lượt tải trùng của trình duyệt trước bước chọn tên và dọn mục bị ngắt đó. **Hủy** trong SuDM sẽ bỏ yêu cầu. Các nút tải trên ảnh, video, menu chuột phải và popup cũng mở hộp thoại SuDM.

Để trở lại chế độ tải thông thường, vào biểu tượng bánh răng của tiện ích và tắt **Dùng hộp thoại SuDM khi tải trong trình duyệt**. Có thể bật tắt riêng nút nổi. Những lượt tải không được app nhận, URL blob, cửa sổ riêng tư, nội dung được đánh dấu nguy hiểm và lượt tải do tiện ích khác khởi tạo được để cho trình duyệt xử lý. Tên trong danh sách phụ thuộc vào thông tin máy chủ hoặc trình duyệt cung cấp. Nếu cả hai thiếu tên, tiện ích dùng phần cuối URL.

## Giới hạn và dữ liệu

- Chỉ tải nội dung bạn có quyền sử dụng. SuDM không hỗ trợ vượt DRM, không sao chép cookie và không đăng nhập thay bạn. Nguồn cần phiên, Referer, xác minh người dùng, token mới hay quyền theo vùng có thể không tải được. Các trang và công cụ trích xuất có thể thay đổi bất kỳ lúc nào.
- Các luồng HLS/DASH và trang web do yt-dlp xử lý. Tùy nguồn, số luồng thực và khả năng tiếp tục sẽ khác nhau. Tiến độ media có thể bắt đầu lại khi chuyển từ video sang âm thanh. Tùy chọn độ phân giải là mức tối đa cho các định dạng có sẵn, không chuyển mã.
- HTTP chỉ chia phần nếu máy chủ hỗ trợ Range. Với tệp nhỏ hoặc máy chủ bỏ qua Range, SuDM tải một luồng. Tiếp tục tải theo phần cần ETag mạnh hoặc Last-Modified còn khớp. Nếu không đủ thông tin, SuDM tải lại từ đầu. Cần chỗ trống để ghép các phần, có thể gần gấp đôi kích thước tệp. Thư mục `.sudm-<id>` nằm trong thư mục tạm đã chọn hoặc nơi lưu dự kiến nếu để trống.
- Extension dùng quyền đọc URL và siêu dữ liệu phản hồi HTTP/HTTPS để phát hiện media trong tab, cùng quyền downloads để nhận các lượt tải của trình duyệt. Danh sách tạm nằm trong bộ nhớ phiên trình duyệt. Khi thao tác tải hoặc khi trình duyệt bắt đầu tải và tính năng nhận lượt tải đang bật, tiện ích chuyển URL, tên tệp, loại nội dung và chế độ tải cho app qua 127.0.0.1:47821. Nếu không kết nối được, kiểm tra app đang mở, cổng khả dụng và mã ghép nối còn đúng.
- Cấu hình, lịch sử (kể cả URL có thể chứa token) và mã ghép nối nằm trong %LOCALAPPDATA%\SuDM\queue.json. Tránh chia sẻ tệp này. Bản portable chưa được ký số.

## Phát triển từ mã nguồn

Cần Rust stable cho Windows x64 và công cụ linker phù hợp. Khi dùng GNU cần MinGW-w64 với windres. Chạy các lệnh PowerShell từ gốc dự án.

```powershell
. .\tools\env.ps1
# Chỉ cần tải khi bin trống hoặc muốn cập nhật bộ công cụ media
.\tools\media.ps1
cargo fmt --check
cargo test --release --locked
cargo test --release --locked -- --ignored
.\bin\deno.exe run --allow-read tools/check-ui.js
.\tools\package.ps1
```

Các bài thử đánh dấu ignored cần mạng HTTPS, quyền kết nối localhost và bin đầy đủ. Bài thử popup của extension sử dụng linkedom với dữ liệu mô phỏng. Có thể dùng .\tools\package.ps1 -Offline nếu Cargo đã có đủ thư viện. Bản đóng gói nằm trong dist\SuDM và dist\SuDM-Windows-x64.zip. Khi sửa extension, chọn tải lại tiện ích rồi tải lại trang đang thử.

## Nguồn và giấy phép

- Tham khảo tính năng từ [AB Download Manager](https://github.com/amir1376/ab-download-manager) và [XDM](https://github.com/subhra74/xdm). Mã SuDM được viết riêng.
- Icon giao diện từ [Lucide](https://lucide.dev/), giấy phép trong extension/LUCIDE-LICENSE.txt. Logo mũi tên vàng và chữ Su được vẽ bằng tools/icons.ps1 trong mã nguồn.
- [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases), [FFmpeg](https://ffmpeg.org/) từ [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases) bản win64 LGPL, [Deno](https://github.com/denoland/deno/releases). Các tiện ích này chạy thành tiến trình riêng. Bản dựng yt-dlp.exe có thể chứa thành phần GPL. Xem phần Licensing của dự án gốc và các tệp giấy phép trong bin trước khi phân phối lại.
