# Stream Tracker — documentation

Stream Tracker is a cross-platform app (Linux, Windows) for tracking stream
highlights: an OBS companion writes timeline flags into JSON, the editor shows
the flags on the video, lets you edit markers, build clips (in/out + crop) and
render them with ffmpeg.

## Documents

| Document | Content |
|---|---|
| [architecture.md](architecture.md) | Stack, components, data flows, decisions and rejected options |
| [schema.md](schema.md) | **Source of truth** for JSON formats: config.json, timeline, clip queue |
| [behavior.md](behavior.md) | Behavior scenarios: tracker, editor, export, edge cases |
| [build.md](build.md) | Building and running from sources (for developers) |

## Documentation rule (mandatory)

The project is in active development, therefore:

1. **Any behavior or data format change updates the docs in the same commit.**
   Stale docs are worse than no docs.
2. `docs/schema.md` is the source of truth for formats. The schema in the docs
   changes first, then the code. Code and schema mismatch is a bug.
3. Schema versioning — see "Versioning" in [schema.md](schema.md).
   An incompatible change means a `version` increment and migration of old files.
4. Every outdated section is fixed immediately, even if the task is about
   something else.

Documentation is written in English. Comments in code and workflows are
forbidden.
