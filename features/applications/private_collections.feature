Feature: A private collection uses ordinary signed records
  Scenario: An operator can verify a revision without learning its fields
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    Then the provider sees a neutral signed revision and no private text or links
    And only the approved private reader reopens the entry after restarting the agent

  Scenario: A pending encrypted edit cannot overwrite a concurrent owner
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And she takes the provider offline and queues a replacement
    Then the cached answer shows its age and pending work
    And a competing accepted edit blocks the pending write even after restart

  Scenario: Published choices restore only the selected preferences
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she publishes just her service and application preferences in a private collection
    Then she can preview each change and restore it without changing agent permissions
    And a different persona cannot apply the same choices

  Scenario: A replacement IDS verifies and serves encrypted history
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And she exports a final checkpoint to a separately enrolled storage operator
    Then the replacement and directory verify the same signed cutoff before switching
    And Mira opens the original encrypted revision without disclosing its fields to either host

  Scenario: A reader needs authorization and a separate decryption key
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And a second installation attaches and enrolls a separate reader
    And Mira approves a time-limited collection grant to the reader
    Then the reader can follow opaque revisions but cannot sign as Mira or decrypt
    And the provider refuses further access after Mira withdraws the grant

  Scenario: A reader can follow changes after losing the right to list
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And a second installation attaches and enrolls a separate reader
    Then Mira can withdraw listing while the reader keeps notices

  Scenario: An approved reader pairs for just one collection key
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And a second installation attaches and enrolls a separate reader
    And Mira approves a time-limited collection grant to the reader
    And both agents verify a fresh request for just the first orchard key
    Then the reader can reopen it after restart without obtaining owner authority
    And withdrawal and rotation leave only the old cached value on the phone

  Scenario: A separately paired reader can restore only a chosen software signing key
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And a second installation attaches and enrolls a separate reader
    And Mira approves a time-limited collection grant to the reader
    And both agents verify a fresh request for just the first orchard key
    And she backs up only personal initial to a private file and the assigned IDS
    Then a wrong password or damaged key package never installs a key
    And an independent reader reopens just the selected signing key with separate approval
    And withdrawal leaves both signing copies recognized until the shared key rotates

  Scenario: A phone receives one persona and a laptop receives two
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And three personas have several software keys while two empty installations attach
    And the source selects a different subset for each one-time recipient
    Then the phone has only personal and the approved preferences and collection key
    And a laptop context without its signer remains inactive and the excluded persona stays private
    And a later source rotation never expands either recipient inventory

  Scenario: Cancelled requests and interrupted imports release no extra authority
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And three personas have several software keys while two empty installations attach
    Then an empty choice, an expired request and a cancelled recipient cannot install any keys
    And an interrupted local installation resumes without replacing an unrelated persona

  Scenario: A verified cutoff protects rollover
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    Then rollover checks the signed cutoff before moving live references and retiring the alias

  Scenario: Interrupted and lost backups do not make signing depend on the destination
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then a refused backup leaves no package and losing a completed one leaves signing available

  Scenario: Collection access can arrive before a signer
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she stores an encrypted orchard entry in a local private collection
    And three personas have several software keys while two empty installations attach
    Then a collection key without a signer stays inactive until a separate approved transfer
