# Driver and HidHide setup

omnipad needs two things on Windows:

- **libvirtualgamepad** ([github](https://github.com/nonary/libvirtualgamepad), MIT): a
  user-mode (UMDF2) driver on Windows' Virtual HID Framework. It creates the virtual pads games
  see. `crates/vpad` talks to it over protocol 2.
- **HidHide** ([github](https://github.com/nefarius/HidHide)): hides the physical pads from games
  so they don't see each one twice, and lets omnipad through.

## One click, in the app

When either is missing, or HidHide isn't set up for this omnipad, the app shows a setup card with
one **Install** button. Windows asks for permission once. omnipad relaunches itself elevated
(`omnipad.exe --setup <log> [--driver] [--hidhide] [--configure]`). That process pipes
`crates/setup/src/setup.ps1` (embedded in the executable) into PowerShell on stdin, so there is
no script file on disk for another process to swap. The output goes to
`%ProgramData%\omnipad\logs\setup-*.log`. The app reads the log back and shows each step. If
something needs a restart, the card offers **Restart now** and **Later**. If a step fails, it
shows the reason, **Try again** and **Open log**.

## What the script does

`-Driver`
1. Downloads the pinned release `v0.1.0-beta.11` into `%ProgramData%\omnipad\driver` and checks
   it against the SHA-256 pinned in the script.
2. Creates a fresh self-signed code-signing certificate `CN=omnipad dev driver`. Trusts it in
   `LocalMachine\Root` and `LocalMachine\TrustedPublisher`, signs the driver's catalog and its
   setup tool with `Set-AuthenticodeSignature`, then deletes the private key. Nothing else can
   be signed with it afterwards.
3. Runs `VibeshineVhfGamepadDeviceSetup.exe install --inf ...`, then `status`. Exit code 3010
   or a missing device interface means the driver loads after a restart.

Windows loads a UMDF driver whose catalog chains to a locally trusted root. Test-signing mode
isn't needed, Secure Boot stays on and Memory Integrity is unaffected. Only the gamepad driver
gets installed, not the release's kernel-mode mouse mapper.

`-HidHide`: installs the pinned HidHide v1.5.230 after checking its hash and that Nefarius
signed it. It skips this when HidHide is already installed, because HidHide's setup uninstalls
an existing copy.

`-Configure`: adds omnipad's executable to HidHide's allow-list, hides every gaming device
present now except virtual ones (their device tree starts at `ROOT\`), and turns cloaking on.
It then writes the executable's path to `%ProgramData%\omnipad\hidhide-apps.txt`. HidHide's own
settings need admin rights to read, so the app checks this file instead to tell "set up for this
omnipad" from "installed".

The script runs its downloads as an administrator, so it first makes `%ProgramData%\omnipad`
writable by administrators only. If someone else created the folder, or it's a link, the script
deletes it and creates it again.

## By hand

From an elevated PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File crates\setup\src\setup.ps1 -Driver -HidHide -Configure -AppPath C:\path\to\omnipad.exe
powershell -ExecutionPolicy Bypass -File crates\setup\src\setup.ps1 -Configure -AppPath ... -DryRun
omnipad.exe --setup C:\ProgramData\omnipad\logs\try.log --configure --dry-run
```

`-DryRun` (`--dry-run`) downloads, verifies and extracts, then logs each system change instead
of making it.

## Check

```powershell
cargo run -p omnipad-vpad --example probe                        # DriverInfo or the error
cargo run -p omnipad-vpad --example probe -- --create dualsense  # 10 s live pad (joy.cpl shows it)
```

## Uninstall the driver

```powershell
powershell -ExecutionPolicy Bypass -File crates\setup\src\setup.ps1 -Uninstall
```

This removes the root device. It deletes only the driver-store packages that
`CN=omnipad dev driver` signed, so another app's copy of the same driver (Apollo, Vibepollo)
stays. Then it removes the certificate from Root, TrustedPublisher and My. HidHide is left
installed; remove it from Windows' installed apps.
