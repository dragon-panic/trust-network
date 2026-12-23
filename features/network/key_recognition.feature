Feature: The network recognizes a signing key independently of storage

  Scenario: Mira rotates her key while her IDS is offline
    Given the IDS accepted a descriptor signed with Mira's first key
    And the IDS is offline
    When the IRS accepts a rotation signed by both her first and second keys
    Then a fresh lookup returns her second key
    And her new key can obtain a signed rotation history without disclosing a recovery signer
    When the IDS restarts
    Then it rejects a new descriptor signed with her first key
    And a reader can still verify the earlier descriptor and its acceptance

  Scenario: Recovery requires the evidence agreed at enrollment
    Given Mira has lost her signing key
    When the recovery request lacks the agreed evidence
    Then the IRS leaves her credential revision unchanged
    When the agreed evidence accompanies the request
    Then the IRS recognizes the replacement key at the next revision
    And her new key can obtain a signed recovery history with the enrollment approval

  Scenario: A storage provider cannot settle a disagreement over a key
    Given the network recognizes conflicting keys for Mira
    When her IDS supplies one of those keys for a new introduction
    Then both local and routed admission refuse the introduction

  Scenario: A directory outage stops introductions on both paths
    Given Mira can reach the calculator locally and through the directory host
    When the IRS becomes unavailable while her IDS stays available
    Then both local and routed admission refuse the introduction
