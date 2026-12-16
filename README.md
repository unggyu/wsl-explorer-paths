# WSL Explorer Paths

Open a Linux path directly from Windows File Explorer. Press `Ctrl+L`, paste a path such as `/home/alex/photo.png`, and press Enter. Explorer opens folders itself and uses the usual Windows app for files.

## Install

1. On Windows 11 (x64) with an initialized WSL distribution, download `wsl-explorer-paths-windows-x64.zip` from [Releases](https://github.com/unggyu/wsl-explorer-paths/releases/latest).
2. Extract the ZIP and run `Install.cmd`. Setup runs for your Windows account and needs no administrator access.
3. Try a WSL path in the Explorer address bar. The helper starts now and at every Windows sign-in.

The ZIP contains an unsigned build. To verify the download, compare `Get-FileHash .\wsl-explorer-paths-windows-x64.zip` in PowerShell against the SHA-256 file on the release page.

### Choose a WSL distribution

The helper uses the WSL default distribution when it starts. To pin a different distribution, run the installer again from PowerShell with a name listed by `wsl.exe --list --quiet`.

```powershell
.\Install.cmd -Distribution 'Ubuntu-24.04'
```

Run `Install.cmd` without arguments to return to the default distribution. Use the latest ZIP and run its installer to update. Run `Uninstall.cmd` to stop the helper and remove its executable and startup shortcut.

## How it works

A Windows keyboard hook checks for Enter in File Explorer. The helper identifies the focused address bar and rewrites Linux absolute paths to `\\wsl.localhost\<distribution>\...` before Explorer handles Enter. With the standard WSL automount layout, paths under `/mnt/c`, `/mnt/d`, and other drive letters open as Windows drive paths.

The helper reads the address field only while it has focus and Enter is pressed. It does not read the clipboard, store typed paths, or send telemetry. Explorer's search box and ordinary Windows paths are left to Explorer. Relative Linux paths, shell expansion such as `~`, and Linux filenames containing Windows-incompatible characters are outside the conversion.

## Build from source

Install stable Rust and the MSVC C++ build tools with a Windows SDK. Run from the repository root in PowerShell.

```powershell
cargo test --locked
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --locked --release --target x86_64-pc-windows-msvc
Copy-Item .\target\x86_64-pc-windows-msvc\release\wsl-explorer-paths.exe .\installer\
.\installer\Install.cmd
```

The runtime uses native Windows APIs via [windows-rs](https://github.com/microsoft/windows-rs). Rust and the build tools are only needed to compile the source.

## 한국어

압축을 풀고 `Install.cmd`를 실행하세요. Windows 파일 탐색기에서 `Ctrl+L`을 누른 뒤 `/home/alex/photo.png` 같은 WSL 경로를 붙여넣고 Enter를 누르면 됩니다. 기본 WSL 배포판을 사용하며 Windows 로그인 시 자동 실행됩니다. 제거하려면 `Uninstall.cmd`를 실행하세요.
