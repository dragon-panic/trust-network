Feature: A separate trusted console controls each password vault
  Scenario: A local vault keeps passwords out of records, previews and ordinary output
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    And she privately saves a disposable login and generates a second one
    Then the client sees opaque entry references and the provider receives only ciphertext
    And a stale edit and a reveal to a supervisor pipe are refused
    And the agent confirms editing and removal before locking the vault

  Scenario: Password access expires separately from signing
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    Then a wrong vault passphrase fails and idle expiry preserves access to signing
    And after changing the vault passphrase only the new secret reopens the vault

  Scenario: A hosted vault needs both a reader grant and separately approved password access
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    And she privately saves a disposable login and generates a second one
    And a second installation attaches and enrolls a separate reader
    And she moves the vault to an independent host and grants the reader access
    Then only a paired and separately unlocked reader can list the hosted vault
    And withdrawal and rotation exclude that reader from new entries
