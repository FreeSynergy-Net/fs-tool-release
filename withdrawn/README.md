# withdrawn/ : withdrawn tool releases

Prepared with the help of an AI assistant (Claude).

A caller job runs the tool binary of the highest tagged release `vX.Y.Z` of this repo that is NOT withdrawn. A release is withdrawn exactly when the file `withdrawn/X.Y.Z.toml` exists on `main` of this repo.

1. One record per version, the file name is the version: `withdrawn/X.Y.Z.toml`. Only plain files: a link or a folder is refused.
2. The record has exactly three keys: `format = "fs-tool-withdrawn/1"`, `version = "X.Y.Z"` (the file name), `reason = "<one sentence>"`. No serial, no other key.
3. A record is a security change of the release path: it lands only with two advisor rows on the exact sha (the folder is on the security list, `[[guarded-file]]`).
4. Append only: a tag is never deleted, and a record is never removed or changed to "un-withdraw"; a fixed tool is a NEW tag. The tool CI checks it (`tests/withdrawn.rs`, w5 and w6: against the point where the head left `main`, no record is removed, changed or renamed).
5. Nothing else lives in this folder but this README (the CI refuses any other file).
6. How a caller asks (exact): GET `https://raw.githubusercontent.com/FreeSynergy-Net/fs-tool-release/main/withdrawn/X.Y.Z.toml`. ONLY the HTTP answer 404 means "not withdrawn". 200 means withdrawn. Any other answer (5xx, a timeout, a redirect, a 200 with a body that is no record) stops the job: no guessing, no older release is tried. The raw file service caches for a few minutes (up to about five): a new record takes effect for the callers after that delay, and a caller that has fetched before it keeps its answer for the cache time.
