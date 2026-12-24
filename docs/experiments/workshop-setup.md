# What it costs to open a local workshop

Mira already runs Home. She uses the same Linux account, installation and agent to [create a workshop](../applications/tn-node.md#create-another-network). Jo and Lee each have a separate participant home and vault. The workshop uses a different private operator directory and issues one [local invitation](../applications/invitations.md#join-a-local-workshop) per guest. All three can list their own collections with Home stopped.

## Count the decisions

The [workshop scenarios](../../features/applications/personal_network.feature) use ordinary CLI requests. The [steps](../../tests/acceptance/personal_network/workshop.rs) count confirmation prompts on the agent and operator consoles. The table counts approvals for a successful first attempt under the default policy.

| Work | Agent approvals | Workshop operator approvals |
| --- | ---: | ---: |
| Create Mira's new persona and register it with initial circuits | 2 | 1 |
| Publish two one-hour offers | 0 | 2 |
| Create Jo's and Lee's personas, sign two registrations and claim two offers | 6 | 2 |
| Admit each guest to the directory and storage service | 0 | 4 |
| **Three participants** | **8** | **9** |
| **Single founder in a separate run** | **2** | **1** |

Each additional participant costs seven approvals, including the offer. Each guest also compares one invitation fingerprint through a trusted channel. The exercise excludes passphrase entry, software installation and the work of deciding who to admit. Joining a group and granting access to a private channel are separate decisions.

The refusal trial declines the second publication once, then approves the original offer on retry. That adds one operator prompt and no approval to the baseline. Recovering a lost local key reply and resubmitting each guest enrollment repeats two agent signature approvals per guest. Both guests recover their original signed enrollment receipts. The operator makes no second admission decision.

## Count the infrastructure

| Additional network | Service credentials | Participant credentials | Assigned participant identity collections | Service processes while running | Participant agents in use |
| --- | ---: | ---: | ---: | ---: | ---: |
| Workshop | 2 | 3 | 3 | 2 | 3 |
| One founder | 2 | 1 | 1 | 2 | 1 |

One operator provides the directory and circuit service under one credential. Its separate IDS gets the second key. The operator selects one local storage provider at initialization. Each registration assigns the participant's identity collection there. No external provider agreement, payment or assignment to another IDS occurs in this trial. The fresh subject and key pairs separate the participant registrations. The founder registration selects the operator as recovery signer, as do the signed claims from both guests.

During setup the client launches the two services temporarily. Starting the workshop brings those same services back. With Home stopped there are five long-lived processes for three participants. Running Home too adds two more services. Mira's agent serves both networks. Short-lived CLI invocations are excluded.

## Add Thursday Class

The [channel setup](../applications/channels.md) adds one local Directory process and service credential, one group signing credential and one workshop console confirmation. The operator places the group roster and workshop controls at its IDS, then assigns one author stream per person. Three participants therefore add five placements, a solo class adds three. One decision covers the exact attendee list, private lookup permissions, topic announcement and observation rights and the named instructor. Each other participant separately chooses their local source list. The workshop and group signatures are issued inside that single approved operation. Adding the channel requires no new participant credential or external storage agreement. [Retaining a film](../protocols/channels.md#retain-one-screening) requires a separate supplier agreement, permission and key item.

## Reproduce the check

Follow the [offline launcher instructions](../../tests/sandbox/README.md) to build current programs. From the repository root run

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/personal_network.feature
```

Expect nine scenarios and 35 steps. Check the refusal, restart and separate single-founder cases. The workshop run enables the Directory at startup. After both guests have their circuits, it verifies a seventh console decision in that session to open the class channel. The common OS account can see the local operator directories, file labels and agent bindings. A guest who sees only an invitation learns the workshop authority and local endpoint, offer ID and expiry. The setup cannot isolate people from a compromised shared account.
