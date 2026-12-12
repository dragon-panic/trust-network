@cas
Feature: A host keeps ciphertext under explicit retention and delivery terms

  Scenario: Knowing a root and reaching the archive does not grant retrieval
    Given a private multiblock file retained for Mira
    And an observer who can reach the archive
    When the observer presents just the root and a block address
    Then the archive refuses delivery
    And the archive has recorded zero retrieval bytes

  Scenario: A granted reader reconstructs the exact bytes
    Given a private multiblock file retained for Mira
    When Mira grants a reader enough delivery and gives her the private share
    Then the reader reconstructs every byte including the zero bytes
    And the host's retained blocks contain ciphertext

  Scenario: A damaged replica cannot silently change the file
    Given a private multiblock file retained for Mira
    When one stored block changes after acceptance
    Then the receiver cannot produce a verified file

  Scenario: Auditing uses real bandwidth under its own agreement
    Given a private multiblock file retained for Mira
    When a named auditor retrieves one inventory block within the agreed budget
    Then the sample matches the accepted address
    And the audit byte count equals the size of the returned ciphertext
    And the archive has recorded zero retrieval bytes

  Scenario: A retention receipt outlives a delivery grant
    Given a private multiblock file retained for Mira
    When an authorized reader returns after her delivery term expires
    Then the archive refuses delivery
    And the signed retention receipt still verifies

  Scenario: A reader can leave the first host
    Given a private multiblock file retained for Mira
    When a second host accepts the same encrypted inventory and the first goes offline
    Then the original share reconstructs the file at the second host
    And the new retention receipt identifies the second host

  Scenario: One upload cannot spend another customer's capacity
    Given a publisher with less capacity than the proposed inventory
    When the publisher asks the archive to retain the entire file
    Then the archive declines the inventory before issuing a receipt

  Scenario: Late sample delivery is an observation about this audit
    Given a private multiblock file retained for Mira
    When the sampled bytes arrive after the agreed deadline
    Then the auditor records the bytes as late and the host retains its original receipt
    And the archive has recorded zero retrieval bytes

  Scenario: A lost authorization reply cannot revive a withdrawn delivery grant
    Given a private multiblock file retained for Mira
    When Mira withdraws a reader's grant and the old authorization arrives again
    Then the old grant stays revoked
