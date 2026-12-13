Feature: Recover from the card and random words without a surviving participant installation

  Scenario Outline: A signed final cutoff and a separate archive permit continuity
    Given Mira will lose every participant installation after a terminal checkpoint
    When only the <host> recovery provider survives
    Then a fresh home verifies the same manifest, installs selected keys and signs a new note

    Examples:
      | host |
      | Rust |
      | SQLite |

  Scenario: Unplanned loss leaves uncertain history isolated
    Given Mira will lose every participant installation without a terminal checkpoint
    When only the SQLite recovery provider survives
    Then she can rebuild with a fresh authority, reconnect and back up again

  Scenario: A damaged kit or archive cannot enable a writer
    Given Mira will lose every participant installation after a terminal checkpoint
    When only the Rust recovery provider survives
    Then bad words, card substitution, a damaged archive and a missing archive prevent activation
