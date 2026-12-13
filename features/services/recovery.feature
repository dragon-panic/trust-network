Feature: A recovery agreement is useful without the original network

  Scenario Outline: Commit one successor and recover the decision after a restart
    Given a separate <host> recovery provider
    When a writer enrolls with two recovery authorities and stores a complete snapshot
    Then concurrent successors yield one receipt even after a lost response and restart

    Examples:
      | host |
      | Rust |
      | SQLite |

  Scenario Outline: Retrieval depends on both the authority and the reply recipient
    Given a separate <host> recovery provider
    When a writer enrolls with two recovery authorities and stores a complete snapshot
    Then another agreement, an unrelated proof and the wrong reply key cannot retrieve
    And withdrawal stops pending and approved attempts on open circuits
    And the other authority still recovers until termination

    Examples:
      | host |
      | Rust |
      | SQLite |

  Scenario Outline: Expiry, quota and evidence limits apply independently
    Given a separate <host> recovery provider
    When a writer enrolls with two recovery authorities and stores a complete snapshot
    Then incomplete, over-quota and conflicting commands cannot advance the receipt
    And an expired attempt cannot release another copy

    Examples:
      | host |
      | Rust |
      | SQLite |

  Scenario: A friend requires an additional local approval
    Given a separate reviewed recovery provider
    Then an unattended client declines the terms and a consenting client awaits approval
