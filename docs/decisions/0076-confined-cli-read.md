# 0076. Keep the signing agent and IDS channel in the trusted CLI parent

Accepted on 2026-12-22 for local inline reads. Extends [the participant client](0008-participant-client.md) and follows [Linux process isolation](0060-application-sandbox.md). The shared opening subsequently adopted in [ADR 0075](0075-profile-capabilities.md) also applies to these reads.

[ADR 0078](0078-runtime-tasks.md) uses one task signer for setup and one opaque reference for the read.

## Problem

An IDS can refuse Saturday on a circuit for Friday. Code that can contact the signing agent might obtain another circuit for Saturday. A user who asks for one note needs both the service limit and a boundary around the code rendering that note.

## Decision

For [`tn get --confined`](../applications/tn.md#limit-a-read-to-one-item), the trusted parent admits the lookup, item read and stdout operation before contacting the network. It uses the [public SDK](../../crates/trust-client/src/routing.rs) and the [agent](0013-participant-signing-agent.md) to establish the two local circuits in sequence. It releases the signer before launching a fresh copy of the running executable. The [launcher](../../applications/tn/src/confined.rs) keeps the IDS channel and the expected item and schema.

Install the [Linux filter](../../applications/tn-app/linux/policy.c) before accepting input. The worker gets an empty environment and two pipes. Permit a single item request on the existing channel. Check the result against the original selection in the parent before returning the inline bytes and verified summary to the worker. Accept one bounded result for the original stdout destination after successful worker exit.

## Consequences

The parent, executable, native startup and OS remain trusted. The worker can choose how to render the bytes it receives. The user controls shell redirection. The worker cannot select a file, contact the agent or start a new connection. The parent closes the channel after the read and reaps a failed or stalled worker. A failed output write can leave a partial result downstream.

The Linux CLI build requires libseccomp. The [two-note scenario](../../features/applications/tn.feature) compares signed references. The [process checks](../../tests/application-runtime/cli_isolation.py) exercise the worker separately from the service decision.
