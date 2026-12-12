Feature: Archive read authority across implementations
  A reader brings its own identity to a host that has accepted custody.
  Mira can authorize a quantity of ciphertext and later withdraw that authority.

  Scenario Outline: Two readers compete for the last funded dispatch at the <host> archive
    Given a provisioned <host> archive for the read profile
    When two circuits request the same block with allowance for one dispatch
    Then the observed archive outcomes are "denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: Withdrawal reaches the host while a reply is in flight at the <host> archive
    Given a provisioned <host> archive for the read profile
    When Mira withdraws access while a committed reply is held in transit
    Then the observed archive outcomes are "verified denied"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: A reader loses a paid reply at the <host> archive
    Given a provisioned <host> archive for the read profile
    When the first reply is dropped and Mira retries the original two-dispatch grant
    Then the observed archive outcomes are "verified denied"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: The host checks the issuer, reader and block address at the <host> archive
    Given a provisioned <host> archive for the read profile
    When a stranger tries to grant and read, then the reader requests an unrelated and a retained block
    Then the observed archive outcomes are "denied denied denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: Grants distinguish purpose, expiry and replacement at the <host> archive
    Given a provisioned <host> archive for the read profile
    When the reader tries audit-only and expired authority, then spends a replacement after an old withdrawal
    Then the observed archive outcomes are "denied verified denied denied verified denied"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: Rotation preserves the reader's grant at a new introduction
    Given a provisioned <host> archive for the read profile
    When the recognized reader rotates its credential after Mira grants access
    Then the observed archive outcomes are "denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario: Replay preserves a spent allowance
    Given a provisioned sqlite archive for the read profile
    When the operator rebuilds the archive projections after exhausting a grant
    Then the observed archive outcomes are "denied verified"

  Scenario: The original ticket survives independent archive custody
    Given a provisioned sqlite archive for the read profile
    When the original custodian goes offline and Mira authorizes delivery at the new host
    Then the reader recovers the original file and verifies the pickup posting
