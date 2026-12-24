# Camera profiles

One `.cam` file per camera. Filename is `<id>.cam`. The files here show every key;
`name`, `id`, `file_formats`, `gamma` and `gamut`, each of the last three with its `default_…`,
are required.
The first line is the version line `format: magvault-camera/1` (files without it are read
too).

Add a profile here as cameras are confirmed on the test bench. Copy the file into the server `cameras/` root and the client cameras path so both guess the same camera.

Every `.cam` file here is shipped: `build.rs` lists this folder at build time for
`src/init.rs` `STARTER_CAMERAS`, and `magvault init` copies them into an empty cameras
folder. Existing installs: copy new files by hand (`cp -n`).

Detection:
- `model:` is the model string the camera writes (comma list for spellings). A model read
  from metadata next to live media (clip sidecar XML, MEDIAPRO.XML beside the clips, MPEG
  MVI_DATA, EXIF, Panasonic XML) that names this model wins over layout and file names.
  It matches exactly, without the maker prefix (`CX350` ↔ `AG-CX350`), or with a letter
  suffix (`NEX-VG20` ↔ `NEX-VG20E`), never with a further digit (`FDR-AX3` does not
  match `FDR-AX53`).
- `card_layout:` folders must all be present; nested paths such as `PRIVATE/M4ROOT` are
  allowed and must hold media.
- `filename_pattern:` when given, a media file must match (`*`, `?`, `#` = one digit).
- `vendor: Generic` profiles (generic-avchd) are a fallback only: they are guessed only
  when no specific profile matches.

`short_name:` is the camera in a mag's display name, `2025_05_20_Lions_FX6_Mag03`:
letters, digits and `-`, at most 12. Without it the profile's `id:` is used. Every shipped
profile has one.
