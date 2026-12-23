Feature: A participant uses the network through tn

  Scenario: Mira narrows one owner circuit to Friday without giving up Saturday
    Given Mira has Friday and Saturday notes in one catalogued collection
    When Mira asks tn for Friday alone
    Then one ordinary IDS circuit for Mira can read both original notes
    When Mira limits the lookup to notes and the read to Friday
    Then the confined worker returns the same verified Friday note
    And the IRS refuses other collections and unsupported limits
    And the IDS returns Friday but refuses Saturday, listing, watching and writing
    And a fresh limited invocation returns the original Saturday note

  Scenario: Two networks recognize different keys for one participant
    Given a new tn identity enrolled independently at two networks
    When the participant rotates only the village key and loses the result
    Then retrying the same rotation preserves both network contexts

  Scenario: Recover collection names without a local catalog
    Given a fresh tn client with two calendars on different providers
    When the studio is unavailable during discovery
    Then the household remains visible and a subsequent move preserves its description

  Scenario: Search two calendars and watch one shared event
    Given a fresh tn client with two calendars on different providers
    When Mira queries more than a page of events across both calendars
    Then Jo can resume an item watch until withdrawal and keep reading only that event

  Scenario: An unfamiliar event survives a change of host and signer
    Given Mira accepts a signed schema from an offline publisher
    When a replacement verifies the event and its portable schema
    Then a new client reads the original record after key rotation

  Scenario: Track a relationship across independent providers
    Given Jo has bookmarked Mira's photo and pinned its first revision
    When Mira moves and edits her photo then withdraws access
    Then Jo can still retarget his own links and observe departures without reading the photo

  Scenario: Preview and execute one explicitly authorized action
    Given the same signed inventory is available from a file and Mira's IDS
    And the auditor has the receipt and no private ticket
    When tn previews the audit for both admitted buyers
    Then no block has been purchased by the auditor
    And tn verifies both purchases and counts the sampled bytes

  Scenario: A one-call override leaves the remembered network intact
    Given a new tn identity enrolled independently at two networks
    When Mira selects the library and checks the village for one call
    Then both persona use and the current context resume the library

  Scenario: Attach to family and return to an independent working home
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she checks the home note and service before joining an independent family network
    Then attachment leaves home active and discloses no local persona to family
    When family enrolls her chosen persona and grants a single family note
    Then delayed retries recover permission receipts without restoring access to the note
    And family can go offline while the same home note and preferred service remain available

  Scenario: A limited command lists notes, watches notices or submits one signed edit
    Given Mira has Friday and Saturday notes in one catalogued collection
    When Mira requests limited pages and separate notice and snapshot sessions
    Then she can submit Friday without listing and resume only the selected notices

  Scenario: Each host binds a fresh Friday read to one local recipient
    Given Mira has Friday and Saturday notes in one catalogued collection
    Then stdout, a view and a task each consume only their own Friday reference
    And cancelling setup, access or delivery closes every prepared child circuit

  Scenario: Jo keeps a Friday copy while Mira withdraws two independent grants
    Given Mira has Friday and Saturday notes in one catalogued collection
    When Mira previews Friday for Jo and approves two different expiries
    Then only Jo's named job receives Friday and a stopped parent withholds a late reply
    And withdrawal stays pending offline and each IDS receipt retires only its own grant
