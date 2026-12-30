# Changelog

All notable changes to Project Vault are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org/) (`X.Y.Z`); a release is tagged `vX.Y.Z`.

## [Unreleased]

## [0.7.0] - 2026-12-30

### Added

- About Project Vault can install the app when you ask it to: it adds Project Vault to the Start menu (Windows) or the app menu (Linux)

### Changed

- Linux: the window's app id (Wayland) and class (X11) are now `org.fuchss.projectvault`, so the desktop matches the window to the menu entry; adjust window rules or own desktop entries that name `project-vault`
- The forecast starts where your data ends, weighs recent months more, shows an 80 % range and what each month is made of

### Fixed

- The forecast no longer drops the salary after a month in which it came with a bonus on top
- The forecast expects payments that are due but not booked yet, counts irregular income and refunds, and averages full months only; hidden and own series count exactly once

## [0.6.0] - 2026-12-28

### Added

- About Project Vault shows the version and the third-party notices, and installs updates. The app never looks for them by itself, only when you click **Check now**
- Statements can be dropped on the window to import them into the open account
- The review inbox can be filed with the keyboard alone: arrow keys to move, Enter for the category, A to accept and X to dismiss a suggestion, Space to select several
- Builds for Macs with an Intel processor (without suggestions by meaning) and for Linux on 64-bit ARM

### Changed

- The app is rewritten in Rust with Tauri. It opens your existing vaults and takes over your settings
- macOS: the app comes as a zip file instead of a disk image, and has a new bundle identifier, so macOS treats it as a new app. Move it into **Applications** and delete the old Project Vault there by hand; your vaults and settings carry over
- Windows: the app is a single program file instead of a zipped folder. Delete the old folder by hand
- Linux: the AppImage needs glibc 2.39 or later, and there is a plain binary besides it
- The charts of the overview are reworked: months can be read and chosen with the mouse or the keyboard, and the cash flow and the forecast can be shown as a table

### Fixed

- Identical transactions within one statement, such as two equal payments at the same shop on one day, are all imported; so far only the first was kept. Importing an old statement again adds the missing ones
- Files chosen together are also compared with each other, so a CSV export and a PDF of the same period no longer count twice

[Unreleased]: https://github.com/dfuchss/project-vault/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/dfuchss/project-vault/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/dfuchss/project-vault/compare/v0.5.0...v0.6.0
