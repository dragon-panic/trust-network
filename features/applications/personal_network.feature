Feature: A participant can run a network on one offline Linux host

  Scenario: A signed note survives shutdown of every local service
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she stops the network and restarts both consoles
    Then the original network, credential, note and acceptance receipt verify

  Scenario: Retrying installation preserves both service identities and the participant vault
    Given Mira initializes home without an external operator
    When she retries an interrupted setup and attempts a second start
    Then only one node answers with the original pins and another alias cannot replace it

  Scenario: The operator can refuse registration and placement separately
    Given Mira initializes home without an external operator
    When the operator declines registration then accepts it but declines notes
    Then personal can open a circuit but has no notes assignment
