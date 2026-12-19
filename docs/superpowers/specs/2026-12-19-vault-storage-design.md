# History storage: store each file once

## Why

The history folder grows without end. Every version is a full zip of every save
file, ten versions are kept per save, safety copies stay 30 days, and the app
backs up whenever it opens or regains focus after a change. Each run of the
Backup page also leaves a full bundle file that is never removed. The user is
afraid to use the app because of the space it takes.

## Goals

- A version whose files did not change costs (almost) nothing.
- Old versions thin out over time instead of being cut at a hard count only.
- The user can see what the history uses and free space in one click.
- Existing backups carry over without loss; nothing is deleted that is pinned or protected.

Non-goals: changing what a backup contains, the restore flow, or the bundle format.
Anti-goal: any path where a crash or a damaged file can lose a version that was there before.

## Approaches

1. **Object store inside the vault (chosen).** Each file body is stored once under
   `objects/<2>/<sha256>`, zlib-compressed. A version in the vault is a `.checkpoint`
   zip that holds only its manifest (format 2, `store: "objects"`); the reader takes
   file bodies from the store. Every existing caller keeps opening versions with
   `ArchiveReader`. Exports and bundles are rebuilt as standalone format-1 archives.
2. Delta compression between versions (binary diffs): smaller for big files that
   change a little, but restores need a chain of diffs and one bad link breaks every
   later version. Rejected: fragile.
3. Hard links between identical files of standalone archives: zips cannot share
   members. Rejected.

## Design

- **Writing:** a backup streams each file into a temp object while hashing it, then
  renames it to its hash, or drops the temp and touches the existing object.
- **Reading:** hashes are verified on every read, as today.
- **Cleanup:** deleting versions removes objects no version uses. Objects touched in
  the last hour are left alone, so a backup running in parallel never loses one. If
  any version's manifest can't be read, cleanup is skipped.
- **Carry-over:** at launch, standalone archives already in the vault are converted
  in the background. Each file is checked against its recorded hash first; on any
  mismatch the archive is left as it was.
- **Thinning:** per save, the newest N (the existing "versions kept" setting) stay.
  Of the rest, one per day is kept for the last week and one per week for the last
  five weeks. Pinned and safety copies are untouched, as before.
- **Storage view (Settings, History):** total used, per-game sizes, and Free up space
  (convert, thin every game, clean up), reporting what it freed.
- **Backup page files:** after saving a file named `Checkpoint backup <date>…`, older
  files with that pattern in the same folder are removed, keeping the newest 3.
- **Exports and bundles** are full standalone archives that open on any version of the app.

Left to the builder: function names, how progress is reported for carry-over.
