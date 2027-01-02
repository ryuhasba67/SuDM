SuDM 0.3.7 hỗ trợ tiếng Việt và tiếng Anh, thao tác nhóm, kiểm tra SHA-256 và khôi phục hàng đợi.

## Điểm mới

- Đổi ngôn ngữ bằng nút **VI / EN** cạnh ô tìm kiếm. Mở tiện ích đã ghép nối để đồng bộ ngôn ngữ với SuDM.

- Chọn nhiều lượt theo bộ lọc để tạm dừng, tiếp tục, đổi ưu tiên hoặc gỡ. Gỡ nhóm giữ nguyên tệp đã tải xong.
- Mở chi tiết tệp hoàn tất để tính và đối chiếu SHA-256. Xem dung lượng còn trống khi chọn thư mục lưu.
- SuDM sao lưu hàng đợi sau khi lưu. Khi khôi phục, hãy kiểm tra các lượt tạm dừng và ghép nối lại tiện ích.
- Dòng tải hiện thời gian chờ thử lại và nút thay liên kết khi máy chủ báo lỗi truy cập. Cửa sổ hẹp ưu tiên tên tệp. Các nút có viền khi dùng bàn phím.

## Sửa lỗi

- Không ghép các phần HTTP khi thiếu thông tin xác minh. Từ chối phản hồi sai phạm vi. Tiện ích xử lý đúng tệp một byte.
- Giữ trạng thái hàng đợi, thứ tự lịch sử và mã ghép nối khi lưu thất bại. Sửa tên tệp dài, tên dành riêng của Windows và đường dẫn dài khi lưu tệp trùng tên.

## Dùng bản portable trên Windows x64

Thoát hẳn SuDM, giải nén toàn bộ **SuDM-Windows-x64.zip** vào thư mục riêng rồi mở **SuDM.exe**. Giữ **bin** và **extension** bên cạnh EXE. Nạp tiện ích 0.3.7 từ thư mục **extension** đi kèm và làm mới các tab đang mở. Các bản portable dùng chung dữ liệu của tài khoản Windows.

## English

SuDM 0.3.7 adds English and Vietnamese, batch actions, SHA-256 verification and queue recovery.

- Select **EN** beside Search. SuDM remembers your selection. Open the paired browser extension to sync the language.
- Select multiple downloads to pause, resume, change priority or remove them. Completed files stay on disk.
- Verify a finished file against its publisher's SHA-256. Check free space when choosing a folder.
- SuDM backs up the queue, shows retry countdowns and resumes eligible downloads when Windows reports a connection. Pair the extension again after restoring a damaged queue.
- This version also improves range checks, handling of long paths and recovery after failed saves.
