# Release steps

In this order (`X.Y.Z` the new version). A release is done only after step 11.

1. Version: `crates/ui/Cargo.toml`, `crates/daemon/Cargo.toml` (then `cargo check`, for
   `Cargo.lock`), `pkgver` in `packaging/arch/PKGBUILD` and `packaging/aur-bin/PKGBUILD`, a new `<release>` at the top of
   `packaging/org.shrippen.klang.metainfo.xml`, `sha256sums=('SKIP')` in both, `pkgrel=1`, the
   install commands in `README.md`, the download link and the footer in `docs/index.html`. Check:
   `scripts/check-version.sh X.Y.Z`.
2. `CHANGELOG.md`: a section `## [X.Y.Z] — YYYY-MM-DD` at the top with `### English` and
   `### Deutsch`, each a lead, then `#### New`, `Improved`, `Fixed`, `Note` (`Neu`,
   `Verbessert`, `Behoben`, `Hinweis`). What changes for the person, not which code moved.
   Check: `scripts/release-notes.sh --check`.
3. Landing page `docs/index.html`: the same text at the top of `#changes`, screenshots from the
   demo library of this version.
4. Build the package once, as the workflow does: `scripts/arch-package.sh <folder>`, there
   `makepkg`, install it, `scripts/check-package.sh`, and play a song.
5. PR on Gitea, review, the owner's yes in words, merge.
6. Tag the merge commit, push the tag to Gitea only:
   `git tag vX.Y.Z <commit> && git push origin vX.Y.Z`.
7. Gitea release, notes only, never files: `scripts/release-notes.sh X.Y.Z > notes.md`, then
   `gt release create vX.Y.Z --repo shrippen/klang --title "klang X.Y.Z" --notes-file notes.md --no-input`.
8. GitHub: the tag runs `.github/workflows/release.yml`. Check the run
   (`gh run list -R shrippen/klang --workflow release.yml`) and the package
   (`gh release view vX.Y.Z -R shrippen/klang`).
9. PKGBUILDs, as a PR: into `sha256sums` of `packaging/arch` the sum of the tag's archive
   (`curl -fsSL https://github.com/shrippen/klang/archive/refs/tags/vX.Y.Z.tar.gz |
   sha256sum`), of `packaging/aur-bin` that of the package in the release's `SHA256SUMS`.
10. AUR, both `klang` (from `packaging/arch`) and `klang-bin` (from `packaging/aur-bin`): clone
    `ssh://aur@aur.archlinux.org/<name>.git`, copy `PKGBUILD` and `LICENSE` there,
    `makepkg --printsrcinfo > .SRCINFO`, commit the three as
    `shrippen` with the address of the PKGBUILD's maintainer, push to `master`.
11. Done when https://shrippen.github.io/klang/ shows X.Y.Z, the package installs from the
    GitHub release, and `klang` and `klang-bin` install from the AUR as X.Y.Z.

`scripts/release-notes.sh` is a copy of Kante's `tools/release-notes.sh`: change it only there,
then `../Kante/tools/sync-release-notes.sh "$PWD"`.
