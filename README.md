# keepraw-pdf-unlocker

Rust + QPDF 的 Windows PDF 解除限制工具：去掉打印、复制、编辑等所有者密码限制。有打开密码的文件需要提供正确密码，本工具不破解密码。

## 使用

- `keepraw-pdf-unlocker-gui.exe`：拖入或选择 PDF，点击"解锁"。输出为同目录下的 `原文件名.unlocked.pdf`，可改为指定文件夹。
- `keepraw-pdf-unlocker.exe <文件...> [-p 密码] [-d 输出目录] [-o 输出文件] [-f]`：命令行版本。

## 构建

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/cargo-msvc.ps1 test --locked
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/cargo-msvc.ps1 build --release --locked --bins
```

界面使用 egui（eframe + wgpu），PDF 处理使用静态链接的 QPDF。
