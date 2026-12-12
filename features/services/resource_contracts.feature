Feature: Independent clients agree on the resource a grant names

  Scenario: Two clients derive the same proof address
    Given the printer profile derives proof keys from raw bytes
    When the SDK and an independent client address the eleven bytes of "first proof"
    Then both derive the same key and item scope
    And a key derived from the quoted JSON string falls outside that scope

  Scenario: Filing an inventory preserves both issuers
    Given an archive signed an inventory and Mira signed a record containing it
    When a reader opens the record at its signed address
    Then the reader verifies Mira's filing and the archive's inventory separately
    And changing the record key or schema invalidates Mira's signature
