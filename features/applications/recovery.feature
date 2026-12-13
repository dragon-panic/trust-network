Feature: Recover from the card and random words without a surviving participant installation

  Scenario Outline: A signed final cutoff and a separate archive permit continuity
    Given Mira will lose every participant installation after a terminal checkpoint
    When only the <host> recovery provider survives
    Then a fresh home verifies the manifest, preserves the password removal and signs a new note

    Examples:
      | host |
      | Rust |
      | SQLite |

  Scenario: Unplanned loss leaves uncertain history isolated
    Given Mira will lose every participant installation without a terminal checkpoint
    When only the SQLite recovery provider survives
    Then she can see the provider gap, rebuild with a fresh authority and reconnect

  Scenario: A damaged kit or archive cannot enable a writer
    Given Mira will lose every participant installation after a terminal checkpoint
    When only the Rust recovery provider survives
    Then pending edits prevent retirement and a damaged kit or missing archive prevents activation
