## Download

| Machine | File |
|---|---|
| Mac with Apple silicon (macOS 14 or later) | [`project-vault-macos-arm64.zip`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-macos-arm64.zip) |
| Mac with Intel (macOS 14 or later), without suggestions by meaning | [`project-vault-macos-x86_64.zip`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-macos-x86_64.zip) |
| Linux, 64-bit Intel/AMD (glibc 2.39 or later) | [`project-vault-linux-x86_64.AppImage`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-linux-x86_64.AppImage), or [`project-vault-linux-x86_64`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-linux-x86_64) that uses your system's libraries |
| Linux, 64-bit ARM (glibc 2.39 or later) | [`project-vault-linux-aarch64.AppImage`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-linux-aarch64.AppImage), or [`project-vault-linux-aarch64`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-linux-aarch64) that uses your system's libraries |
| Windows 10 and 11, 64-bit Intel/AMD | [`project-vault-windows-x86_64.exe`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/project-vault-windows-x86_64.exe) |

[`SHA256SUMS`](https://github.com/dfuchss/project-vault/releases/download/{{tag}}/SHA256SUMS) holds the checksums of all files. Project Vault looks for later releases only when you ask it to: open **About Project Vault** (the info button at the top right) and click **Check now**.

The files are large because they contain the language model that suggests categories by the meaning of a booking, on your device. The build for Intel Macs has no such model; rules and the suggestions learned from your own bookings work there, too.

## Install

No file needs an installer. Once Project Vault runs, **About Project Vault** can add it to the Start menu (Windows) or the
app menu (Linux).

### macOS

> **These builds are only ad-hoc signed**, not signed with an Apple certificate or notarized, so macOS blocks the
> first start of Project Vault. You only need to do this once.

1. Unzip the file and move **Project Vault.app** into your **Applications** folder (it updates itself only from there or from `~/Applications`).
2. Start Project Vault. macOS blocks it. Click **Done**.
3. Open **System Settings** > **Privacy & Security**, scroll to **Security**, click **Open Anyway** next to the note about Project Vault and confirm with your login password.

If macOS says Project Vault is "damaged and can't be opened", clear the quarantine flag once: `xattr -cr "/Applications/Project Vault.app"`.
Checksums: `shasum -a 256 -c SHA256SUMS --ignore-missing`.

### Linux

Both forms need glibc 2.39 or later, for example Ubuntu 24.04, Debian 13 or Fedora 40 (`ldd --version` shows yours).

The AppImage brings its own WebKitGTK. Make it executable and start it:

```bash
chmod +x project-vault-linux-x86_64.AppImage
./project-vault-linux-x86_64.AppImage
```

AppImages need FUSE 2 (`libfuse2` on Debian/Ubuntu, `fuse` on Fedora); without it, start Project Vault with
`--appimage-extract-and-run`. Checksums: `sha256sum -c SHA256SUMS --ignore-missing`.

The plain binary (`project-vault-linux-x86_64` or `project-vault-linux-aarch64`) is smaller but needs WebKitGTK 4.1 and
GTK 3 from your distribution (Debian/Ubuntu: `libwebkit2gtk-4.1-0`, `libgtk-3-0`):

```bash
install -Dm755 project-vault-linux-x86_64 ~/.local/bin/project-vault
project-vault
```

### Windows

Project Vault is a single program file without an installer: move it to a folder of your own and start it from there.
It needs two things from Microsoft:

- the **WebView2 Runtime**, which Windows 11 and current Windows 10 include, and
- the **Visual C++ Redistributable** (2015–2022, x64), which many programs install already. If Windows reports a missing
  `MSVCP140.dll` or `VCRUNTIME140_1.dll`, install it from <https://aka.ms/vs/17/release/vc_redist.x64.exe>.

> **This build is not signed**, so Windows SmartScreen warns on the first start of a downloaded copy
> ("Windows protected your PC"). Click **More info**, then **Run anyway**.

Checksums: `sha256sum -c SHA256SUMS --ignore-missing` in Git Bash, or compare with
`Get-FileHash project-vault-windows-x86_64.exe` in PowerShell.
