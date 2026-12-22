# 0061. Authorize file operations through the selected persona

Accepted on 2026-12-21. Supersedes the manager requirement in [0036](0036-local-file-resources.md).

## Problem

An editor and a player need a private description of the same sealed recording. Giving their host management access also lets it list unrelated identities and request collection key operations for other applications. Passing a path or decryption key between guests would bypass the [sandbox](0060-application-sandbox.md).

## Decision

Use the [agent's persona connection](../../src/agent.rs) for the trusted desktop. Bind private value requests and individual reader changes to the current handle and subject. The [built-in policy](../../tools/tn-agent/src/policy.rs) limits initialization and value access to the library key collection, record signatures to specific collection and schema pairs, and item reader changes to shares. Keep separate agent confirmations. Leave collection reader management, migration and key export with the manager. These local requests preserve the existing signed records and service protocols.

Carry an opaque reference to one accepted revision through the [portable interface](../architecture/host-interface.md). The host verifies the live selection and asks before returning it. Viewer opens the exact revision independently. Require a fresh authorization before reading bytes, even on a cache hit. A transferable link supplies its own restricted identity. Download authorizations remain private to the installation, network, subject and release.

## Consequences

[Files and Viewer](../../applications/guest-kit/desktop/src/files.rs) share controls and a [trusted adapter](../../applications/tn-app/src/desktop/files/) while keeping distinct release pins and permissions. The operator still trusts the desktop executable. It sees file names and plaintext during approved operations. Losing the selected agent connection ends further personal requests. A new installation needs its own authorization even when it can reach identical encrypted blocks. The [service exercise](../../experiments/local-applications/files_trial.py) uses separate installations and a visitor without a vault.

[ADR 0066](0066-playback-position.md) describes how the host remembers playback position across authorized viewers.
