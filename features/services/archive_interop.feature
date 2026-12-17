Feature: An admitted buyer can buy blocks across implementations

  Scenario Outline: Two independent buyers purchase one block concurrently at the <host> archive
    Given a provisioned <host> archive for the market profile
    When two admitted buyers request the same block
    Then the observed archive outcomes are "verified verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: Staged uploads survive a lost finalization reply at the <host> archive
    Given a provisioned <host> archive for the market profile
    When Mira deposits a 256 KiB block and recovers the receipt on another circuit
    Then the observed archive outcomes are "verified verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: A buyer retries after a lost reply at the <host> archive
    Given a provisioned <host> archive for the market profile
    When the buyer retries the same order and attempts to change its hash
    Then the observed archive outcomes are "verified denied"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: The host separates storage customers from buyers at the <host> archive
    Given a provisioned <host> archive for the market profile
    When a stranger tries to finish another deposit then requests a missing and a retained block
    Then the observed archive outcomes are "denied denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: A buyer cannot alter a quote at the <host> archive
    Given a provisioned <host> archive for the market profile
    When the buyer changes the offset, deadline and supply mode in separate attempts
    Then the observed archive outcomes are "denied denied denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario Outline: A new introduction requires the current key
    Given a provisioned <host> archive for the market profile
    When the recognized buyer rotates its credential
    Then the observed archive outcomes are "denied verified"

    Examples:
      | host   |
      | rust   |
      | sqlite |

  Scenario: Replay preserves accepted inventory
    Given a provisioned sqlite archive for the market profile
    When the operator rebuilds projections after a lost reply
    Then the observed archive outcomes are "verified verified"

  Scenario: The original ticket survives independent archive custody
    Given a provisioned sqlite archive for the market profile
    When the original custodian goes offline and a buyer approaches the new host
    Then the reader recovers the original file and verifies the pickup posting

  Scenario Outline: A <host> supplier derives partial coverage from a manifest
    Given a provisioned <host> archive for the market profile
    When a reader requests a Merkle path and a range across two branches
    Then the observed archive outcomes are "partial verified denied"

    Examples:
      | host   |
      | rust   |
      | sqlite |
