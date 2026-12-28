SuDM hiển thị thời gian tải và giờ hoàn tất từng tệp, đồng thời giảm số lần đồng bộ ổ đĩa khi tải HTTP nhiều phần.

## Điểm mới

- Bảng tải hiển thị thời lượng tải và ngày giờ lưu xong tệp. Thời lượng bỏ qua lúc xếp hàng, tạm dừng và chờ xử lý tên trùng.
- Giữ cách chia luồng cố định của 0.2.9. Mỗi luồng ghi trực tiếp vào đúng vị trí trong cùng một tệp tạm.
- Khi có tiến độ mới, SuDM đồng bộ sau khoảng 10 giây, hoặc sau ít nhất 5 giây nếu đã ghi thêm 160 MiB.
- SuDM vẫn đồng bộ khi tạm dừng, gặp lỗi hoặc hoàn tất. Nếu ứng dụng bị đóng đột ngột, phần cần tải lại có thể lớn hơn bản trước.

## Cập nhật

Để giảm thời gian hoàn thiện, hãy để trống thư mục tạm hoặc chọn thư mục cùng ổ với nơi lưu. Sau khi cập nhật, tải lại tiện ích trong trình duyệt và làm mới các tab đang mở.
