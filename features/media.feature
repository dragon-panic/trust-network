Feature: Kerux streams a member's chosen edition
  The publisher signs the cut, each catalog chooses its listings, and the archive sells bounded delivery.

  Scenario: A member seeks to an independently decodable segment
    Given a four-second film listed by two catalogs
    When a member streams only the third second and then streams the entire cut
    Then the selected audio and video decode and its delivery uses fewer ciphertext bytes than the whole cut
    And duplicate filings produce one signed cumulative delivery statement

  Scenario: Leaving the first catalog preserves the screening
    Given a four-second film listed by two catalogs
    When the first catalog withdraws the release and its operator and publisher go offline
    Then a fresh player gets the identical edition through the second catalog and plays it

  Scenario: Browse permission and a copied membership cannot spend another viewer's allowance
    Given a four-second film listed by two catalogs
    When an observer browses the catalog and attempts playback with the reader's pass
    Then the catalog lists the film and the archive records zero delivery

  Scenario: A paid grant cannot be spent on an unmetered circuit operation
    Given a four-second film listed by two catalogs
    When the member attempts an ordinary read and plays with a tiny delivery allowance
    Then the ordinary read is refused and the first unfunded batch emits no segment
    And reissuing the pass preserves the original budget and usage

  Scenario: Each catalog chooses which publisher to recognize
    Given a four-second film listed by two catalogs
    When Jo publishes a separate edition after the archive grants storage capacity
    Then a catalog lists it under Jo's credential and Jo's member can play it

  Scenario: Delivery can stop after playback has already started
    Given a four-second film listed by two catalogs
    When the archive has enough allowance for the first second and refuses the next batch
    Then the player has already emitted exactly the first independently decodable segment

  Scenario: Replaying a signed batch cannot debit the archive twice
    Given a four-second film listed by two catalogs
    When the member submits the same signed root-block order twice
    Then the second dispatch is refused with the original archive usage intact

  Scenario: A lost final dispatch exhausts delivery before any fee accrues
    Given a four-second film listed by two catalogs
    When the viewer loses the only funded dispatch before signing a receipt
    Then after restart clearing accrues zero and the archive refuses a fresh order for lack of funds
    And the archive can file its dispatch twice with the viewer offline and no fee accrues

  Scenario: A durable viewer receipt and a lost clearing reply recover independently
    Given a four-second film listed by two catalogs
    When the player crashes after verification, loses its first receipt filing, then loses the final clearing reply
    Then the matched fee survives restart and replay changes neither fee nor spendable allowance

  Scenario: Resume one signed edition at a consenting second archive
    Given a four-second film listed by two catalogs
    When the viewer finishes two segments and the first archive goes offline
    Then the second archive requires local custody and delivery permission
    And the viewer refuses an unpriced or over-ceiling fallback before any dispatch
    And within the ceiling the viewer resumes the same membership at segment two and reconstructs the edition

  Scenario: A rotated viewer settles historical receipts and chooses a new spending offer
    Given a four-second film listed by two catalogs
    When the viewer retains a receipt and rotates the signing key under the same identity
    Then only the new credential can introduce itself and refile the historical receipt
    And the new credential needs fresh spending terms for the existing membership

  Scenario: A cached private share survives withdrawal of key issuance
    Given a four-second film listed by two catalogs
    When the viewer caches the share and its publisher withdraws key issuance
    Then fresh key issuance fails and the cached share still plays within the delivery grant
    And withdrawing delivery stops new dispatch even with the cached share

  Scenario: Withdrawing delivery alone leaves key issuance available
    Given a four-second film listed by two catalogs
    When the publisher withdraws delivery before the viewer requests a key
    Then the viewer can obtain its key and the archive dispatches zero bytes

  Scenario: An ambiguous paid delivery requires consent to a fresh order even when funded
    Given a four-second film listed by two catalogs
    When a funded member loses a dispatch reply with enough allowance left to retry
    Then the member sees the outstanding debit and must accept the cost ceiling for a fresh paid play

  Scenario: Old archive history still accounts for spend and supports viewer filings
    Given a four-second film listed by two catalogs
    When the restarted host has one older dispatch event that retained only the signed order reference
    Then it identifies that legacy order and files all newer observations while viewer reconciliation still matches every byte

  Scenario: A missing service cannot hide independent screening evidence
    Given a four-second film listed by two catalogs
    When the viewer keeps receipts and the archive and clearer go offline independently
    Then each unavailable balance stays unknown and status spends nothing

  Scenario: Resume from complete output instead of the last delivery receipt
    Given a four-second film listed by two catalogs
    When a member stops after one file segment and interrupts another play inside a pipe segment
    Then the file resumes exactly and the pipe warns before repeating the unfinished segment
