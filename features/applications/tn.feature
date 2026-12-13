Feature: A participant uses the network through tn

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
    And the auditor has an audit allowance and no private ticket
    When tn previews the audit and a reader without an audit grant tries to run it
    Then no allowance has been spent
    And tn returns a signed observation and charges exactly the sampled bytes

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
    Then family can go offline while the same home note and preferred service remain available
