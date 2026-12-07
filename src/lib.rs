// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-appimage — AppImage type-1/type-2 inspection and squashfs extraction.
//!
//! An AppImage is an ELF runtime carrying an `AI` + type magic at offset 8
//! and an embedded SquashFS filesystem (`hsqs` magic). See
//! [`appimage::inspect`] for details.
//!
//! Principles: single responsibility, fail-fast, defensive programming,
//! component isolation, stable API, deterministic tests.
#![forbid(unsafe_code)]

pub mod appimage;
pub mod config;
pub mod error;
pub mod service;
