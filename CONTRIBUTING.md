# Contributing

See [Build and package on Windows](guide/BUILD.md) for prerequisites and validation commands. Include the media mode, source type, tool versions and Windows version when reporting a bug. Remove local paths, account details and private links from logs or screenshots. Use a small public test link for download issues if one is available.

Keep download behavior in the worker and tool modules. UI code should use worker progress snapshots. Changes to URL handling or the playlist ID convention need a regression test and an update to the guide. See the [handoff](guide/HANDOFF.md) for the current verification matrix.

Changes to output naming should cover playlist refresh with the Local AppData `registry.log` index, legacy `.yt-rust-archive` migration, and legacy ID-suffixed files. Changes to the updater should cover installed and portable copies. Update the user guide and build instructions alongside behavior changes.

For playlist changes, test deleted files, growing playlists, duplicate titles, existing folders, interrupted runs and cleanup. The native integration test uses generated media to check refresh and filename collisions.
