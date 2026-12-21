# SigmaOS-appimage

An AppImage is an ELF runtime carrying an `AI` + type magic at offset 8 and an embedded SquashFS filesystem (`hsqs` magic). See [`appimage::inspect`] for details.

## Overview

`SigmaOS-appimage` — An AppImage is an ELF runtime carrying an `AI` + type magic at offset 8 and an embedded SquashFS filesystem (`hsqs` magic). See [`appimage::inspect`] for details. It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
