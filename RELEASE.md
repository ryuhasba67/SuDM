SuDM khôi phục cách chia luồng tải HTTP của bản 0.2.10 và giữ cách ghi trực tiếp từng phần trong lúc tải.

## Điểm mới

- Bấm mũi tên cạnh nút tải trên TikTok hoặc Douyin để xem các nguồn có dấu hiệu không watermark ở đầu danh sách. Tiện ích dựa vào địa chỉ và tên tệp khi có thông tin phân biệt.
- SuDM dùng ngay số luồng đã chọn khi còn đủ phần để tải. Ứng dụng không tự thay đổi giới hạn theo tốc độ mạng.
- Luồng nào tải xong sẽ nhận phần tiếp theo ngay cả khi SuDM đang lưu tiến độ.
- Mỗi phần vẫn được ghi vào đúng vị trí trong cùng một tệp tạm. Khi thư mục tạm cùng ổ với nơi lưu, SuDM chỉ cần đồng bộ dữ liệu và đổi tên tệp sau khi tải đủ.
- SuDM lưu tiến độ từng phần để tiếp tục sau khi bị ngắt. Các lượt tải dở từ bản trước có thể tiếp tục nếu máy chủ xác nhận tệp vẫn khớp.

## Cập nhật

Để giảm thời gian hoàn thiện, hãy để trống thư mục tạm hoặc chọn thư mục cùng ổ với nơi lưu. Sau khi cập nhật, tải lại tiện ích trong trình duyệt và làm mới các tab đang mở.
