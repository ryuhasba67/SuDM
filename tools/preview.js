const screens = [
  ["standalone", "Hộp thoại riêng"],
  ["modes", "Chế độ tải"],
  ["updates", "Cập nhật"],
  ["advanced", "Chạy nền"],
  ["jobs", "Danh sách tải"],
  ["add", "Thêm liên kết"],
  ["actual", "Đang tải HTTPS"],
  ["realfinish", "Đã tải HTTPS"],
  ["expanded", "Chi tiết 8 luồng"],
  ["collapsed", "Thu gọn"],
  ["done", "Hoàn tất"],
  ["settings", "Thư mục"],
  ["edit", "Sửa danh mục"],
];
for (const [name] of screens) {
  Deno.statSync("dist/screenshots/" + name + ".png");
}
const page = `<!doctype html>
<html lang="vi">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>SuDM · 0.2.10</title>
<style>
body{margin:3vh auto;padding:0 2vw;max-width:1160px;color:#eee;background:#090909;font:16px "Segoe UI",sans-serif}
h1{font-size:22px} b{color:#e6b97a} p{color:#bcbcbc}
nav{display:flex;gap:8px;flex-wrap:wrap;margin-block:18px}
a{background:#202020;color:inherit;text-decoration:none;padding:9px 16px;border-radius:10px}
a:hover,a[aria-current=true]{background:#e6b97a;color:#121212}
img{border-radius:12px;outline:1px solid #353535;max-width:100%;width:auto;height:auto}
</style>
<h1><b>SuDM</b> · Su Download Manager 0.2.10</h1>
<p>Ảnh chụp cửa sổ SuDM với dữ liệu mẫu và một lượt tải HTTPS thật trong thư mục thử nghiệm. Mở SuDM.exe để tải tệp.</p>
<nav>${
  screens.map(([key, label]) => `<a href="#${key}">${label}</a>`).join("")
}</nav>
<img src="screenshots/jobs.png" alt="Danh sách tải" width="1160" height="740">
<script>
function update(){
 const tabs = [...document.querySelectorAll("nav a")];
 const tab = tabs.find(a=>a.hash===location.hash)||tabs[0];
 for(const a of tabs) a.setAttribute("aria-current",String(a===tab));
 const view=document.querySelector("img");
 view.src="screenshots/"+tab.hash.slice(1)+".png";
 view.alt=tab.textContent;
}
onhashchange=update;
update();
</script>
</html>`;
Deno.writeTextFileSync("dist/SuDM-Preview.html", page);
