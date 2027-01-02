# Su Download Manager (SuDM) · 0.3.9

Trình quản lý tải cho Windows x64, giao diện tiếng Việt đen và vàng gold. SuDM dùng Rust để quản lý hàng đợi và tải tệp HTTP/HTTPS. Video từ trang web và playlist sử dụng yt-dlp, FFmpeg, FFprobe và Deno.

## Chạy bản portable

1. Giải nén trọn thư mục SuDM vào vị trí cố định. Mở **SuDM.exe**. Giữ hai thư mục **bin** và **extension** cạnh tệp EXE. Giao diện được vẽ trực tiếp bằng Rust, không cần WebView2.
2. Mở **Cài đặt** để chọn nơi lưu, số luồng mỗi tệp (mặc định 8, tối đa 16), số tệp đồng thời (mặc định 3, tối đa 6) và trần độ phân giải video. Trong hộp thoại thêm tệp, mở **Cài đặt nâng cao**, kéo thanh chọn 1–16 luồng hoặc bấm nhanh **4**, **8**, **16**. Giới hạn áp dụng cho từng tệp trong lượt tải và được lưu khi tạm dừng. Tệp đã tải một phần tiếp tục theo các đoạn cũ khi máy chủ cho phép.
3. Chọn **Thêm liên kết** hoặc Ctrl+N, dán URL, sửa tên tệp nếu cần rồi chọn **Bắt đầu tải**. Khi mở từ trình duyệt, bấm biểu tượng liên kết ở góc trên phải để xem hoặc sửa URL.
4. Bấm tên tệp để xem chi tiết hoặc lỗi. Dùng Ctrl+F để tìm. Icon thư mục mở vị trí tệp. Nếu chưa bật lịch tải, sau khi thoát SuDM hãy mở lại và nhấn **Tiếp tục** để tải tiếp.

Khi gỡ một mục hoàn tất, SuDM mặc định giữ tệp. Muốn xóa vĩnh viễn, kiểm tra tên và thư mục, đánh dấu **Xóa cả tệp trên ổ đĩa** rồi chọn **Gỡ và xóa tệp**. Tệp không qua Thùng rác. Với lượt tải mới, SuDM kiểm tra mã định danh, thời gian sửa và dung lượng trước khi xóa. Lịch sử cũ chỉ có tên, thư mục và dung lượng. Nếu tệp không còn ở đó, bỏ dấu chọn để chỉ gỡ mục. **Xóa lịch sử hoàn tất** luôn giữ tệp trên ổ đĩa. Gỡ lượt tải dở chỉ dọn các phần tải tạm của lượt đó.

## Chọn và xử lý nhiều lượt tải

- Đánh dấu ô bên trái tên tệp hoặc bấm **Chọn tất cả** để chọn mọi kết quả của bộ lọc và từ khóa hiện tại, kể cả các hàng ngoài màn hình. Khi đổi bộ lọc hoặc tìm kiếm, các mục bị ẩn sẽ mất dấu chọn. Kiểm tra số mục ở **Đã chọn** trước khi thao tác.
- **Tạm dừng** và **Tiếp tục** áp dụng cho các lượt đủ điều kiện. **Ưu tiên** áp dụng cho các lượt chưa hoàn tất. **Bỏ chọn** đưa thanh công cụ về các lệnh chung.
- Muốn gỡ nhóm, hãy tạm dừng và đợi tất cả các lượt đang tải dừng hẳn. Chọn **Gỡ → Gỡ mục** để xóa các mục khỏi danh sách và dọn phần tải dở của chúng. Các tệp hoàn tất vẫn ở trên ổ đĩa.
- Nhấn Tab hoặc Shift+Tab để di chuyển giữa các nút. Viền vàng cho biết nút đang được chọn. Khi bảng hẹp, bấm tên tệp hoàn tất để xem giờ và ngày lưu.

## Kiểm tra SHA-256 sau khi tải

Bấm tên tệp đã hoàn tất → **Kiểm tra SHA-256**. Nếu có mã từ nhà phát hành, dán đủ 64 ký tự thập lục phân rồi bấm **Tính SHA-256**. Có thể để trống ô nhập để chỉ lấy mã, bấm **Sao chép** hoặc dán mã đối chiếu sau. SuDM chấp nhận chữ hoa và chữ thường, đọc tệp trên máy và cho phép dừng bằng **Dừng** hoặc đóng hộp thoại.

Kết quả áp dụng cho tệp đã lưu, kể cả sau khi đổi định dạng. Nếu mã không khớp, kiểm tra đúng phiên bản và nguồn trước khi mở tệp. Nếu tệp đã bị di chuyển, thay đổi hoặc đang được ghi, SuDM có thể từ chối đọc tệp.

## Hộp thoại tải và thư mục gần đây

Dòng **Còn trống** cho biết dung lượng khả dụng ở nơi lưu đang chọn. Nếu nhiều tệp được chia theo danh mục, hãy chọn thư mục chung để xem dung lượng của ổ đó. Trong **Cài đặt → Thư mục**, có thể xem riêng ổ lưu và ổ tạm. Dung lượng trống có thể thay đổi trong lúc tải, nhất là khi đổi định dạng.

Hộp thoại tải từ trình duyệt mở ở giữa màn hình. Bạn có thể kéo cửa sổ đến vị trí khác. Khi nội dung thay đổi, SuDM giữ vị trí bạn vừa kéo. Lượt mới lại mở ở giữa màn hình.

- **Cài đặt nâng cao** mặc định thu gọn mỗi khi mở hộp thoại tải đơn hoặc tải hàng loạt. Mở mục này để chỉnh **Số luồng tối đa**, **Ưu tiên** và **Tốc độ mỗi tệp**. Thu gọn lại hoặc đổi số dòng đang xem vẫn giữ các giá trị đã chọn cho lượt tải hiện tại.
- **Lưu vào** mặc định theo danh mục. Bấm đường dẫn hoặc mũi tên xuống để chọn nhanh một trong 10 thư mục đã dùng gần nhất. Nếu danh sách trống, SuDM mở trình chọn thư mục.
- Bấm **…** để chọn thư mục khác. Bấm mũi tên quay lại hoặc đổi danh mục để dùng lại vị trí tự động. Thư mục chọn riêng được giữ khi tên tệp thay đổi hoặc khi tải tiếp.
- Tải đơn và tải hàng loạt dùng chung danh sách. SuDM ghi nhớ thư mục đã chọn khi thêm lượt tải thành công hoặc khi đổi nơi lưu thành công. Thư mục vừa dùng đứng đầu và không lặp lại. Bấm **Xóa lịch sử thư mục** để xóa danh sách này. Các tệp, lượt tải và thư mục trên ổ đĩa vẫn được giữ.

## Đổi định dạng sau khi tải

Chọn **Đổi định dạng** cạnh tên tệp. Mặc định là **Giữ nguyên**. Dòng **Sẽ lưu** cho biết tên dự kiến. Khi dùng phân loại tự động, SuDM xét tên đầu ra, chẳng hạn video đổi sang MP3 được lưu trong Music. Nếu SuDM chưa nhận ra loại tệp, hãy chờ dò thông tin. Tệp không thuộc các nhóm dưới đây vẫn tải bình thường.

| Nguồn | Lựa chọn |
| --- | --- |
| PNG, JPG, JPEG, WebP, HEIC, BMP, ICO | JPG, PNG, WebP, PDF, Gộp PDF, Nén nhẹ |
| MP4, MKV, MOV, AVI, WebM | MP4, MP3, WAV, M4A, GIF, Nén nhẹ |
| MP3, WAV, M4A, FLAC, OGG | MP3, WAV, M4A, Nén nhẹ |
| PDF | Word (DOCX) |
| DOCX, XLSX, PPTX | PDF |

- **Tải hàng loạt** cho phép chọn riêng theo nhóm trong hộp thoại trình duyệt và **Thêm nhiều liên kết**. Danh sách ban đầu hiện tối đa 4 dòng. Bấm **Xem thêm** để xem tối đa 7 dòng, cuộn trong danh sách nếu còn tệp, hoặc bấm **Thu gọn**. Các dòng ẩn vẫn được xử lý. Trong hộp thoại trình duyệt, bấm **×** để bỏ một mục trước khi tải.
- Bấm tên tệp hoặc biểu tượng bút chì để đổi tên. Nhấn **Enter** hoặc bấm dấu tích để lưu, **Esc** để hủy. SuDM giữ phần đuôi và tự cập nhật theo định dạng đầu ra. Khi tên dài, rê chuột lên tên để xem đầy đủ. Trong **Thêm nhiều liên kết**, tắt **Đánh số từ 001** để đặt tên riêng từng tệp.
- Nếu chọn JPG cho 3 ảnh WebP và 1 ảnh JPG, SuDM đổi 3 ảnh WebP và lưu nguyên nội dung ảnh JPG. JPG và JPEG được coi là cùng định dạng.
- **PDF** tạo một tệp cho mỗi ảnh. **Gộp PDF** tạo một tài liệu theo thứ tự danh sách, lấy tên ảnh đầu tiên. Ảnh trong PDF dùng JPEG nền trắng. Đổi ảnh có độ trong suốt sang JPG cũng dùng nền trắng. Mỗi ảnh sau giải mã được giới hạn ở 256 MiB.
- Khi gộp PDF, mỗi ảnh có tiến độ tải riêng. Nếu bạn đổi nơi lưu giữa chừng, SuDM giữ các phần đã tải trong thư mục tạm ban đầu và lưu PDF ở nơi mới. Giữ ổ cũ kết nối cho đến khi tác vụ kết thúc. SuDM dọn thư mục tạm sau khi lưu thành công hoặc khi bạn gỡ tác vụ.
- **Nén nhẹ** xuất ảnh WebP, video MP4 hoặc âm thanh MP3. Dung lượng thực tế phụ thuộc nguồn và có thể tăng. Nén và chuyển mã có thể làm giảm chất lượng. GIF không có tiếng. Để tách âm thanh, video phải có luồng âm thanh.
- Nếu FFmpeg báo lỗi hoặc SuDM phát hiện bản chuyển đổi ngắn hơn đáng kể so với luồng đã chọn, SuDM sẽ dừng trước khi lưu kết quả. Hãy kiểm tra tệp nguồn trước khi thử lại. Một số nguồn không cung cấp đủ thông tin để đối chiếu thời lượng.
- FFmpeg và FFprobe đi kèm xử lý video, âm thanh, HEIC và nén ảnh. Đổi PDF và tài liệu Office cần cài **LibreOffice** ở vị trí mặc định trên Windows, gồm Writer, Calc và Impress. PDF sang DOCX có thể thay đổi bố cục. SuDM không nhận dạng chữ trong ảnh quét.
- SuDM chuyển đổi cục bộ trong thư mục tạm. Cần đủ chỗ cho cả nguồn và kết quả. Sau khi tải xong, dòng trạng thái chuyển sang **Đang đổi định dạng** với thanh tiến trình riêng. Khi chưa đo được phần trăm, thanh chạy liên tục. Chỉ sau khi lưu thành công, SuDM mới báo **Hoàn tất**, gửi thông báo Windows nếu đã bật và cho phép mở tệp kết quả. SuDM chỉ lưu bản đã đổi ở đích. Nếu có lỗi, mở chi tiết để xem nguyên nhân. Bấm **Tiếp tục** để thử lại, một số nguồn có thể phải tải lại.

## Theo dõi lượt tải

Khi biết dung lượng và tốc độ, SuDM ước tính thời gian còn lại dưới tên tệp. Rê chuột trên biểu đồ để xem từng mẫu tốc độ trong 60 giây gần nhất. Khi đủ chiều rộng, SuDM hiện cả mức cao nhất đã ghi nhận trong khoảng này. Tốc độ trên biểu đồ là tổng của các lượt đang tải.

## Lịch tải và cửa sổ thu gọn

- Chọn **Lịch tải** cạnh **Tạm dừng tất cả**. Bật giới hạn theo giờ, nhập giờ bắt đầu và kết thúc rồi bấm **Áp dụng**. Ví dụ, 22:00 đến 06:00 cho phép tải từ 22 giờ đến trước 6 giờ sáng hôm sau theo đồng hồ Windows. Bấm lại nút đồng hồ để sửa hoặc bỏ lịch.
- Ngoài khung giờ, SuDM dừng các lượt đang chạy và xếp hàng lại. Lượt bạn tự tạm dừng vẫn chờ **Tiếp tục**. Nguồn không hỗ trợ tải tiếp có thể phải tải lại từ đầu. Khi có lịch, các lượt đang chạy hoặc đang chờ lúc thoát sẽ tự vào hàng đợi khi mở lại, trừ lượt đang xác minh liên kết mới hoặc đổi nơi lưu.
- Giữ SuDM chạy, có thể thu xuống khay. Lịch không tự bật máy, đánh thức Windows hay mở ứng dụng.
- Để **Ngủ** hoặc **Tắt máy** sau khi tải xong, thêm các tệp trước, xử lý các lượt tạm dừng hoặc lỗi rồi chọn thao tác ở phần dưới của **Lịch tải**. Không cần bật giới hạn theo giờ. Tùy chọn mặc định là **Không làm gì**. SuDM chỉ thực hiện một lần, khi tất cả lượt tải đã thành công. Hãy lưu công việc trước khi hẹn tắt máy.
- Trong 60 giây đếm ngược, bấm **Hủy**, nhấn Esc hoặc thu nhỏ cửa sổ chính để giữ máy hoạt động. Thao tác thêm tệp, tạm dừng, lỗi tải cuối cùng, yêu cầu mới từ trình duyệt hoặc thoát ứng dụng cũng hủy lựa chọn. Windows có thể từ chối lệnh nếu máy không hỗ trợ hoặc tài khoản thiếu quyền.
- Bấm **Thu gọn** hoặc biểu tượng cửa sổ bên trái nút thư mục để mở cửa sổ luôn nổi. Cửa sổ hiển thị tổng tốc độ, số lượt tải và tiến độ của tệp đang tải đầu tiên. Bấm mũi tên mở rộng hoặc đóng cửa sổ nhỏ để trở lại màn hình chính.
- Ngoài giờ tải, nút xác nhận khi thêm tệp hiện giờ dự kiến, chẳng hạn **Tải lúc 22:00**. Tệp sẽ vào hàng đợi và có thể phải đợi nếu những lượt khác đang chiếm hết số chỗ tải song song.

## Tải nhiều tệp và giới hạn tốc độ

Bấm **Thêm nhiều liên kết** hoặc Ctrl+Shift+N. Dán mỗi liên kết HTTP/HTTPS trên một dòng hoặc chọn **Nhập TXT** để nối thêm nội dung tệp UTF-8. Mỗi lần nhận tối đa 256 KiB văn bản và 128 liên kết mới. SuDM bỏ qua địa chỉ sai, trùng trong danh sách hoặc đã có trong hàng đợi với cùng chế độ và đầu ra. Phần sau dấu # được bỏ khi so khớp, phần truy vấn vẫn được giữ.

Chọn thư mục riêng hoặc giữ cách lưu theo danh mục. Mở **Cài đặt nâng cao** để chỉnh số luồng, ưu tiên và tốc độ cho cả nhóm. **Đánh số từ 001** dùng tiền tố tùy chọn và đuôi tệp được phát hiện khi tải. **Bắt đầu tải** đưa tệp vào hàng đợi tự chạy. **Xếp hàng** giữ tệp ở trạng thái tạm dừng đến khi bấm **Tiếp tục**. Khi có chỗ, SuDM chọn các lượt sẵn sàng theo ưu tiên cao, bình thường, thấp. Cùng mức ưu tiên thì tệp thêm trước được tải trước. Đổi ưu tiên giữ nguyên các lượt đang chạy.

Nút **Giới hạn** cạnh biểu đồ đặt trần chung. Đặt trần riêng trong **Cài đặt nâng cao** khi thêm hoặc mở **Ưu tiên và tốc độ** trong chi tiết lượt tải. Bấm số để nhập KiB/s, 1 MiB/s bằng 1.024 KiB/s. Giá trị 0 bỏ giới hạn ở cấp tương ứng. Mọi luồng HTTP của một tệp dùng chung trần riêng và chia sẻ trần chung với các tệp khác. Thay đổi có hiệu lực ngay khi lưu. Tốc độ hiển thị có thể dao động do bộ đệm và cách lấy trung bình.

Với yt-dlp, SuDM dành một phần băng thông theo số lượt song song và trần riêng khi bắt đầu, dùng một luồng tải đoạn nếu có giới hạn. Ví dụ, với trần chung 6 MiB/s và 3 lượt song song, video đầu tiên nhận tối đa 2 MiB/s kể cả khi chưa có tệp khác. Mức thực tế phụ thuộc giao thức và công cụ tải. Tạm dừng các lượt qua yt-dlp trước khi đổi trần chung hoặc chia lại băng thông, sau đó bấm **Tiếp tục**.

## Tên, dung lượng và chế độ tải

SuDM dò thông tin trong nền khi bạn nhập liên kết hoặc gửi từ tiện ích. Số có dấu **≈** là ước tính. Một số nguồn phát trực tiếp hoặc chia đoạn chỉ cho biết kích thước khi tải. Bạn vẫn có thể bắt đầu khi đang dò. Tên đã sửa được giữ khi tạm dừng và tiếp tục. Với video ghép từ nhiều luồng, SuDM dùng đuôi tệp đúng với định dạng đầu ra.

Khi tải xong, nếu tên cuối cùng trùng với tệp trong thư mục đích, SuDM hỏi trước khi lưu. **Lưu thành tệp mới** giữ tệp cũ và thêm số đầu tiên còn trống trước đuôi tệp, chẳng hạn `video (1).mp4` hoặc `video (2).mp4`. Nhấn **Esc** cũng giữ cả hai. **Ghi đè** thay thế tệp cũ. Nếu tệp đã thay đổi trong lúc bạn chọn, SuDM kiểm tra lại và hỏi lại khi cần. SuDM không cho ghi đè thư mục hoặc liên kết.

- **Tự động (đề xuất)** dùng thông tin từ trình duyệt và phản hồi máy chủ để chọn cách tải. Bấm dòng có biểu tượng thông tin dưới chế độ để xem giải thích.
- **Tệp trực tiếp** tải trực tiếp ảnh, tài liệu, tệp nén hoặc video có địa chỉ tệp riêng. Máy chủ cho phép thì SuDM chia tệp thành nhiều phần để tải song song.
- **Video trên web** tìm video trong trang phát hoặc danh sách HLS/DASH và ghép hình với tiếng nếu cần. Mặc định lấy chất lượng tốt nhất. Đặt giới hạn tại **Cài đặt → Tải xuống**.

Trong **Cài đặt → Tải xuống → Kết nối và chất lượng**, **Ưu tiên video không watermark trên TikTok và Douyin** mặc định bật cho lượt tải mới từ trang. SuDM ưu tiên bản phát trong giới hạn độ phân giải và vẫn tải bản có dấu nếu chỉ có bản đó. Tùy chọn dựa vào thông tin định dạng của nguồn. Tệp trực tiếp và dấu đã chèn vào hình ảnh được giữ nguyên.

## Cập nhật SuDM

Khi bật kiểm tra tự động, SuDM tìm bản mới lúc khởi động và mỗi 6 giờ. Khi bạn nhấp biểu tượng khay hoặc chọn **Mở SuDM**, ứng dụng hiện ngay hộp thoại **Cập nhật SuDM** nếu đã tìm thấy bản mới. Nếu chưa, SuDM kiểm tra lại trong nền và hiện hộp thoại khi tìm thấy bản mới. Các lần mở từ khay trong cùng một phút dùng chung kết quả kiểm tra.

Chọn **Không hiển thị lại cho đến lần bật máy sau** để tạm ẩn hộp thoại tự động, kể cả khi thoát hẳn rồi mở lại SuDM. Tùy chọn này hết hiệu lực khi đăng xuất Windows hoặc khởi động lại máy. Bạn vẫn có thể bấm **Cập nhật SuDM** ở thanh bên hoặc bấm thông báo Windows để mở hộp thoại và bỏ chọn. Việc ẩn hộp thoại giữ nguyên cài đặt tự tải và cài khi thoát.

Chọn **Cập nhật và mở lại** để tải, kiểm tra SHA-256, giải nén và đối chiếu phiên bản EXE cùng tiện ích. Khi đạt 100%, SuDM chờ các lượt tải và yêu cầu trình duyệt hoàn tất, sau đó thoát để thay tệp và mở lại. Nếu đã tải xong, chọn **Cài và mở lại**. Tùy chọn tự tải trong **Cài đặt → Cập nhật** vẫn mặc định bật. Chọn **Để khi thoát** để cài gói đã chuẩn bị vào lần thoát hẳn. Thu xuống khay vẫn giữ ứng dụng chạy.

SuDM đọc bản phát hành từ `ryuhasba67/SuDM` qua HTTPS. Với bản công khai bạn không cần đăng nhập. Nếu kho riêng tư, SuDM dùng GitHub CLI đi kèm và cần tài khoản có quyền đọc. Để đăng nhập lần đầu, mở PowerShell trong thư mục chứa SuDM.exe và chạy `.\bin\gh.exe auth login --hostname github.com --web`. Thông tin xác thực do GitHub CLI quản lý. Ứng dụng không lưu token GitHub vào lịch sử tải.

Khi phát hành, đồng bộ phiên bản trong Cargo.toml, assets/app.rc và extension/manifest.json, cập nhật Cargo.lock và đóng gói bằng `tools/package.ps1`. Trước khi build, viết thay đổi chính trên một dòng đầu trong `RELEASE.md`, dùng cùng nội dung cho ghi chú GitHub Release. Đăng bản ổn định dạng `vX.Y.Z`, đánh dấu Latest và đính kèm `SuDM-Windows-x64.zip`. Ứng dụng nhận cập nhật khi bản ổn định đã có ZIP. Riêng tag `v0.3.9` kích hoạt GitHub Actions để kiểm thử trên Windows, đóng gói, đối chiếu SHA-256 của tệp đã tải lên rồi công bố bản phát hành. Bản nháp và bản thử nghiệm được bỏ qua. SuDM xác minh SHA-256 do GitHub cung cấp, danh sách tệp và phiên bản EXE. Nếu thay đổi cấu trúc gói, cần cập nhật trước danh sách trong `tools/install-update.ps1`. Giữ thư mục cài đặt có quyền ghi và đủ chỗ cho ZIP, bản giải nén và bản cũ trong lúc thay thế.

## Sao lưu và phục hồi hàng đợi

SuDM lưu hàng đợi tại `%LOCALAPPDATA%\SuDM\queue.json` rồi cập nhật bản sao `queue.bak`. Nếu không ghi được bản sao, SuDM cảnh báo và giữ thay đổi đã ghi vào tệp chính. Bản sao có thể thiếu những thay đổi gần nhất.

Khi mở ứng dụng, nếu tệp chính bị thiếu hoặc dữ liệu không hợp lệ và bản sao còn đọc được, SuDM khôi phục từ bản sao. Tệp chính bị hỏng được giữ dưới tên `queue.corrupt-<id>.json`. Kiểm tra lại những lượt đã tạm dừng, bấm **Tiếp tục** khi sẵn sàng và ghép nối lại tiện ích vì mã cũ đã đổi. Nếu cả hai bản đều hỏng, SuDM báo lỗi và giữ nguyên dữ liệu. Hãy sao lưu cả thư mục trước khi sửa thủ công.

## Khôi phục lượt tải và đổi ổ lưu

Với lỗi HTTP 401, 403 hoặc 410 của tệp trực tiếp, bấm **Thay liên kết** ngay trên dòng lỗi để nhập địa chỉ mới. Máy chủ cũng có thể yêu cầu đăng nhập.

Với một số lỗi truyền tệp HTTP trực tiếp, khi Windows báo mất kết nối, dòng tải chuyển sang **Chờ mạng**. SuDM kiểm tra lại khoảng 2 giây một lần và đưa lượt tải trở lại hàng đợi khi Windows báo có Internet. Lịch tải, lệnh tạm dừng thủ công và thời gian chờ do máy chủ yêu cầu vẫn có hiệu lực. Khi Windows không xác định được kết nối, SuDM dùng lịch thử lại thông thường. Danh sách hiện số giây còn lại và lần thử.

**Thay liên kết tải trực tiếp.** Bấm tên tệp đang tạm dừng hoặc gặp lỗi. Chọn **Mở trang nguồn** để lấy liên kết mới. Nếu không có trang nguồn, SuDM có thể mở trang chủ của máy chủ tải. Chọn **Thay liên kết**, dán URL HTTP/HTTPS rồi bấm **Kiểm tra và tiếp tục**. Ô nhập được che vì liên kết có thể chứa mã truy cập.

- Nếu đã tải một phần, SuDM cần tệp tạm và mốc tiến độ hợp lệ, máy chủ hỗ trợ Range, kích thước và ETag mạnh trùng khớp. Chỉ khớp tên, dung lượng hoặc ngày sửa là chưa đủ. SuDM kiểm tra tối đa 64 KiB đầu mỗi phần đã lưu khi cùng nguồn và đường dẫn. Khi đổi máy chủ hoặc đường dẫn, SuDM đọc lại toàn bộ số byte đã lưu từ nguồn mới để so sánh. Bước này có thể dùng nhiều băng thông.
- Khi kiểm tra không đạt, liên kết cũ và phần tải dở được giữ lại. Nếu chưa có dữ liệu, SuDM có thể nhận tệp mới từ đầu. Chức năng thay liên kết áp dụng cho tệp trực tiếp. Video do yt-dlp xử lý dùng cơ chế riêng của công cụ.
- Với lượt từ trình duyệt, tiện ích 0.3.9 gửi thêm địa chỉ trang nguồn nếu biết. Địa chỉ trang này được bỏ phần truy vấn và phần sau dấu # trước khi lưu trong lịch sử. Một số trang vì thế có thể mở ở danh sách chung. URL tải vẫn được giữ nguyên để tải tiếp.

**Khi mất kết nối.** SuDM giới hạn thời gian kết nối 12 giây và chờ mỗi lần đọc HTTP 30 giây. Luồng tải theo phần có thể thử lại nhanh hai lần khi gián đoạn. Với lỗi mạng tạm thời hoặc HTTP 408, 425, 429, 500, 502, 503, 504, lượt tải nhường chỗ trong hàng đợi và thử lại tối đa 6 lần sau 3, 6, 12, 24, 48 và 90 giây. Nếu máy chủ yêu cầu chờ lâu hơn, SuDM tôn trọng Retry-After dạng giây tới 300 giây, còn giá trị lớn hơn hoặc không đọc được sẽ dừng tự thử. Bấm **Tạm dừng** để ngừng chờ. Nguồn không hỗ trợ tải tiếp an toàn có thể cần tải lại từ đầu.

**Khi thiếu chỗ.** Với dung lượng đã biết, SuDM kiểm tra ổ tạm và ổ lưu trước khi tải. Nếu trên cùng ổ, chỉ tính phần còn thiếu của tệp HTTP đã xác minh. Khi hai ổ khác nhau, ổ lưu cần đủ chỗ cho cả tệp. Bấm tên tệp rồi **Đổi nơi lưu** để chọn thư mục mới và tiếp tục. Với tệp HTTP có mốc hợp lệ, SuDM sao chép các phần đã lưu rồi kiểm tra mốc mới trước khi dọn dữ liệu cũ. Dữ liệu tạm của công cụ media hoặc tệp không có mốc tải tiếp vẫn ở vị trí cũ nếu thư mục tạm đã có nội dung. Dung lượng media có thể chỉ là ước tính, ghép hoặc tách tiếng cần thêm chỗ. Lượt tải chưa rõ kích thước và các tác vụ ghi đồng thời vẫn có thể làm đầy ổ đĩa.

## Tiến độ và thông báo

Cột **Thời gian tải** cộng thời gian SuDM tải và hoàn thiện tệp theo giờ, phút, giây. Thời gian xếp hàng, tạm dừng và chờ bạn xử lý tên trùng được bỏ qua. Cột **Hoàn tất lúc** hiện giờ và ngày theo đồng hồ Windows khi SuDM lưu xong tệp. Lượt tải cũ chưa có dữ liệu thời gian sẽ hiện dấu **—**.

Tốc độ tải và thời gian còn lại dựa trên số byte nhận được trong tối đa 3 giây gần nhất. Biểu đồ cập nhật mỗi giây, kể cả khi cửa sổ thu nhỏ. Khi tất cả lượt tải đã dừng hoặc hoàn tất, tốc độ hiện tại về 0. Biểu đồ vẫn giữ lịch sử 60 giây gần nhất.

Sau khi thêm tệp, SuDM mở hộp thoại tiến độ. Bấm **Chi tiết luồng** để mở rộng hoặc thu gọn. Mỗi dòng cho biết tiến độ của một phần HTTP. Với tệp lớn hỗ trợ Range, luồng rảnh nhận phần kế tiếp trong hàng đợi. Số phần có thể lớn hơn số luồng. Rê chuột lên dòng để xem phạm vi byte nếu biết kích thước. Với video do yt-dlp xử lý, SuDM hiển thị số phân đoạn khi nguồn cung cấp dữ liệu. Bấm **Ẩn** để tiếp tục tải trong cửa sổ chính.

Với HTTP Range, SuDM dùng ngay số luồng bạn chọn nếu còn đủ phần để tải. Ví dụ, nếu bạn chọn 8 luồng, SuDM giữ tối đa 8 luồng trong suốt lượt tải. Khi chỉ còn 3 phần, tối đa 3 luồng tiếp tục làm việc. Tệp nhỏ hoặc lượt tải tiếp có thể dùng ít luồng hơn ngay từ đầu. SuDM không tự tăng giảm giới hạn theo tốc độ mạng.

SuDM ghi mỗi phần vào đúng vị trí trong cùng một tệp tạm ngay khi nhận dữ liệu. Khi đủ các phần, ứng dụng đồng bộ dữ liệu rồi đổi tên tệp. Để giảm thời gian chờ cuối lượt, hãy để trống thư mục tạm hoặc chọn thư mục tạm cùng ổ với nơi lưu. Nếu hai thư mục ở hai ổ khác nhau, SuDM cần sao chép tệp sang ổ đích.

Với HTTP Range, SuDM cho Windows thêm thời gian gom các lần ghi. Khi có dữ liệu mới, SuDM đồng bộ nền sau khoảng 10 giây, hoặc sớm hơn nếu đã qua ít nhất 5 giây và đã ghi thêm 160 MiB. Nếu ổ đĩa đang bận, mốc lưu có thể muộn hơn. Khi tạm dừng, gặp lỗi hoặc hoàn tất, ứng dụng đồng bộ riêng. Nếu mất điện hay ứng dụng bị đóng đột ngột, SuDM có thể phải tải lại dữ liệu sau mốc lưu thành công gần nhất.

Sau khi tải xong, chọn **Mở tệp** hoặc **Mở thư mục** trong hộp thoại hoặc thông báo Windows. Giữ SuDM đang chạy để dùng nút trên thông báo. Một số loại tệp cần xác nhận trước khi mở. Có thể tắt riêng hộp thoại hoặc thông báo tại **Cài đặt → Tải xuống**. Windows cần cho phép SuDM hiển thị biểu ngữ thông báo. Khi gửi thông báo, SuDM đăng ký tên và biểu tượng trong `HKCU\Software\Classes\AppUserModelId\SuDM.SuDownloadManager`.

**Mở thư mục** dùng trình quản lý tệp đã đăng ký với Windows. Nếu dùng Arke, hãy bật **Open folders in Arke** trong Arke. SuDM yêu cầu chọn sẵn tệp đã tải xong. Nếu tệp đã được di chuyển hoặc không chọn được, SuDM mở thư mục lưu ban đầu nếu thư mục đó vẫn còn.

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

**Ứng dụng và tiện ích 0.3.9** đi kèm trong bản này. Nếu đang dùng bản cũ, thoát hẳn SuDM, mở bản mới và tải lại tiện ích trong trang quản lý, sau đó làm mới tab đang xem.

SuDM chỉ cập nhật thư mục **extension** cạnh EXE đang chạy. Nếu có nhiều bản portable, mở **Tiện ích trình duyệt** trong app để xem và sao chép đúng đường dẫn. Nút **Tải lại** của trình duyệt đọc lại thư mục đã nạp. Nếu sai thư mục, tắt tiện ích cũ, nạp đúng thư mục rồi ghép nối lại.

1. Giữ SuDM đang chạy. Trong app, chọn **Tiện ích trình duyệt → Mở thư mục extension**.
2. Mở trang quản lý tiện ích của trình duyệt, chẳng hạn chrome://extensions, edge://extensions hoặc opera://extensions. Bật **Chế độ nhà phát triển**, chọn **Tải tiện ích đã giải nén / Load unpacked**, rồi chọn thư mục **extension** chứa manifest.json. Ghim biểu tượng Su.
3. Trong SuDM, chọn **Sao chép mã**. SuDM ẩn mã trên màn hình. Mở popup của tiện ích, dán mã rồi chọn **Kết nối**. Nếu đã ghép nối và ứng dụng đang đóng, mở lại SuDM rồi chọn **Thử lại** trong popup. Nếu đổi mã trong ứng dụng, cần ghép nối lại. Không chia sẻ mã này.
4. Tải lại tab, phát video rồi rê chuột lên video hoặc ảnh để hiện nút tải. Bấm mũi tên trên nút để xem nguồn khác. Có thể nhấp chuột phải trên ảnh, video, âm thanh hoặc liên kết rồi chọn **Tải bằng SuDM**.
5. Mở popup Su để quét tab hiện tại. Chọn video, âm thanh, ảnh hoặc **Tải video từ trang này**. Với TikTok, Facebook Reels và YouTube Shorts, nên mở đường dẫn riêng của video. Trang bảng tin có thể chứa nhiều video hoặc quảng cáo. Nếu nguồn trực tiếp chỉ có hình, thử tải từ trang để yt-dlp tìm cả âm thanh.

### Tải tệp cần đăng nhập

1. Mở trang HTTPS đã đăng nhập, chẳng hạn [AVL Driver Master](https://avldrivermaster.badinh.academy/vi/). Mở tiện ích SuDM, kiểm tra **Bắt lượt tải từ trình duyệt** và **Dùng SuDM trên…** đang bật. Bật **Tải tệp cần đăng nhập**. Tùy chọn mặc định tắt và chỉ áp dụng cho đúng trang HTTPS đã chọn, kể cả cổng kết nối.
2. Nếu cùng liên kết đang báo lỗi ở 0 B trong SuDM, gỡ mục lỗi đó trước để tránh trùng. Bấm nút tải **trên trang**, rồi xác nhận trong SuDM. Dán URL vào ứng dụng hoặc dùng menu chuột phải không kích hoạt chế độ này.
3. Giữ trình duyệt và SuDM mở. Trình duyệt dùng phiên hiện tại, gửi dữ liệu tệp qua kết nối đã ghép nối trên 127.0.0.1. SuDM không đọc hoặc lưu cookie. Bạn vẫn chọn được tên, thư mục và giới hạn tốc độ. Tệp dùng một luồng và tải lại từ đầu khi tiếp tục. Sau khi thoát ứng dụng hoặc trình duyệt, hãy bắt đầu lại từ trang nguồn.

Với lượt tải do trình duyệt khởi tạo, chế độ này dành cho tệp HTTPS trực tiếp, cùng nguồn, không có chuỗi truy vấn và xác định được dung lượng. Trình duyệt giữ lượt tải gốc nếu liên kết không phù hợp, nếu lần kiểm tra gặp trang đăng nhập, nếu SuDM không nhận yêu cầu hoặc đã có lượt trùng. Khi cần tải trực tiếp bằng trình duyệt, giữ **Alt** khi bấm liên kết.

Trên **www.tiktok.com**, mở riêng video và bật **Tải tệp cần đăng nhập**. Rê chuột lên video rồi bấm nút ở góc trên trái, hoặc bấm nút tải cạnh **một video MP4** trong danh sách. Với nguồn phát được hỗ trợ, tab TikTok kiểm tra dung lượng rồi chuyển dữ liệu sau khi bạn xác nhận trong SuDM. Giữ nguyên tab đến khi tải xong. Nếu gặp lỗi 403 trước đó, phát lại và quét lại để tạo lượt mới. Tải theo nhóm và chọn chất lượng vẫn dùng cách tải thông thường.

Nút tải nhanh dùng cùng nguồn với dòng **Đang trỏ** trong menu. Tiện ích hiện mô tả bài đăng khi ghép được với nguồn video. Rê chuột lên tiêu đề để đọc đầy đủ. Video tải trước chưa xác định được tên sẽ có số thứ tự và dung lượng nếu biết.

### Chọn chất lượng video và tải riêng âm thanh

1. Phát video, mở popup SuDM rồi bấm **Chất lượng** để dò từ trang. Để dò riêng một nguồn, bấm bánh răng cạnh nguồn đó. Trên nút nổi, bấm mũi tên rồi chọn **Chất lượng và âm thanh**. Chỉ khi bạn yêu cầu dò, tiện ích mới gửi địa chỉ cần kiểm tra qua kết nối đã ghép nối. Việc dò không thêm lượt tải.
2. Chọn độ phân giải, **Video tốt nhất**, **Âm thanh gốc** hoặc **Chuyển sang MP3**. Kiểm tra lựa chọn trong hộp thoại SuDM rồi bấm **Bắt đầu tải**. Mức chọn riêng được ưu tiên hơn trần độ phân giải trong Cài đặt cho lượt này. Chọn **Tệp trực tiếp** sẽ bỏ lựa chọn đó và lưu nguyên tệp nguồn.
3. Nếu video có nhiều mức, SuDM hiển thị một lựa chọn cho mỗi chiều cao hình ảnh. Thông tin FPS, bitrate, dung lượng, phát trực tiếp và tiếng phụ thuộc vào dữ liệu nguồn. Khi mức đã chọn không còn, hãy dò lại. Nếu nguồn chỉ đưa ra một liên kết tệp, có thể không dò được độ phân giải. Khi đó có thể dùng nút tải thông thường.

**Âm thanh gốc** giữ codec và dùng định dạng chứa phù hợp, ví dụ AAC lưu thành M4A và Opus lưu thành Opus. Tên tạm có thể đổi đuôi khi SuDM xác định codec. **Chuyển sang MP3** dùng FFmpeg, giữ nguyên luồng nếu đã là MP3. Khi nguồn chỉ cung cấp tệp có cả hình và tiếng, SuDM cần tải tệp đó trước khi tách tiếng. Nguồn thiếu âm thanh có thể báo lỗi nếu không xác định được từ đầu.

Popup ưu tiên trình phát đang chạy, đặt các nguồn cùng thẻ video cạnh nhau và hiển thị ảnh thu nhỏ khi trình duyệt cho phép đọc khung hình. Ảnh được tạo tại chỗ. Nguồn phát hiện qua mạng chưa xác định được trình phát sẽ hiện riêng. Khi chỉ thấy hình mà không có tiếng, thử dò từ trang để tìm luồng âm thanh riêng.

### Chọn nhiều mục và lọc lượt tải trong tiện ích

- Mở popup, chọn **Video**, **Âm thanh** hoặc **Ảnh**. **Chọn tất cả** chỉ áp dụng cho nhóm đang xem. Dấu chọn được giữ khi chuyển nhóm. **Quét lại** giữ các nguồn vẫn còn trên cùng trang. **Bỏ chọn** xóa lựa chọn ở tất cả nhóm. Kiểm tra tổng số mục trên nút **Gửi**, sau đó xác nhận trong SuDM. Mỗi lần gửi tối đa 128 mục.
- Bấm bánh răng để đặt ngưỡng MB và hai danh sách đuôi tệp, sau đó bấm **Lưu bộ lọc**. Mặc định ngưỡng bằng 0 và các danh sách trống. Ví dụ, đặt 1 MB để trình duyệt tự tải các tệp dưới 1.048.576 byte. Tệp đúng ngưỡng và tệp chưa biết dung lượng vẫn được bắt.
- **Để trình duyệt tải** bỏ qua các đuôi đã nhập ở mọi dung lượng. **Vẫn bắt dù tệp nhỏ** bỏ qua ngưỡng MB cho các đuôi đã nhập. Nếu hai mẫu cùng khớp, ưu tiên trình duyệt. Các bộ lọc này chỉ áp dụng khi tự bắt lượt tải. Bạn vẫn có thể chọn tệp trong popup, nút nổi hoặc menu chuột phải.
- Tắt **Dùng SuDM trên…** để ngừng quét, ẩn nút nổi và ngừng bắt lượt tải trên đúng tên miền hiển thị. Bật lại ở cùng vị trí. Nếu trang tạo liên kết tải trên tên miền khác và ẩn địa chỉ trang nguồn, hãy tạm tắt **Bắt lượt tải từ trình duyệt**.
- Để tải một lần bằng trình duyệt, giữ **Alt** khi nhấp vào liên kết HTTP/HTTPS trực tiếp. Tiện ích ghi nhớ liên kết này trong bộ nhớ tối đa 15 giây để bỏ qua lượt tải tương ứng. Nếu SuDM đã nhận nhưng tải lỗi, quay lại trang và thử lại với Alt. Với nút tải do trang tạo bằng mã, hãy tắt bắt lượt tải rồi thử lại.

### Dùng hộp thoại SuDM khi bấm tải

Tiện ích mở cửa sổ tải riêng. Cửa sổ quản lý vẫn giữ trạng thái trước đó, kể cả khi đang thu nhỏ hoặc chạy ở khay hệ thống. Đóng hộp thoại trước khi xác nhận sẽ bỏ yêu cầu. Đóng hộp thoại tiến độ sau khi xác nhận vẫn tiếp tục tải.

Biểu tượng tải đứng yên ở góc ngoài của ảnh, video hoặc trình phát âm thanh đang trỏ. SuDM ưu tiên phía trên bên phải, sau đó thử phía trên bên trái và các góc ngoài còn lại. Chỉ khi tất cả các góc ngoài đều thiếu chỗ, nút mới nằm trong góc trên bên phải. Với video nhúng, tiện ích có thể đặt nút trên trang chính khi truy cập được cả hai trang.

Bấm biểu tượng tải để gửi riêng mục đang trỏ. Bấm mũi tên nhỏ để xem các nguồn và tên rút gọn. Ảnh được đánh số theo vị trí từ trên xuống, trái sang phải. Nguồn video phát hiện qua mạng được đánh số theo thứ tự phát hiện. Bấm tên để gửi một mục hoặc đánh dấu nhiều ô rồi bấm **Tải … tệp đã chọn**. Ô **Chọn tất cả** ở đầu danh sách chọn hoặc bỏ chọn toàn bộ nguồn đang liệt kê, kể cả các bản khác nhau của cùng video. Bấm Esc để đóng danh sách.

Khi chọn nhiều tệp, SuDM mở **một hộp thoại** cho cả nhóm. Cuộn để xem tên và dung lượng từng tệp. Để **Tự động** để phân loại từng tệp hoặc bấm **Lưu vào** để chọn chung một thư mục. Bấm **Bắt đầu tải** một lần, sau đó xem tiến độ từng tệp trong **Tất cả lượt tải**. Nếu có tệp trùng hoặc thiếu nguồn tải, cùng hộp thoại sẽ báo số tệp đã thêm, tên và lý do bỏ qua từng tệp. Nếu một tệp lỗi trong lúc tải, SuDM vẫn tiếp tục các tệp còn lại. Chọn **Lỗi** trong cửa sổ chính để xem và thử lại từng tệp. SuDM nhận tối đa 128 tệp đang chờ xác nhận. Tính năng này cần cả ứng dụng và tiện ích hỗ trợ tải nhóm.

Trên TikTok và Douyin, bấm mũi tên cạnh nút tải để chọn nguồn. Danh sách ưu tiên video có dấu hiệu không watermark trong địa chỉ hoặc tên tệp, sau đó đến nguồn phát. Nếu các nguồn không có thông tin phân biệt, tiện ích giữ thứ tự giữa chúng. Tiện ích không phân tích hình ảnh hay xóa dấu có sẵn trong video.

Trên bảng tin Facebook, nút tải tìm liên kết video hoặc bài viết quanh trình phát. Khi không xác định được nguồn, hãy mở riêng video hoặc chọn nguồn bằng mũi tên. Với Douyin, có thể dán link ngắn vào app. Nếu nguồn cần phiên đăng nhập, hãy phát video trong trình duyệt rồi bấm nút trên video. Tiện ích ưu tiên địa chỉ đang phát. Nếu trình phát dùng địa chỉ blob, tiện ích tìm nguồn theo ID trên www.douyin.com và trong các yêu cầu phát của tab đó. Khi trang tải trước nhiều video và chưa rõ nguồn nào khớp, chọn nguồn trong danh sách hoặc mở video ở tab mới rồi phát lại. SuDM không nhận cookie của trình duyệt.

Nếu thiếu nút nổi, kiểm tra quyền truy cập trang trong trình quản lý tiện ích và bật **Hiện nút tải nổi** trong popup SuDM. Tiện ích dùng quyền scripting để gắn lại nút tải cho tab đã mở khi cập nhật và khi bật popup trên tab thiếu mã hiển thị. Ảnh dưới 48 px mỗi chiều, ảnh vẽ trên canvas và ảnh không có URL HTTP/HTTPS trực tiếp có thể không có nút.

Khi SuDM chạy và đã ghép nối, bấm nút tải trên trang web để mở hộp thoại SuDM. Xác nhận tên tệp, danh mục, nơi lưu và số luồng rồi bấm **Bắt đầu tải**. Sau khi app nhận yêu cầu, tiện ích trả lời bước chọn tên của Chrome rồi hủy và dọn mục tải trùng bị ngắt. **Hủy** trong SuDM sẽ bỏ yêu cầu. Các nút tải trên ảnh, video, menu chuột phải và popup cũng mở hộp thoại SuDM.

Các đường dẫn xuất báo cáo và tài liệu được tạo theo yêu cầu, chẳng hạn báo cáo Excel của Facebook Group Insights, được giữ trong trình duyệt để dùng phiên đăng nhập hiện tại. Nếu lần tải trước gặp lỗi, hãy bấm **Tải xuống** lại trên trang. Liên kết tệp trực tiếp như report.xlsx vẫn có thể mở trong SuDM.

Để trở lại chế độ tải thông thường, mở popup và tắt **Bắt lượt tải từ trình duyệt**. Có thể bật tắt riêng nút nổi. Những lượt tải không được app nhận, URL blob, cửa sổ riêng tư, nội dung được đánh dấu nguy hiểm và lượt tải do tiện ích khác khởi tạo được để cho trình duyệt xử lý. Tên trong danh sách phụ thuộc vào thông tin máy chủ hoặc trình duyệt cung cấp. Nếu cả hai thiếu tên, tiện ích dùng phần cuối URL.

## Giới hạn và dữ liệu

- Chỉ tải nội dung bạn có quyền sử dụng. SuDM không hỗ trợ vượt DRM, không sao chép cookie và không đăng nhập thay bạn. Nguồn cần phiên, Referer, xác minh người dùng, token mới hay quyền theo vùng có thể không tải được. Các trang và công cụ trích xuất có thể thay đổi bất kỳ lúc nào.
- Các luồng HLS/DASH và trang web do yt-dlp xử lý. Tùy nguồn, số luồng thực và khả năng tiếp tục sẽ khác nhau. Tiến độ media có thể bắt đầu lại khi chuyển từ video sang âm thanh. Tùy chọn độ phân giải là mức tối đa cho các định dạng có sẵn, không chuyển mã.
- HTTP chỉ chia phần nếu máy chủ hỗ trợ Range. Với tệp nhỏ, máy chủ bỏ qua Range hoặc nguồn không có ETag mạnh hay Last-Modified hợp lệ, SuDM tải một luồng để tránh ghép nhầm các phiên bản khác nhau của tệp. Tiếp tục tải theo phần cần ETag mạnh hoặc Last-Modified còn khớp. Nếu không đủ thông tin, SuDM tải lại từ đầu. Thư mục `.sudm-<id>` nằm trong thư mục tạm đã chọn hoặc nơi lưu dự kiến nếu để trống. Dung lượng hiển thị của tệp tạm có thể bằng kích thước tệp đích ngay từ đầu. Xem tiến độ trong app để biết số byte thực đã tải. Lần đầu tiếp tục một lượt từ bản cũ có thể cần thêm chỗ trống để chuyển các phần đã lưu.
- Extension dùng quyền đọc URL và siêu dữ liệu phản hồi HTTP/HTTPS để phát hiện media trong tab, cùng quyền downloads để nhận các lượt tải của trình duyệt. Danh sách tạm nằm trong bộ nhớ phiên trình duyệt. Khi thao tác tải hoặc khi trình duyệt bắt đầu tải và tính năng nhận lượt tải đang bật, tiện ích chuyển URL, tên tệp, dung lượng nếu biết, loại nội dung và chế độ tải cho app qua 127.0.0.1:47821. Nếu không kết nối được, kiểm tra app đang mở, cổng khả dụng và mã ghép nối còn đúng.
- Cấu hình, lịch sử (gồm thư mục gần đây, đường dẫn tệp cục bộ từ lượt tải cũ và URL có thể chứa token) và mã ghép nối nằm trong %LOCALAPPDATA%\SuDM\queue.json. Giữ riêng cả tệp này, bản sao dự phòng và các bản hỏng được lưu lại. Bản portable chưa được ký số.

## Phát triển từ mã nguồn

Cần Rust stable cho Windows x64 và công cụ linker phù hợp. Khi dùng GNU cần MinGW-w64 với windres. Chạy các lệnh PowerShell từ gốc dự án.

```powershell
. .\tools\env.ps1
# Chỉ cần tải khi bin trống hoặc muốn cập nhật bộ công cụ media
.\tools\media.ps1
cargo fmt --check
cargo test --release --locked
cargo test --release --locked tests::conversion -- --include-ignored --test-threads=1
cargo test --release --locked -- --ignored --skip packaged_update --skip direct::bench --skip https_lanes
.\bin\deno.exe run --allow-read tools/check-ui.js
.\tools\package.ps1
```

Các bài thử đánh dấu ignored cần mạng HTTPS, quyền kết nối localhost và bin đầy đủ. Bài thử popup của extension sử dụng linkedom với dữ liệu mô phỏng. Có thể dùng .\tools\package.ps1 -Offline nếu Cargo đã có đủ thư viện. Bản đóng gói nằm trong dist\SuDM và dist\SuDM-Windows-x64.zip. Khi sửa extension, chọn tải lại tiện ích rồi tải lại trang đang thử.

Để thử bản nháp riêng trong `dist\draft`, chạy `tools\package.ps1 -Draft`, sau đó `tools\test-update.ps1 -Draft` và `cargo test --release --locked packaged_update -- --ignored`. Các bài cài đặt dùng thư mục tạm riêng.

Để thử nhanh trên ổ chứa `target`, chạy `cargo test --release --locked paced_writes -- --ignored --nocapture`. Bài thử dùng 8 luồng, mô phỏng nguồn 32 MiB/s, ghi hơn 512 MiB vào tệp tạm và kiểm tra từng byte. Kết quả gồm tổng thời gian, thời gian từ lần ghi dữ liệu cuối đến khi đồng bộ xong và khoảng chờ ghi dài nhất. Đây là các mốc đo trong ứng dụng, không đo lượng ghi vật lý trên SSD.

Để đo thời gian ghi và hoàn thiện tệp 6,9 GB, chạy `cargo test --release --locked large_ranges -- --ignored --nocapture` với ít nhất 14 GB trống trên ổ chứa `target`. Bài này mô phỏng nguồn 96 MiB/s và ghi thật lên đĩa. Bài `https_lanes` tải hai lần cùng một ZIP công khai từ GitHub để đối chiếu tốc độ 8 và 16 luồng cùng SHA-256, dùng khoảng 494 MiB lưu lượng.

## Nguồn và giấy phép

- Phạm vi định dạng tham khảo [Kameleo Lite](https://github.com/00zinn/Kameleo/). SuDM dùng các thư viện Rust [image](https://crates.io/crates/image) và [pdf-writer](https://crates.io/crates/pdf-writer) cùng các công cụ nêu trên. [LibreOffice](https://www.libreoffice.org/) cài riêng.

- Tham khảo tính năng từ [AB Download Manager](https://github.com/amir1376/ab-download-manager) và [XDM](https://github.com/subhra74/xdm). Mã SuDM được viết riêng.
- Icon giao diện từ [Lucide](https://lucide.dev/), giấy phép trong extension/LUCIDE-LICENSE.txt. Logo mũi tên vàng và chữ Su được vẽ bằng tools/icons.ps1 trong mã nguồn.
- [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases), [FFmpeg](https://ffmpeg.org/) từ [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases) bản win64 LGPL, [Deno](https://github.com/denoland/deno/releases). Các tiện ích này chạy thành tiến trình riêng. Bản dựng yt-dlp.exe có thể chứa thành phần GPL. Xem phần Licensing của dự án gốc và các tệp giấy phép trong bin trước khi phân phối lại.
