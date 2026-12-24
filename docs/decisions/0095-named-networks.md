# 0095. Run several local networks under one account

Accepted on 2026-12-24. Extends the [personal operator](0015-personal-network.md). Uses [public invitations](0024-invitations.md) and [stable command identities](0074-command-idempotency.md).

## Problem

Mira already runs Home. She wants to run a workshop on the same equipment, stop Home during class and still recognize Jo. Registering her Home key again would let both operators identify her by the same public credential. Putting the second operator beside the first in a shared lock directory would prevent them from running together.

## Decision

Keep the original operator in place. Give each additional network a private operator home under a separate lock directory on the chosen local volume. Start the installed node and IDS executables with their own authority, service key, stores and console. Use the existing participant agent to create a new founder credential. Leave the selected persona and Home's attachment alone.

Keep a private [setup record](../../runtime/tn/src/node/named.rs) per local network name. Bind it to the canonical operator location, founder and requested invitation labels before enrollment. Pin both service credentials. An interrupted run can finish the same registration with the same credential and recover each offer with its original identity and expiry. Preserve the completed steps so a later retry never reissues a permission or extends a deadline. The operator must approve any unresolved enrollment again. Keep the original result as long as the installation exists.

Invitation labels help the operator deliver files. They have no meaning to the network. The operator confirms publication and then evaluates the actual applicant. Circuit requests remain independent. The founder gets no power to sign as the network.

## Consequences

Each live network starts with two service processes. Enabling the optional record Directory adds a third. A participant can select a different installation volume and share one agent across networks. The operator still trusts the OS account and the executable installation. Local invitations reveal the directory endpoint and require shared IPC access. Anyone controlling the account can see the association between the networks. See the [operator procedure](../applications/tn-node.md#create-another-network).
