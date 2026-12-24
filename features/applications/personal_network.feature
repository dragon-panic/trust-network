Feature: A participant can run a network on one offline Linux host

  Scenario: Compare credentials on screen and export their exact bytes
    Given Mira initializes home without an external operator
    Then setup and status display the network and storage IDs and key fingerprints
    When she starts the node before unlocking the agent and enrolls personal
    Then the displayed persona and service pins match their JSON credentials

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

  Scenario: A favorite belongs to a subject on one pinned network
    Given a new tn identity enrolled independently at two networks
    And a second persona enrolled at the village
    When three contexts reuse a service name and a signing key rotates
    Then open browsers keep their own defaults and preferences export carries no device approval

  Scenario: A remembered destination changes
    Given a fresh tn client with two calendars on different providers
    When Mira previews a preferred service with a missing program and the signed route changes
    Then dispatch follows the verified local assignment even after a conflicting foreign claim

  Scenario: An operator can stop one identity without losing its history
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    When the operator suspends personal and restarts the node
    Then personal cannot reopen Friday until the operator explicitly reinstates it
    And the original network, credential, note and acceptance receipt verify

  Scenario: Three installations join the workshop while Home is offline
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she establishes a workshop and retries a refused second invitation
    Then Jo and Lee enroll fresh workshop identities and need separate circuit approvals with Home stopped

  Scenario: One founder runs another personal network without issuing offers
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then she creates and restarts a second personal network for herself alone
