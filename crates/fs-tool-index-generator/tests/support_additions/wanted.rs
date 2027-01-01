//! Pattern: Value object (the table `WANTED` of the rowed attested additions of the REAL `data/expected-additions.toml`, split out of mod.rs because a test file stays under 300 lines).

#![allow(clippy::wildcard_imports)]
use super::*;

const DOOR: &str = "FreeSynergy-Net/fs-module-door";
const DOOR_SHA: &str = "af2dbc6871f4a3a665094fead5f99de9995d90cb";
const CL: &str = "FreeSynergy-Net/fs-connection-local";
const CL_SHA: &str = "c735667e6287567c28e447686a46a71b2d52f34a";
const FSF: &str = "FreeSynergy-Net/fs-format-fsf";
const FSF_SHA: &str = "d9c817480045823e8d2905c16e5dbc4f3bca52ce";
const CLI: &str = "FreeSynergy-Net/fs-format-command-line";
const CLI_SHA: &str = "7a2ae7bd0ea9a3749b73dea5b0f0ec2958ec0aed";
const CMARK_CRATE: &str = "fs-format-commonmark-links";
const CMARK_TEXT_CRATE: &str = "fs-format-commonmark-text";
const CMARK: &str = "FreeSynergy-Net/fs-format-commonmark";
const CMARK_SHA: &str = "8d7fd53ce763c2f77d56b07f2dddd9889339b797";
const CMARK_SHA_011: &str = "099e2bcdca4bfec31f90377d426ba55cc35a68ab";
const HTML: &str = "FreeSynergy-Net/fs-format-html";
const HTML_SHA: &str = "8e6f146b62e0db73c0d6e1735ee433d8697366e9";
const CSV: &str = "FreeSynergy-Net/fs-format-csv";
const CSV_SHA: &str = "4482aac8219d682d24b0cec42cb8bb5388ac26e6";
const ENGINE: &str = "FreeSynergy-Net/fs-core-engine";
const ENGINE_021: &str = "6ee5e2cb8348052af534fb82a58ab6610ce2b9ca";
const ENGINE_030: &str = "fcf645e60bb4bd05cf81fd188d91097d616378a9";

/// The attested entries that must be in the file: crate, version, repo, tag, commit.
pub const WANTED: [(&str, &str, &str, &str, &str); 77] = [
    ("fs-core-code", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-command", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    (
        "fs-core-registry",
        "0.2.0",
        REGISTRY,
        "v0.2.0",
        REGISTRY_SHA,
    ),
    ("fs-core-time", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-value", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-code", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    (
        "fs-core-command",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    (
        "fs-core-registry",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    ("fs-core-time", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-value", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-code", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    (
        "fs-core-command",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    (
        "fs-core-registry",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    ("fs-core-time", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-value", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-object-text", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    (
        "fs-core-object-text-icu",
        "0.9.0",
        OBJECT,
        "v0.9.0",
        OBJECT_SHA,
    ),
    ("fs-object", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    ("fs-objects", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    ("fs-object", "0.10.0", OBJECT10, "v0.10.0", OBJECT10_SHA),
    ("fs-objects", "0.10.0", OBJECT10, "v0.10.0", OBJECT10_SHA),
    (
        "fs-connection-contract",
        "0.1.0",
        CONNECTION_ROOT,
        "v0.1.0",
        CONNECTION_ROOT_SHA,
    ),
    ("fs-object-raster", "0.1.0", RASTER, "v0.1.0", RASTER_SHA),
    (
        "fs-object-stylesheet",
        "0.1.0",
        STYLESHEET,
        "v0.1.0",
        STYLESHEET_SHA,
    ),
    ("fs-module-git", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-git-service", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-module-git", "0.4.0", GIT, "v0.4.0", GIT_SHA_4),
    ("fs-git-service", "0.4.0", GIT, "v0.4.0", GIT_SHA_4),
    (
        "fs-git-credential-helper",
        "0.4.0",
        GIT,
        "v0.4.0",
        GIT_SHA_4,
    ),
    ("fs-format-tuf", "0.1.1", TUF, "v0.1.1", TUF_SHA),
    ("fs-object-path", "0.1.0", PATH, "v0.1.0", PATH_SHA),
    (
        "fs-object-shortcut",
        "0.1.0",
        "FreeSynergy-Net/fs-object-shortcut",
        "v0.1.0",
        "ba33caf3d168e0e00a60d12bba0ccd3564dae12f",
    ),
    (
        "fs-format-toml",
        "0.1.0",
        "FreeSynergy-Net/fs-format-toml",
        "v0.1.0",
        "e72dd54886bf0a5a437342bc2796592b9cf95661",
    ),
    (
        "fs-format-css",
        "0.1.1",
        "FreeSynergy-Net/fs-format-css",
        "v0.1.1",
        "d21054f817115745c7cd4bd77d654d7ee781ac29",
    ),
    (
        "fs-core-format",
        "0.1.0",
        "FreeSynergy-Net/fs-core-format",
        "v0.1.0",
        "6f52961fd1187a9b544e5880efe5cf0957b9d8b5",
    ),
    (
        "fs-core-characters",
        "0.5.0",
        REGISTRY,
        "v0.5.0",
        REGISTRY_SHA_5,
    ),
    ("fs-core-code", "0.5.0", REGISTRY, "v0.5.0", REGISTRY_SHA_5),
    (
        "fs-core-command",
        "0.5.0",
        REGISTRY,
        "v0.5.0",
        REGISTRY_SHA_5,
    ),
    (
        "fs-core-registry",
        "0.5.0",
        REGISTRY,
        "v0.5.0",
        REGISTRY_SHA_5,
    ),
    ("fs-core-time", "0.5.0", REGISTRY, "v0.5.0", REGISTRY_SHA_5),
    ("fs-core-value", "0.5.0", REGISTRY, "v0.5.0", REGISTRY_SHA_5),
    (
        "fs-format-targz",
        "0.0.4",
        "FreeSynergy-Net/fs-format-targz",
        "v0.0.4",
        "19662e05e9186ef926d122973841d89d198dda6c",
    ),
    (
        "fs-core-connections",
        "0.2.0",
        "FreeSynergy-Net/fs-core-connections",
        "v0.2.0",
        "080436a5da544b37438ef8200f839c874829b43b",
    ),
    (
        "fs-core-connections",
        "0.3.0",
        "FreeSynergy-Net/fs-core-connections",
        "v0.3.0",
        "53e3f1968bba96cf1edf2d14d43fcbea38a052d6",
    ),
    (
        "fs-core-operators",
        "0.1.0",
        "FreeSynergy-Net/fs-core-operators",
        "v0.1.0",
        "aa1dc9dd01664371f2e1244bff85748dd6cd2fde",
    ),
    (
        "fs-core-os",
        "0.1.1",
        "FreeSynergy-Net/fs-core-os",
        "v0.1.1",
        "5b3e8bef44be94efbee33d71913afd8b26a9e6e1",
    ),
    (
        "fs-core-os",
        "0.2.0",
        "FreeSynergy-Net/fs-core-os",
        "v0.2.0",
        "d9f600261cde74c52e7e8359bd75d9170fa6e868",
    ),
    (
        "fs-format-synonyms",
        "0.1.0",
        "FreeSynergy-Net/fs-format-synonyms",
        "v0.1.0",
        "cfa58037e07f77f9add38c17147a7aa418dcb06e",
    ),
    (
        "fs-format-target",
        "0.1.0",
        "FreeSynergy-Net/fs-format-target",
        "v0.1.0",
        "239c7857fbf0381cb66c9ba21f90bdd8466a99e0",
    ),
    ("fs-format-fsf", "0.1.0", FSF, "v0.1.0", FSF_SHA),
    ("fs-format-command-line", "0.1.0", CLI, "v0.1.0", CLI_SHA),
    ("fs-format-csv", "0.1.0", CSV, "v0.1.0", CSV_SHA),
    ("fs-format-html", "0.1.0", HTML, "v0.1.0", HTML_SHA),
    (CMARK_CRATE, "0.1.0", CMARK, "v0.1.0", CMARK_SHA),
    (CMARK_CRATE, "0.1.1", CMARK, "v0.1.1", CMARK_SHA_011),
    (CMARK_TEXT_CRATE, "0.1.1", CMARK, "v0.1.1", CMARK_SHA_011),
    (
        "fs-format-cargo-index",
        "0.0.1",
        "FreeSynergy-Net/fs-format-cargo-index",
        "v0.0.1",
        "abb66ef396193b98f4fd793c291520b9613d78e1",
    ),
    ("fs-core-engine", "0.2.1", ENGINE, "v0.2.1", ENGINE_021),
    ("fs-core-engine", "0.3.0", ENGINE, "v0.3.0", ENGINE_030),
    ("fs-core-engine-kit", "0.2.1", ENGINE, "v0.2.1", ENGINE_021),
    ("fs-core-engine-kit", "0.3.0", ENGINE, "v0.3.0", ENGINE_030),
    (
        "fs-core-engine-theme",
        "0.2.1",
        ENGINE,
        "v0.2.1",
        ENGINE_021,
    ),
    (
        "fs-core-engine-theme",
        "0.3.0",
        ENGINE,
        "v0.3.0",
        ENGINE_030,
    ),
    (
        "fs-os-unix-peer",
        "0.1.0",
        "FreeSynergy-Net/fs-os-unix",
        "v0.1.0",
        "79cbdc30af2991a0b7fa7982c650d1b9eaa1eb85",
    ),
    (
        "fs-os-unix-peer",
        "0.2.0",
        "FreeSynergy-Net/fs-os-unix",
        "v0.2.0",
        "19fd1b35e8b028b9a1bd5f03ca185e2e56f3cfca",
    ),
    (
        "fs-format-fsr",
        "0.0.1",
        "FreeSynergy-Net/fs-format-fsr",
        "v0.0.1",
        "bbed312d594c540460f9b5ce3352f251c24d4549",
    ),
    (
        "fs-format-appstream",
        "0.1.1",
        "FreeSynergy-Net/fs-format-appstream",
        "v0.1.1",
        "75b2dfc640f83158bf2f7f182c5278df4be92576",
    ),
    ("fs-connection-local", "0.1.1", CL, "v0.1.1", CL_SHA),
    (
        "fs-connection-local-contract",
        "0.1.1",
        CL,
        "v0.1.1",
        CL_SHA,
    ),
    ("fs-door-client", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-guard", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-keys", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-plan-key", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-service", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-session", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-signing", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
    ("fs-door-wiring", "0.1.0", DOOR, "v0.1.0", DOOR_SHA),
];
