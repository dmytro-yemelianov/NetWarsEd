# Frozen classic reconstruction

`source.tar.gz` contains the tracked and non-ignored untracked source files as
they stood before the modern version was started. `manifest.json` records the
base Git commit, a SHA-256 for every file, and the archive SHA-256. Verify the
archive before use. The snapshot does not contain `.git`, ignored build output,
or the user's locally supplied original DOS executable and assets.

This directory is a local source snapshot, not a Git tag or commit. It becomes
portable with the repository once the user chooses to commit it.
