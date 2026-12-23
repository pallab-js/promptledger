# Release

## Checklist

- Run `cargo check`, `cargo clippy`, `cargo test` in `src-tauri/`.
- Run `npm run typecheck` and `npm run build`.
- Bump version in `package.json` and `src-tauri/Cargo.toml`.
- Tag `vX.Y.Z` and push; release workflow builds macOS Apple Silicon dmg.
- Verify dmg installs and app launches.

## Known limitations

- macOS Apple Silicon only; Intel builds not produced.
- No auto-update; manual install required.
- Signed/notarized distribution not configured; Gatekeeper may warn.

## Cargo profile settings

- `profile.dev`: `opt-level = 1` for faster debug builds.
- `profile.release`: `opt-level = 3` for maximum optimization.
