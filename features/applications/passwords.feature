Feature: A separate trusted console controls each password vault
  Scenario: A local vault keeps passwords out of records, previews and ordinary output
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    And she privately saves a disposable login and generates a second one
    Then the client sees opaque entry references and the provider receives only ciphertext
    And a stale edit and a reveal to a supervisor pipe are refused
    And the agent confirms editing and removal before locking the vault

  Scenario: Losing the reply to a confirmed rotation leaves one new key version
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    Then after losing the rotation reply she confirms the same version after restart
    And a delayed rotation retry leaves the newer version in use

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

  Scenario: A verified vault export restores live entries independently of the old assignment
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates a separately locked local password vault
    And she privately saves a disposable login and generates a second one
    Then the agent confirms editing and removal before locking the vault
    When the local operator caps each collection at four revisions
    And she saves separate key and bulk backups before rolling over a vault
    Then a missing revision or key-only package cannot restore a database
    And a new vault restores just the live login under a fresh key
    And a separate installation can recover only keys and still needs the live provider
