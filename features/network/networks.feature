@core
Feature: A useful network can govern its own relationships
  A village supplies identity resolution and a circuit without first finding a
  global directory, a payment provider, or a publicly addressable calculator.

  Scenario: The calculator works inside one village
    Given a village with a client and a calculator
    When the client asks its calculator to add 19 and 23
    Then the authenticated response is 42

  Scenario: Directory recognition does not travel through a friend of a friend
    Given the hill network keeps a village calculator record as evidence
    And the coast recognizes only records issued by the hill
    When the coast tries to import the calculator as a hill record
    Then the coast cannot resolve the calculator
    And the hill retains the evidence without recognizing a local calculator

  Scenario: Foreign claims cannot veto a local assignment
    Given two networks assign different providers to the calculator descriptor collection
    When one network receives the other's collection assignment
    Then the importing network uses its local assignment and still admits the calculator
    And the other network keeps its own assignment

  Scenario: An application establishes its own network
    Given a village with a client and a calculator
    When the calculator cooperative enrolls two local identities after inspecting village evidence
    Then its own circuit service can carry the same addition query
    And the village still decides its own circuit permissions

  Scenario: An identity can move between independently operated identity providers
    Given Mira keeps a production calendar beside her household calendar
    When the network moves only the production calendar during an open session
    Then its original event verifies at the replacement and the stale writer is refused
    And her signing key and household calendar stay fixed

  Scenario: Credential rotation keeps relationships and historical signatures
    Given a village with a client and a calculator
    When the IRS replaces the client's credential under its recovery rule
    Then the replacement credential can open the existing relationship
    And the former credential cannot open a fresh circuit
    And the earlier signed descriptor verifies against the retained credential

  Scenario: Registration gives a principal no default reachability
    Given a registered observer with no circuit permission
    When the observer tries to reach the calculator
    Then circuit establishment is denied

  Scenario: Renewal uses fresh session state
    Given a village with a client and a calculator
    When the client closes one circuit and reopens the relationship
    Then the new circuit rejects an encrypted frame saved from the old circuit
    And its own query still succeeds

  Scenario: Returning a result does not authorize a reverse command
    Given a village with a client and a calculator
    When a caller resubmits a reply as a fresh request
    Then the service refuses the frame before handling an operation

  Scenario: The same calculator profile can run behind a stream access point
    Given a village with a client and a calculator
    When the client sends the addition query over a byte stream
    Then the authenticated response is 42

  Scenario: Both endpoints need a common circuit profile
    Given a village with a client and a calculator
    When the client proposes an unknown circuit profile
    Then the introduction fails before any application message is sent

  Scenario: Revoking a connect grant stops the next operation on an active circuit
    Given a village with a client and a calculator
    When the NCS revokes their permission after establishment
    Then the next frame is refused before the calculator runs

  Scenario: An application provider cannot appoint the authoritative IDS
    Given a village with a client and a calculator
    When the calculator attempts to reassign the client's watchlist
    Then the directory refuses the change and preserves the watchlist and descriptor assignments
