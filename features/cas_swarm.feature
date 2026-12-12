Feature: Participants exchange Kerux indexed CAS objects

  Scenario: A large file round-trips with a bounded range read
    Given a generated 32 MiB file in an indexed CAS staging directory
    When a separate client reads the private share and then seeks across one data block boundary
    Then the full stream matches its source and the seek fetches two data blocks

  Scenario: A data address straddles two authenticated index pages
    Given a small-mode file with more addresses than fit on one index page
    When the client reads across the boundary described by the split address
    Then exactly two index pages and two data blocks produce the expected range

  Scenario: Compose existing files without opening their data blocks
    Given two private child shares whose payload blocks are offline
    When the publisher indexes the first child twice followed by the second
    Then restoring the children yields the concatenation and an exact cross-child range

  Scenario: Three independently enrolled households retain overlapping subsets
    Given a publisher and three new household storage endpoints in separate directories
    When the households receive signed agreements for different subsets
    Then their verified receipts cover the release and each serves presence for only its retained subset
    And ending an overlapping agreement keeps the other publisher's block until its own term ends

  Scenario: Unfinished custody reservations survive restart and serialize scarce capacity
    Given two signed custody requests competing for the last block of household capacity
    When the two publishers concurrently place their distinct blocks
    Then exactly one receipt is issued and restarting and replaying the winner keeps one retained block

  Scenario: A publisher restarts after storing one member of an unfinished inventory
    Given a publisher and three new household storage endpoints in separate directories
    When one block is durable but the publisher disconnects before completing its two-block inventory
    Then the restarted provider advertises neither block until the publisher retries and obtains the receipt

  Scenario: Route root and isolated block lookups across participant-operated trackers
    Given three partial providers with tracker links from Alice through Bob to Carol
    When Alice and Bob announce root leases and Carol announces just one ciphertext block
    Then a reader starting at Alice reaches Carol through Bob and confirms exactly which hosts have the block
    And a withdrawal during Carol's outage converges on recovery without reviving the earlier lease
    And an expired isolated-block advertisement disappears from discovery

  Scenario: A quiet household earns its installment and a missing sample holds only its own funds
    Given a household holds two separately funded one-block inventories for twelve credits each
    When the observer samples both inventories after one retained block disappears
    Then the verified inventory earns twelve credits once across a lost settlement reply
    And the other installment stays on hold until arbitration returns its twelve credits to the publisher

  Scenario: A viewer buys partial inventories and a later viewer buys from the first reader
    Given three partial providers with tracker links from Alice through Bob to Carol
    When the reader attempts a range before any household grants delivery
    Then the tracker listing moves no credits
    When the households permit delivery and the publisher goes offline
    Then the reader reconstructs the release under its signed orders and pays once per verified block
    And a fee ceiling covering only the index stops further purchases
    And the reader seeds its cached ciphertext to a second paying viewer
    And the seed operator buys a block with the credits it earned

  Scenario: A viewer loses a paid delivery before it can verify and acknowledge the block
    Given an admitted viewer with eight credits and a four-credit index offer
    When a conflicting ciphertext cache prevents verification after dispatch
    Then restart exposes four reserved credits and sends no second request for the uncertain order
    And a separately authorized order earns its own four credits while the first remains unacknowledged

  Scenario: Two funded periods outlive a temporary observer outage
    Given a publisher can afford only the first of two twelve-credit installments
    When the publisher tops up and the first audit cannot reach the provider
    Then only that installment is held while the second period passes its audit
    And an arbitration award and the second installment each post once

  Scenario: Resume an inventory accepted before paid custody was introduced
    Given an unfinished historical custody journal with a priced offer and no funding record
    When the publisher resumes and replays the original placement
    Then the provider returns its historical receipt format and creates no installment
