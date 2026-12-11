<div align="center">

<h1>omnipad</h1>

<b>Any controller in, any virtual controller out.</b>

A Windows controller mapper in Rust. Plug in a DualSense, an Xbox pad, a Switch Pro or a Steam Controller, and games see the controller they expect, with your profile applied.

<br />

[![Stars](https://img.shields.io/github/stars/marioparaschiv/omnipad?style=for-the-badge&labelColor=0c0c0c&color=7c5cff)](https://github.com/marioparaschiv/omnipad/stargazers)
[![Platform](https://img.shields.io/badge/platform-windows-7c5cff?style=for-the-badge&labelColor=0c0c0c)](#installation)
[![Rust](https://img.shields.io/badge/rust-2024-7c5cff?style=for-the-badge&labelColor=0c0c0c)](./Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT-7c5cff?style=for-the-badge&labelColor=0c0c0c)](./LICENSE)

**[Architecture](#architecture)** · [Driver setup](docs/driver.md) · [Design](docs/DESIGN.md)

</div>

<!-- TODO: add a hero screenshot of the live view here (drop assets into ./assets and reference them). -->

## Contents

- **For Users:** [What Is omnipad?](#what-is-omnipad) · [Features](#features) · [Supported Controllers](#supported-controllers) · [Installation](#installation)
- **For Developers:** [Building omnipad](#building-omnipad) · [Architecture](#architecture) · [Crates](#crates)
- **Project:** [Status](#status) · [Contributing](#contributing) · [Acknowledgements](#acknowledgements) · [License](#license)

## For Users

### What Is omnipad?

omnipad sits between your physical controllers and your games. It reads each pad through SDL3, runs its input through a profile (dead zones, curves, remaps, gyro), and feeds the result to a virtual controller that games see instead of the real one.

Feedback goes the other way. When a game rumbles the virtual pad, sets a lightbar colour or programs adaptive triggers, omnipad forwards that to the physical pad you are holding.

The aim is to be the last controller app you install: one app for every pad, with no per-brand tools running side by side.

### Features

| Feature            | Description                                                                                     |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| Virtual pads       | Present any physical pad as an Xbox Series, Xbox One, DualShock 4, DualSense, Switch Pro or Steam pad. |
| Profiles           | Per-pad TOML profiles: stick dead zones, outer zones and curves, trigger ranges, button remaps.  |
| Gyro aiming        | Mix the gyro into either stick, with sensitivity, inversion and an optional hold-to-aim button. |
| Trigger effects    | Program DualSense adaptive triggers per profile.                                                |
| Feedback forwarding | Game rumble, lightbar and trigger effects reach the physical pad.                              |
| Live view          | A to-scale drawing of the controller in your hand, with every button, stick and trigger live.    |
| No double input    | HidHide hides the real pads from games, so each game sees exactly one controller.               |
| One-click setup    | Installs the virtual pad driver and HidHide from inside the app, with a single UAC prompt.      |

### Supported Controllers

| Family        | Models                                                   |
| ------------- | -------------------------------------------------------- |
| PlayStation   | DualSense, DualSense Edge, DualShock 4                   |
| Xbox          | Xbox 360, Xbox One and Series                            |
| Nintendo      | Switch Pro, Joy-Con (left, right, or as a pair)          |
| Valve         | Steam Controller (2015), Steam Controller (2026)         |

Anything else SDL3 recognises as a gamepad also works, drawn with a generic silhouette.

### Installation

There is no release build yet. To run omnipad today, [build it from source](#building-omnipad) on Windows.

On first launch, omnipad shows a setup card when something is missing. Its **Install** button:

1. Installs [libvirtualgamepad](https://github.com/nonary/libvirtualgamepad), the user-mode driver that creates the virtual pads. Secure Boot and Memory Integrity stay on.
2. Installs [HidHide](https://github.com/nefarius/HidHide) and hides your physical pads from games.
3. Adds omnipad to HidHide's allow-list, so omnipad itself still sees them.

[docs/driver.md](docs/driver.md) explains every step, how the driver gets signed, and how to run the setup script by hand.

## For Developers

### Building omnipad

Requirements: a Rust toolchain with edition 2024 support (see `rust-version` in [`Cargo.toml`](Cargo.toml)) and a C toolchain, since SDL3 is built from source and linked statically.

1. Clone the repository:

    ```bash
    git clone https://github.com/marioparaschiv/omnipad
    cd omnipad
    ```

2. Run the app:

    ```bash
    cargo run -p omnipad
    ```

3. Run the tests:

    ```bash
    cargo test --workspace
    ```

Everything compiles on Linux and macOS too. There, `crates/input` and `crates/vpad` return `Unsupported`, so the UI and the pure crates can be developed and tested without Windows.

Useful examples:

| Command                                       | What it does                                                    |
| --------------------------------------------- | --------------------------------------------------------------- |
| `cargo run -p omnipad-ui --example gallery`   | The design system review sheet: tokens, controls, instruments.  |
| `cargo run -p omnipad-input --example probe`  | Lists physical pads and prints their state; `--selftest` cycles rumble, LEDs and triggers. |
| `cargo run -p omnipad-vpad --example probe`   | Prints what the virtual pad driver offers; `--create <kind>` runs a test pad. |

### Architecture

<a href="https://excalidraw.com/#json=pJLvgviEr_ob16LzsEx2G,X8EFavf7t1wpALaFJs4qNg">
    <picture>
        <source media="(prefers-color-scheme: dark)" srcset="./assets/architecture-dark.svg" />
        <img src="./assets/architecture-light.svg" alt="omnipad's architecture: physical pads flow through SDL3 input, the profile mapper and the virtual pad driver to games, while feedback flows back and the UI thread talks to the service thread through a channel and a snapshot slot" />
    </picture>
</a>

1. **Input.** `crates/input` reads every physical pad through SDL3's HIDAPI drivers and turns it into a raw `PadState`. It skips our own virtual pads, so output never loops back in as input.
2. **Mapping.** `crates/core`'s `Mapper` applies the pad's profile: dead zones, curves, remaps and gyro.
3. **Output.** `crates/vpad` submits the mapped state to the libvirtualgamepad driver, which presents it to games as a real controller.
4. **Feedback.** The service polls the driver for rumble, lightbar and trigger effects from the game, merges them with the profile, and applies the result to the physical pad, only when something changed.
5. **UI.** The Rune app sends `Command`s over a bounded channel and reads a `Snapshot` the service publishes at up to 60 Hz.

Two threads do all the work. The service thread alone owns SDL and the driver handle, so neither needs a lock. The UI only ever `try_send`s, every wait is bounded, and a panic in the service shows up in the UI as an error instead of a frozen window. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) lists the full set of no-deadlock rules.

Click the diagram to open it on [Excalidraw](https://excalidraw.com/#json=pJLvgviEr_ob16LzsEx2G,X8EFavf7t1wpALaFJs4qNg), where you can zoom and pan. The source is [`assets/architecture.excalidraw`](assets/architecture.excalidraw).

#### Crates

| Crate                              | What it is                                                                                  |
| ---------------------------------- | ------------------------------------------------------------------------------------------- |
| [`app`](app)                       | The omnipad desktop app: controller list, live view, profiles, setup card and tray.         |
| [`crates/model`](crates/model)     | Shared plain data: `PadState`, `PadOutput`, `Profile`, `Snapshot`, `Command`.               |
| [`crates/core`](crates/core)       | Profile evaluation (`Mapper`), feedback routing and the TOML profile store.                 |
| [`crates/input`](crates/input)     | Physical pads through SDL3, with the virtual-pad filter.                                    |
| [`crates/vpad`](crates/vpad)       | Virtual pads through libvirtualgamepad's UMDF2/VHF driver, protocol 2.                      |
| [`crates/service`](crates/service) | The service thread's loop, wiring input to core to vpad and feedback back.                  |
| [`crates/setup`](crates/setup)     | The elevated one-click setup for the driver and HidHide, and HidHide's status.              |
| [`crates/ui`](crates/ui)           | The design system on Rune: tokens, typography, controls, controller skins and instruments.  |

## Project

### Status

omnipad is early and Windows only. Known gaps:

- No release build or installer yet.
- A pad's chosen profile isn't remembered between sessions.
- Steam Controller trackpads other than the right one on the 2015 model don't show a touch point in the live view.

### Contributing

Contributions are welcome. Before opening a PR:

1. Run `cargo test --workspace` and make sure it passes.
2. Keep platform code inside `crates/input`, `crates/vpad` and `crates/setup`, so everything else stays testable off Windows.
3. Keep the PR focused and up to date with `main`.

### Acknowledgements

omnipad builds on:

- [SDL3](https://github.com/libsdl-org/SDL) for reading nearly every controller on the market.
- [libvirtualgamepad](https://github.com/nonary/libvirtualgamepad) for the user-mode virtual pad driver.
- [HidHide](https://github.com/nefarius/HidHide) by Nefarius for hiding physical pads from games.
- [Rune](https://github.com/anomalyco/rune) for the UI.

### License

omnipad is licensed under the [MIT License](./LICENSE).
