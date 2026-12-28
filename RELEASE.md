SuDM ghi các phần HTTP trực tiếp vào cùng một tệp tạm và tự điều chỉnh số luồng khi tải tệp lớn.

## Điểm mới

- Mỗi phần được ghi ngay vào đúng vị trí. Khi thư mục tạm cùng ổ với nơi lưu, SuDM chỉ cần đồng bộ dữ liệu và đổi tên tệp sau khi tải đủ.
- Khi còn ít nhất 256 MiB, SuDM bắt đầu với tối đa 8 luồng. Nếu bạn đặt giới hạn cao hơn, ứng dụng thử tăng dần và quay lại mức trước khi tốc độ tăng dưới 8%.
- SuDM lưu tiến độ từng phần để tiếp tục sau khi bị ngắt. Các lượt tải dở từ bản trước có thể tiếp tục nếu máy chủ xác nhận tệp vẫn khớp.

## Cập nhật

Để giảm thời gian hoàn thiện, hãy để trống thư mục tạm hoặc chọn thư mục cùng ổ với nơi lưu. Sau khi cập nhật, tải lại tiện ích trong trình duyệt và làm mới các tab đang mở.
