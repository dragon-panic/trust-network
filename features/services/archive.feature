@cas
Feature: A host keeps ciphertext under explicit retention and delivery terms

  Scenario: A block purchase discloses no key
    Given a private multiblock file retained for Mira
    And an observer who can reach the archive
    When the observer buys a known hash without a private share
    Then the observer receives only the ciphertext

  Scenario: A reader with the key reconstructs the exact bytes
    Given a private multiblock file retained for Mira
    When Mira gives the reader the private share
    Then the reader reconstructs every byte including the zero bytes
    And the host's retained blocks contain ciphertext

  Scenario: A damaged replica cannot silently change the file
    Given a private multiblock file retained for Mira
    When one stored block changes after acceptance
    Then the receiver cannot produce a verified file

  Scenario: Auditing measures delivered ciphertext
    Given a private multiblock file retained for Mira
    When a named auditor buys one inventory block by hash
    Then the sample matches the accepted address
    And the audit byte count equals the size of the returned ciphertext

  Scenario: The signed receipt remains evidence after the term
    Given a private multiblock file retained for Mira
    When a buyer returns after retention expires
    Then the archive refuses delivery
    And the signed retention receipt still verifies

  Scenario: A reader can leave the first host
    Given a private multiblock file retained for Mira
    When a second host accepts the same encrypted inventory and the first goes offline
    Then the original share reconstructs the file at the second host
    And the new retention receipt identifies the second host

  Scenario: One upload cannot spend another customer's capacity
    Given a publisher with less capacity than the proposed inventory
    When the operator raises the limit, restores the lower limit and restarts the archive
    Then concurrent retries recover the raise without changing capacity
    When the publisher asks the archive to retain the entire file
    Then the archive declines the inventory before issuing a receipt

  Scenario: Late sample delivery is an observation about this audit
    Given a private multiblock file retained for Mira
    When the sampled bytes arrive after the agreed deadline
    Then the auditor records the bytes as late and the host retains its original receipt
